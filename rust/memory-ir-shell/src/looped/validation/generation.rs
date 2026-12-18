//! Replay one observed fixed-depth output through the admitted Ouro proposal port.
//! No model is run here: source review and work are checked before a typed result is exposed.

mod files;
mod notice;
mod runtime;
mod source;

use sha2::Digest;

pub(super) struct SourcePaths<'a> {
    root: &'a std::path::Path,
    repository: &'a str,
    revision: &'a str,
}

struct Replay {
    expected: crate::looped::GenerationRequest,
    observation: Option<crate::looped::GenerationObservation>,
}

impl crate::looped::GenerationPort for Replay {
    fn generate(
        &mut self,
        request: &crate::looped::GenerationRequest,
    ) -> Result<crate::looped::GenerationObservation, &'static str> {
        if request.eq(&self.expected) {
            self.observation.take().ok_or("generation-already-consumed")
        } else {
            Err("generation-request-drift")
        }
    }
}

pub(super) fn compile(
    observed: &super::wire::Generation,
    model_id: &str,
    raw_candidate: super::wire::Candidate,
    context: &super::wire::Context,
    family: super::wire::ModelFamily,
) -> serde_json::Value {
    if let Err(code) = measurements(observed) {
        return super::denied(code, String::from(code));
    }
    if observed.model_id != model_id {
        return super::denied(
            "generation-model-drift",
            String::from("generation model differs from task model"),
        );
    }
    if observed.prompt.is_empty() || sha256(observed.prompt.as_bytes()) != observed.prompt_sha256 {
        return super::denied(
            "generation-prompt-drift",
            String::from("prompt digest differs from the bound prompt"),
        );
    }
    let source = match source::checked(observed) {
        Ok(value) => value,
        Err(code) => return super::denied(code, String::from(code)),
    };
    let prompt = match super::parse::identity(&observed.prompt_sha256) {
        Ok(prompt) => prompt,
        Err(_) => {
            return super::denied(
                "generation-prompt-drift",
                String::from("prompt receipt is not a SHA-256 digest"),
            );
        }
    };
    debug_assert!(observed.selected_step > 0);
    debug_assert_eq!(observed.selected_step, observed.executed_steps);
    let settings = settings(observed, prompt, source.layers);
    let input = match super::context::compile_input(context, family) {
        Ok(input) => input,
        Err(code) => return super::denied(code, String::from(code)),
    };
    // A repeated key leaves the model's output undecodable; its work is still kept.
    let decoded = match raw_candidate.unique() {
        Ok(value) => decode(value, context, model_id),
        Err(_) => crate::looped::Decoded::Undecodable,
    };
    let replay = replay(observed, decoded, &settings, &source);
    let mut proposer = match crate::looped::Proposer::admit(
        &[source.registry],
        &source.observation,
        replay,
        settings,
    ) {
        Ok(proposer) => proposer,
        Err(error) => return super::denied("source-admission", format!("{error:?}")),
    };
    // The generation already ran upstream. compile refuses a frozen-input
    // fault before it calls the proposer, so replay the observation for an
    // admitted request the proposer never saw: the response still accounts
    // the work while reporting the core's refusal.
    let admitted =
        neural_stream_memory_ir_core::patch::admit_model_request(input.model_request.clone());
    let result = crate::patch::compile(&mut proposer, input);
    if let Ok(request) = admitted
        && proposer.records().is_empty()
    {
        let _replayed = crate::patch::ProposalPort::propose(&mut proposer, &request);
    }
    response(result, &proposer, observed)
}

const fn settings(
    observed: &super::wire::Generation,
    prompt: neural_stream_memory_ir_contracts_core::ContentIdentity,
    layers: u16,
) -> crate::looped::Settings {
    crate::looped::Settings {
        prompt,
        max_prompt_tokens: 2_048,
        max_output_tokens: 512,
        invocation: neural_stream_memory_ir_core::looped::Invocation {
            requested_steps: observed.depth,
            exit: neural_stream_memory_ir_core::looped::ExitPolicy::FixedDepth,
            cache: neural_stream_memory_ir_core::looped::CachePolicy::FullPerStep,
        },
        layers,
    }
}

fn replay(
    observed: &super::wire::Generation,
    decoded: crate::looped::Decoded,
    settings: &crate::looped::Settings,
    source: &source::Bindings,
) -> Replay {
    debug_assert_eq!(settings.invocation.requested_steps, observed.depth);
    debug_assert!(observed.output_tokens <= settings.max_output_tokens);
    Replay {
        expected: crate::looped::GenerationRequest {
            member: source.observation.member,
            revision: source.registry.revision,
            code: source.observation.code,
            runtime: source.observation.runtime,
            prompt: settings.prompt,
            max_prompt_tokens: settings.max_prompt_tokens,
            max_output_tokens: settings.max_output_tokens,
            invocation: settings.invocation,
        },
        observation: Some(observation(observed, decoded, settings)),
    }
}

fn observation(
    observed: &super::wire::Generation,
    decoded: crate::looped::Decoded,
    settings: &crate::looped::Settings,
) -> crate::looped::GenerationObservation {
    let mut statuses = vec![
        neural_stream_memory_ir_core::looped::DecodeStatus::Unavailable;
        usize::from(observed.executed_steps)
    ];
    let selected = usize::from(observed.selected_step).saturating_sub(1);
    debug_assert!(selected < statuses.len());
    debug_assert_eq!(statuses.len(), usize::from(observed.executed_steps));
    statuses[selected] = if matches!(&decoded, crate::looped::Decoded::Candidate(_)) {
        neural_stream_memory_ir_core::looped::DecodeStatus::Typed
    } else {
        neural_stream_memory_ir_core::looped::DecodeStatus::Malformed
    };
    crate::looped::GenerationObservation {
        decoded,
        trace: neural_stream_memory_ir_core::looped::StepTrace {
            invocation: settings.invocation,
            executed_steps: observed.executed_steps,
            selected_step: observed.selected_step,
            decode: statuses,
            gates_ppm: Vec::new(),
            evidence: neural_stream_memory_ir_core::looped::ExitEvidence::PostHocSelection,
            termination: if observed.output_tokens == settings.max_output_tokens {
                neural_stream_memory_ir_core::looped::Termination::TokenLimit
            } else {
                neural_stream_memory_ir_core::looped::Termination::Completed
            },
        },
        prompt_tokens: observed.prompt_tokens,
        output_tokens: observed.output_tokens,
        elapsed_micros: observed.elapsed_us,
        peak_memory_bytes: observed.peak_memory_bytes,
        faults: Vec::new(),
        private: None,
    }
}

fn response(
    result: Result<neural_stream_memory_ir_core::patch::ValidationPlan, crate::patch::Error>,
    proposer: &crate::looped::Proposer<Replay>,
    observed: &super::wire::Generation,
) -> serde_json::Value {
    let mut response = match result {
        Ok(plan) => serde_json::json!({
            "schema": "neural-stream.looped-compile-result.v1",
            "status": "validated-candidate",
            "transaction_begun": plan.transaction_begun,
            "has_promotion_authority": plan.candidate.has_promotion_authority(),
            "checks": plan.checks.len(),
        }),
        Err(error) => super::denied("core-denied", format!("{error:?}")),
    };
    if let Some(record) = proposer.records().first() {
        debug_assert_eq!(
            record.observation.trace.selected_step,
            observed.selected_step
        );
        debug_assert_eq!(
            record.observation.trace.executed_steps,
            observed.executed_steps
        );
        let work = record.work;
        response["work"] = serde_json::json!({
            "requested_steps": work.requested_steps,
            "executed_steps": work.executed_steps,
            "selected_step": work.selected_step,
            "block_applications_per_token": work.block_applications_per_token,
            "forward_passes": observed.forward_passes,
            "work_block_applications": observed.work_block_applications,
            "is_early_termination": work.is_early_termination,
            "saved_steps": work.saved_steps,
        });
        response["measurement"] = serde_json::json!({
            "prompt_tokens": record.observation.prompt_tokens,
            "output_tokens": record.observation.output_tokens,
            "elapsed_us": record.observation.elapsed_micros,
            "peak_memory_bytes": record.observation.peak_memory_bytes,
        });
    }
    response
}

fn decode(
    raw: serde_json::Value,
    context: &super::wire::Context,
    model_id: &str,
) -> crate::looped::Decoded {
    let Some(proposed) = typed_proposal(raw) else {
        return crate::looped::Decoded::Undecodable;
    };
    if proposed.family.domain() != neural_stream_memory_ir_core::patch::ModelFamily::LanguageModel {
        return crate::looped::Decoded::Undecodable;
    }
    match super::parse::proposal(proposed, context, model_id) {
        Ok(draft) => crate::looped::Decoded::Candidate(Box::new(draft)),
        Err(_) => crate::looped::Decoded::Undecodable,
    }
}

fn typed_proposal(raw: serde_json::Value) -> Option<super::wire::Proposal> {
    let value = match raw {
        // Model text is read like a candidate object: a repeated key keeps no value.
        serde_json::Value::String(text) => serde_json::from_str::<super::wire::Candidate>(&text)
            .ok()?
            .unique()
            .ok()?,
        value => value,
    };
    serde_json::from_value::<super::wire::Proposal>(value).ok()
}

const fn measurements(row: &super::wire::Generation) -> Result<(), &'static str> {
    if row.depth == 0 || row.depth > 4 {
        return Err("generation-trace-drift");
    }
    if row.executed_steps != row.depth || row.selected_step != row.depth {
        return Err("generation-trace-drift");
    }
    if row.prompt_tokens == 0 || row.prompt_tokens > 2_048 {
        return Err("generation-trace-drift");
    }
    if row.output_tokens == 0 || row.output_tokens > 512 {
        return Err("generation-trace-drift");
    }
    if row.elapsed_us == 0 || row.peak_memory_bytes == 0 || row.forward_passes == 0 {
        return Err("generation-trace-drift");
    }
    let expected = match (row.depth as u64).checked_mul(24) {
        Some(blocks) => blocks.checked_mul(row.forward_passes),
        None => None,
    };
    let Some(expected) = expected else {
        return Err("generation-trace-drift");
    };
    if expected != row.work_block_applications {
        return Err("generation-trace-drift");
    }
    debug_assert!(row.depth >= 1);
    debug_assert!(row.selected_step == row.executed_steps);
    Ok(())
}

fn fixture_json(value: &impl serde::Serialize) -> Result<Vec<u8>, &'static str> {
    let mut bytes = serde_json::to_vec(value).map_err(|_| "source-manifest-drift")?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", sha2::Sha256::digest(bytes))
}

fn digest_identity(bytes: &[u8]) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *blake3::hash(bytes).as_bytes(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn generation() -> super::super::wire::Generation {
        serde_json::from_value(serde_json::json!({
            "repository": "unregistered",
            "revision": "revision",
            "files_blake3": "00".repeat(32),
            "code_blake3": "00".repeat(32),
            "runtime_blake3": "00".repeat(32),
            "runtime_record_sha256": "00".repeat(32),
            "model_id": "model",
            "prompt": "prompt",
            "prompt_sha256": sha256(b"prompt"),
            "depth": 4,
            "executed_steps": 4,
            "selected_step": 4,
            "prompt_tokens": 1,
            "output_tokens": 1,
            "elapsed_us": 1,
            "peak_memory_bytes": 1,
            "forward_passes": 1,
            "work_block_applications": 96
        }))
        .expect("valid generation fixture")
    }

    fn settings() -> crate::looped::Settings {
        crate::looped::Settings {
            prompt: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([1; 32]),
            max_prompt_tokens: 8,
            max_output_tokens: 8,
            invocation: neural_stream_memory_ir_core::looped::Invocation {
                requested_steps: 4,
                exit: neural_stream_memory_ir_core::looped::ExitPolicy::FixedDepth,
                cache: neural_stream_memory_ir_core::looped::CachePolicy::FullPerStep,
            },
            layers: 24,
        }
    }

    fn context() -> super::super::wire::Context {
        serde_json::from_value(serde_json::json!({
            "artifacts": [],
            "evidence": [],
            "parent_epoch": "12".repeat(32),
            "compiler": "13".repeat(32),
            "policy": "14".repeat(32),
            "input_notes": [],
            "current_time": 10,
            "authority": {
                "decision_id": "15".repeat(32),
                "can_propose": true,
                "allowed_families": [],
                "observed_at": 1,
                "valid_until": 20
            },
            "boundary_closed_at": 1,
            "note_recorded_at": 1,
            "input_limit": 32,
            "operation_limit": 16
        }))
        .expect("valid context fixture")
    }

    // This pins the permitted depth range and the equality of observed execution and selection.
    #[test]
    fn measurement_depth_and_step_counts_are_exact() {
        let mut row = generation();
        row.depth = 0;
        row.executed_steps = 0;
        row.selected_step = 0;
        row.work_block_applications = 0;
        assert_eq!(measurements(&row), Err("generation-trace-drift"));

        let boundary = generation();
        assert_eq!(measurements(&boundary), Ok(()));

        let mut over_depth = generation();
        over_depth.depth = 5;
        over_depth.executed_steps = 5;
        over_depth.selected_step = 5;
        over_depth.work_block_applications = 120;
        assert_eq!(measurements(&over_depth), Err("generation-trace-drift"));

        let mut row = generation();
        row.executed_steps = 3;
        row.selected_step = 4;
        assert_eq!(
            std::panic::catch_unwind(|| measurements(&row)).unwrap(),
            Err("generation-trace-drift")
        );
    }

    // This pins the inclusive prompt-token maximum and rejects an empty prompt-token count.
    #[test]
    fn measurement_prompt_token_limits_are_inclusive_and_nonzero() {
        let mut row = generation();
        row.prompt_tokens = 0;
        assert_eq!(measurements(&row), Err("generation-trace-drift"));

        let mut row = generation();
        row.prompt_tokens = 2_048;
        assert_eq!(measurements(&row), Ok(()));

        let mut row = generation();
        row.prompt_tokens = 2_049;
        assert_eq!(measurements(&row), Err("generation-trace-drift"));
    }

    // This pins the inclusive output-token maximum and rejects an empty output-token count.
    #[test]
    fn measurement_output_token_limits_are_inclusive_and_nonzero() {
        let mut row = generation();
        row.output_tokens = 0;
        assert_eq!(measurements(&row), Err("generation-trace-drift"));

        let mut row = generation();
        row.output_tokens = 512;
        assert_eq!(measurements(&row), Ok(()));

        let mut row = generation();
        row.output_tokens = 513;
        assert_eq!(measurements(&row), Err("generation-trace-drift"));
    }

    // This pins required positive resource measurements and the recurrent work equation.
    #[test]
    fn measurement_resources_and_work_must_be_positive_and_consistent() {
        let mut row = generation();
        row.elapsed_us = 0;
        assert_eq!(measurements(&row), Err("generation-trace-drift"));

        let mut row = generation();
        row.peak_memory_bytes = 0;
        assert_eq!(measurements(&row), Err("generation-trace-drift"));

        let mut row = generation();
        row.forward_passes = 0;
        row.work_block_applications = 0;
        assert_eq!(measurements(&row), Err("generation-trace-drift"));

        let mut row = generation();
        row.work_block_applications = 95;
        assert_eq!(measurements(&row), Err("generation-trace-drift"));
    }

    // This pins rejection of a recurrent work equation that overflows u64.
    #[test]
    fn measurement_rejects_unrepresentable_work() {
        let mut row = generation();
        row.forward_passes = u64::MAX;
        assert_eq!(measurements(&row), Err("generation-trace-drift"));
    }

    // This pins rejection of an empty prompt even when its SHA-256 receipt is internally correct.
    #[test]
    fn compile_rejects_empty_digest_bound_prompt() {
        let mut row = generation();
        row.prompt.clear();
        row.prompt_sha256 = sha256(b"");
        let context = context();
        let result = compile(
            &row,
            &row.model_id,
            super::super::wire::Candidate::Unique(serde_json::Value::Null),
            &context,
            super::super::wire::ModelFamily::LanguageModel,
        );
        assert_eq!(result["code"], "generation-prompt-drift");
    }

    // This pins the decode status at the selected step while leaving every other step unavailable.
    #[test]
    fn observation_marks_only_the_selected_step_decoded() {
        let row = generation();
        let observation = observation(&row, crate::looped::Decoded::Undecodable, &settings());
        assert_eq!(
            observation.trace.decode,
            [
                neural_stream_memory_ir_core::looped::DecodeStatus::Unavailable,
                neural_stream_memory_ir_core::looped::DecodeStatus::Unavailable,
                neural_stream_memory_ir_core::looped::DecodeStatus::Unavailable,
                neural_stream_memory_ir_core::looped::DecodeStatus::Malformed,
            ]
        );
    }

    // This pins parsing of a serialized wire proposal as well as an already-decoded JSON value.
    #[test]
    fn typed_proposal_accepts_json_encoded_in_a_string() {
        let proposal = serde_json::json!({
            "schema": "neural-stream.looped-proposal.v1",
            "identity": "11".repeat(32),
            "model": "12".repeat(32),
            "family": "language-model",
            "compiler": "13".repeat(32),
            "policy": "14".repeat(32),
            "parent_epoch": "15".repeat(32),
            "input_notes": [],
            "operations": []
        });
        let decoded = typed_proposal(serde_json::Value::String(proposal.to_string()));
        assert_eq!(
            decoded.map(|value| value.schema),
            Some("neural-stream.looped-proposal.v1".to_owned())
        );
    }

    // A language-model proposal that decodes against `context()` for `model`.
    fn decodable_proposal(model: &str) -> serde_json::Value {
        serde_json::json!({
            "schema": "neural-stream.looped-proposal.v1",
            "identity": "16".repeat(32),
            "model": model,
            "family": "language-model",
            "compiler": "13".repeat(32),
            "policy": "14".repeat(32),
            "parent_epoch": "12".repeat(32),
            "input_notes": [],
            "operations": [{
                "kind": "noop",
                "target": null,
                "evidence": {"support": [], "counterexamples": [], "contradictions": [],
                             "uncertainty_ppm": 0},
                "dependencies": [],
                "abstention": null
            }]
        })
    }

    // Model text is read like a candidate object: a key repeated anywhere in
    // it leaves the output undecodable, whichever copy comes first and whether
    // or not the copies agree, while the same text without the repeat decodes.
    #[test]
    fn decode_refuses_model_text_that_repeats_a_key() {
        let context = context();
        let model = "11".repeat(32);
        let proposal = decodable_proposal(&model);
        let decoded =
            |text: &str| decode(serde_json::Value::String(text.to_owned()), &context, &model);
        let text = proposal.to_string();
        assert!(matches!(
            decoded(&text),
            crate::looped::Decoded::Candidate(_)
        ));
        let operation = proposal["operations"][0].to_string();
        let wrong = format!("\"model\":\"{}\"", "99".repeat(32));
        for repeated in [
            format!("{{{wrong},{}", &text[1..]),
            format!("{},{wrong}}}", &text[..text.len() - 1]),
            format!("{{\"model\":\"{model}\",{}", &text[1..]),
            text.replacen(
                &operation,
                &format!("{{\"kind\":\"abstain\",{}", &operation[1..]),
                1,
            ),
        ] {
            assert_eq!(
                decoded(&repeated),
                crate::looped::Decoded::Undecodable,
                "{repeated}"
            );
        }
    }

    // Model text that leaves out an operation's target or abstention key is
    // undecodable, while the same text with both keys null decodes.
    #[test]
    fn decode_refuses_model_text_without_an_operation_key() {
        let context = context();
        let model = "11".repeat(32);
        let proposal = decodable_proposal(&model);
        let decoded =
            |text: &str| decode(serde_json::Value::String(text.to_owned()), &context, &model);
        assert!(matches!(
            decoded(&proposal.to_string()),
            crate::looped::Decoded::Candidate(_)
        ));
        for key in ["target", "abstention"] {
            let mut keyless = proposal.clone();
            let operation = keyless["operations"][0]
                .as_object_mut()
                .expect("operation object");
            assert!(operation.remove(key).is_some(), "{key}");
            assert_eq!(
                decoded(&keyless.to_string()),
                crate::looped::Decoded::Undecodable,
                "{key}"
            );
        }
    }
}
