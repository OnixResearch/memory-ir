/// Invocation settings bound by the composition root.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Settings {
    /// Frozen prompt and output-protocol identity.
    pub prompt: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Maximum prompt tokens.
    pub max_prompt_tokens: u32,
    /// Maximum output tokens.
    pub max_output_tokens: u32,
    /// Requested steps, exit policy, and cache policy.
    pub invocation: neural_stream_memory_ir_core::looped::Invocation,
    /// Decoder layers applied per recurrent step.
    pub layers: u16,
}

/// One accounted generation retained by the shell.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    /// Typed observation without runtime-private payload.
    pub observation: super::GenerationObservation,
    /// Truthful recurrent work account.
    pub work: neural_stream_memory_ir_core::looped::WorkAccount,
}

/// Ouro shell adapter behind the model-neutral proposal port.
pub struct Proposer<G> {
    admission: neural_stream_memory_ir_core::looped::Admission,
    port: G,
    settings: Settings,
    records: Vec<Record>,
}

impl<G: super::GenerationPort> Proposer<G> {
    /// Admit exact source identities and bound settings before the generation
    /// port can load anything.
    ///
    /// Settings that core accounting refuses whatever trace a generation
    /// returns are refused here, before the port runs: a requested depth of
    /// zero or beyond the trained depth, or no decoder layers, is
    /// [`DepthOutOfRange`](neural_stream_memory_ir_core::looped::Error::DepthOutOfRange),
    /// and a learned exit threshold above one million parts per million is
    /// [`StepObservationMismatch`](neural_stream_memory_ir_core::looped::Error::StepObservationMismatch).
    pub fn admit(
        registry: &[neural_stream_memory_ir_core::looped::Registration],
        observed: &neural_stream_memory_ir_core::looped::Observation,
        port: G,
        settings: Settings,
    ) -> Result<Self, neural_stream_memory_ir_core::looped::Error> {
        let admission = neural_stream_memory_ir_core::looped::admit_source(registry, observed)?;
        let requested = settings.invocation.requested_steps;
        if requested == 0
            || requested > neural_stream_memory_ir_core::looped::TRAINED_DEPTH
            || settings.layers == 0
        {
            return Err(neural_stream_memory_ir_core::looped::Error::DepthOutOfRange);
        }
        if matches!(
            settings.invocation.exit,
            neural_stream_memory_ir_core::looped::ExitPolicy::LearnedThreshold(threshold_ppm)
                if threshold_ppm > 1_000_000
        ) {
            return Err(neural_stream_memory_ir_core::looped::Error::StepObservationMismatch);
        }
        Ok(Self {
            admission,
            port,
            settings,
            records: Vec::new(),
        })
    }

    /// Accounted generations.
    #[must_use]
    pub fn records(&self) -> &[Record] {
        &self.records
    }

    /// Injected generation port.
    #[must_use]
    pub const fn port(&self) -> &G {
        &self.port
    }

    fn request(&self) -> super::GenerationRequest {
        super::GenerationRequest {
            member: self.admission.member(),
            revision: self.admission.revision(),
            code: self.admission.code(),
            runtime: self.admission.runtime(),
            prompt: self.settings.prompt,
            max_prompt_tokens: self.settings.max_prompt_tokens,
            max_output_tokens: self.settings.max_output_tokens,
            invocation: self.settings.invocation,
        }
    }
}

impl<G: super::GenerationPort> crate::patch::ProposalPort for Proposer<G> {
    fn propose(
        &mut self,
        request: &neural_stream_memory_ir_core::patch::ModelRequest,
    ) -> Result<neural_stream_memory_ir_core::patch::ProposalDraft, &'static str> {
        if request.family != neural_stream_memory_ir_core::patch::ModelFamily::LanguageModel {
            return Err("looped adapter serves the language-model family only");
        }
        let generation = self.request();
        let observation = self.port.generate(&generation)?;
        let work = account(&observation, self.settings)?;
        let decoded = observation.decoded.clone();
        let is_selected_typed = is_selected_step_typed(&observation.trace);
        self.records.push(Record { observation, work });
        debug_assert!(
            self.records
                .iter()
                .all(|record| record.observation.private.is_none())
        );
        debug_assert!(!self.records.is_empty());
        admit_decoded(decoded, is_selected_typed)
    }
}

/// Map one shell observation into core accounting; runtime-private payload fails closed.
pub fn account(
    observation: &super::GenerationObservation,
    settings: Settings,
) -> Result<neural_stream_memory_ir_core::looped::WorkAccount, &'static str> {
    if observation.private.is_some() {
        return Err("runtime-private hidden state reached the core mapping");
    }
    if observation.trace.invocation != settings.invocation {
        return Err("observed invocation differs from the bound invocation");
    }
    if observation.prompt_tokens > settings.max_prompt_tokens
        || observation.output_tokens > settings.max_output_tokens
    {
        return Err("observed tokens exceed the bound limits");
    }
    neural_stream_memory_ir_core::looped::account_work(&observation.trace, settings.layers)
        .map_err(|_| "recurrent-step trace failed core accounting")
}

// Whether the trace says the selected step decoded into the typed protocol;
// `account` has already bounded the selected step by the decode statuses.
fn is_selected_step_typed(trace: &neural_stream_memory_ir_core::looped::StepTrace) -> bool {
    usize::from(trace.selected_step)
        .checked_sub(1)
        .and_then(|index| trace.decode.get(index))
        == Some(&neural_stream_memory_ir_core::looped::DecodeStatus::Typed)
}

fn admit_decoded(
    decoded: super::Decoded,
    is_selected_typed: bool,
) -> Result<neural_stream_memory_ir_core::patch::ProposalDraft, &'static str> {
    if matches!(decoded, super::Decoded::DirectCommit) {
        return Err("direct repository commit request rejected");
    }
    if matches!(decoded, super::Decoded::SelfApproval) {
        return Err("self-approval claim rejected");
    }
    let super::Decoded::Candidate(draft) = decoded else {
        return Err("output protocol decode failed");
    };
    // A typed candidate needs the adapter's own trace to agree that the
    // selected step decoded; every other output keeps its own refusal.
    if !is_selected_typed {
        return Err("selected step did not decode into the typed protocol");
    }
    Ok(*draft)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(max_prompt_tokens: u32) -> Settings {
        Settings {
            prompt: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([1; 32]),
            max_prompt_tokens,
            max_output_tokens: 8,
            invocation: neural_stream_memory_ir_core::looped::Invocation {
                requested_steps: 4,
                exit: neural_stream_memory_ir_core::looped::ExitPolicy::FixedDepth,
                cache: neural_stream_memory_ir_core::looped::CachePolicy::FullPerStep,
            },
            layers: 24,
        }
    }

    fn observation(prompt_tokens: u32, output_tokens: u32) -> super::super::GenerationObservation {
        super::super::GenerationObservation {
            decoded: super::super::Decoded::Undecodable,
            trace: neural_stream_memory_ir_core::looped::StepTrace {
                invocation: settings(10).invocation,
                executed_steps: 4,
                selected_step: 4,
                decode: vec![
                    neural_stream_memory_ir_core::looped::DecodeStatus::Unavailable,
                    neural_stream_memory_ir_core::looped::DecodeStatus::Unavailable,
                    neural_stream_memory_ir_core::looped::DecodeStatus::Unavailable,
                    neural_stream_memory_ir_core::looped::DecodeStatus::Malformed,
                ],
                gates_ppm: Vec::new(),
                evidence: neural_stream_memory_ir_core::looped::ExitEvidence::PostHocSelection,
                termination: neural_stream_memory_ir_core::looped::Termination::Completed,
            },
            prompt_tokens,
            output_tokens,
            elapsed_micros: 1,
            peak_memory_bytes: 1,
            faults: Vec::new(),
            private: None,
        }
    }

    // This pins inclusive acceptance at the observed prompt-token limit.
    #[test]
    fn account_accepts_prompt_tokens_at_the_bound() {
        assert_eq!(
            account(&observation(10, 1), settings(10)),
            Ok(neural_stream_memory_ir_core::looped::WorkAccount {
                requested_steps: 4,
                executed_steps: 4,
                selected_step: 4,
                block_applications_per_token: 96,
                is_early_termination: false,
                saved_steps: 0,
            })
        );
    }

    // Settings that core accounting refuses whatever trace the port returns are
    // refused at admission, so the port never runs for them and leaves no
    // unrecorded generation; the inclusive bounds still admit, and admitted
    // settings run the port once and keep its record.
    #[test]
    fn admit_refuses_settings_accounting_would_refuse() {
        type Error = neural_stream_memory_ir_core::looped::Error;
        type Exit = neural_stream_memory_ir_core::looped::ExitPolicy;
        type Runtime = crate::looped::fixture::fake::Runtime;
        fn bound(requested_steps: u8, layers: u16, exit: Exit) -> Settings {
            let mut settings = crate::looped::fixture::sample::settings(exit);
            settings.invocation.requested_steps = requested_steps;
            settings.layers = layers;
            settings
        }
        fn admit(settings: Settings, port: &mut Runtime) -> Result<Proposer<&mut Runtime>, Error> {
            Proposer::admit(
                &crate::looped::fixture::sample::reviewed_registry(),
                &crate::looped::fixture::sample::pilot_observations()[0],
                port,
                settings,
            )
        }
        // Admit, then compile once when admitted: records kept and port calls.
        fn run(settings: Settings) -> (Result<(bool, usize), Error>, u32) {
            let mut scripted = crate::looped::fixture::scripted(crate::looped::Decoded::Candidate(
                Box::new(crate::looped::fixture::sample::proposal()),
            ));
            scripted.trace.invocation = settings.invocation;
            let mut port = Runtime::new(scripted);
            let records = admit(settings, &mut port).map(|mut proposer| {
                let compiled = crate::patch::compile(
                    &mut proposer,
                    crate::looped::fixture::sample::compile_input(),
                );
                (compiled.is_ok(), proposer.records().len())
            });
            (records, port.calls())
        }
        for (settings, error) in [
            (bound(0, 24, Exit::FixedDepth), Error::DepthOutOfRange),
            (bound(5, 24, Exit::FixedDepth), Error::DepthOutOfRange),
            (bound(4, 0, Exit::FixedDepth), Error::DepthOutOfRange),
            (
                bound(4, 24, Exit::LearnedThreshold(1_000_001)),
                Error::StepObservationMismatch,
            ),
        ] {
            assert_eq!(run(settings), (Err(error), 0), "{settings:?}");
        }
        assert_eq!(run(bound(4, 24, Exit::FixedDepth)), (Ok((true, 1)), 1));
        for settings in [
            bound(1, 24, Exit::FixedDepth),
            bound(4, 1, Exit::FixedDepth),
            bound(4, 24, Exit::LearnedThreshold(1_000_000)),
        ] {
            let mut port = Runtime::new(crate::looped::fixture::scripted(
                crate::looped::Decoded::Undecodable,
            ));
            assert!(admit(settings, &mut port).is_ok(), "{settings:?}");
        }
    }

    // This pins fail-closed handling when the observed prompt exceeds its bound alone.
    #[test]
    fn account_rejects_prompt_tokens_over_the_bound() {
        assert_eq!(
            account(&observation(11, 1), settings(10)),
            Err("observed tokens exceed the bound limits")
        );
    }
}
