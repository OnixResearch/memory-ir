type Member = neural_stream_memory_ir_core::looped::CohortMember;

/// Design-pinned pilot cohort revisions.
pub const PILOT: [(Member, &str, &str); 3] = [
    (
        Member::ThinkingCandidate,
        "ByteDance/Ouro-1.4B-Thinking",
        "3aaa2224253a92ca45cf2e3d427c360e1ef9c93d",
    ),
    (
        Member::BaseControl,
        "ByteDance/Ouro-1.4B",
        "574fa66cb8bf5abdc979642d01cf2b79b16bfab1",
    ),
    (
        Member::UpperBound,
        "ByteDance/Ouro-2.6B-Thinking",
        "f1edd81e7ac41355db670500ceaf204e0f73af68",
    ),
];

/// Construct one exact content identity.
#[must_use]
pub const fn id(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

/// Parse one pinned revision or return zero bytes for a mutable reference.
#[must_use]
pub fn commit(text: &str) -> [u8; 20] {
    match neural_stream_memory_ir_core::looped::RevisionPin::parse(text) {
        neural_stream_memory_ir_core::looped::RevisionPin::Commit(bytes) => bytes,
        neural_stream_memory_ir_core::looped::RevisionPin::Mutable => [0; 20],
    }
}

/// Frozen pilot registry: the two measured 1.4B sources are byte-bound to
/// the observed runtime; the conditional 2.6B upper bound remains unpinned.
#[must_use]
pub fn pilot_registry() -> Vec<neural_stream_memory_ir_core::looped::Registration> {
    let reviewed = source::reviewed_code_identities();
    let runtime = source::pinned_runtime_identity();
    let registrations: Vec<_> = PILOT
        .iter()
        .zip(1_u8..)
        .zip(reviewed)
        .map(|((&(member, _, revision), byte), code)| {
            neural_stream_memory_ir_core::looped::Registration {
                member,
                repository: id(byte),
                revision: commit(revision),
                files: id(byte.saturating_add(10)),
                notice: Some(id(byte.saturating_add(20))),
                code: code.map_or(
                    neural_stream_memory_ir_core::looped::CodeReview::Unreviewed,
                    neural_stream_memory_ir_core::looped::CodeReview::Reviewed,
                ),
                runtime: if member == Member::UpperBound {
                    neural_stream_memory_ir_core::looped::RuntimePin::Unpinned
                } else {
                    runtime.map_or(
                        neural_stream_memory_ir_core::looped::RuntimePin::Unpinned,
                        neural_stream_memory_ir_core::looped::RuntimePin::Pinned,
                    )
                },
            }
        })
        .collect();
    debug_assert_eq!(registrations.len(), PILOT.len());
    debug_assert!(matches!(
        registrations[2].runtime,
        neural_stream_memory_ir_core::looped::RuntimePin::Unpinned
    ));
    registrations
}

/// Shell observations matching the pilot registry rows, in cohort order.
#[must_use]
pub fn pilot_observations() -> [neural_stream_memory_ir_core::looped::Observation; 3] {
    let mut byte = 0_u8;
    let runtime = source::pinned_runtime_identity();
    let observations = PILOT.map(|(member, repository, revision)| {
        byte = byte.saturating_add(1);
        neural_stream_memory_ir_core::looped::Observation {
            member,
            repository: id(byte),
            revision: neural_stream_memory_ir_core::looped::RevisionPin::parse(revision),
            files: id(byte.saturating_add(10)),
            notice: Some(id(byte.saturating_add(20))),
            code: source::observed_code(repository)
                .map(|(code, _)| {
                    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                        *code.as_bytes(),
                    )
                })
                .unwrap_or_else(|| id(0)),
            runtime: if member == Member::UpperBound {
                id(byte.saturating_add(40))
            } else {
                runtime.unwrap_or_else(|| id(byte.saturating_add(40)))
            },
        }
    });
    debug_assert_eq!(observations[0].repository, id(1));
    debug_assert_eq!(observations[2].runtime, id(43));
    observations
}

/// Pinned registry used by fake-runtime controls; the conditional upper bound
/// remains hypothetical. Code review is never manufactured.
#[must_use]
pub fn reviewed_registry() -> Vec<neural_stream_memory_ir_core::looped::Registration> {
    let mut registry = pilot_registry();
    registry[2].runtime = neural_stream_memory_ir_core::looped::RuntimePin::Pinned(id(43));
    registry
}

mod source;
pub use source::runtime_smoke_observed;

/// Bound invocation settings for the 1.4B candidate.
#[must_use]
pub const fn settings(
    exit: neural_stream_memory_ir_core::looped::ExitPolicy,
) -> crate::looped::Settings {
    crate::looped::Settings {
        prompt: id(50),
        max_prompt_tokens: 2_048,
        max_output_tokens: 512,
        invocation: neural_stream_memory_ir_core::looped::Invocation {
            requested_steps: 4,
            exit,
            cache: neural_stream_memory_ir_core::looped::CachePolicy::FullPerStep,
        },
        layers: 24,
    }
}

/// Compile input whose request names the language-model family.
#[must_use]
pub fn compile_input() -> crate::patch::CompileInput {
    let mut input = crate::patch::fixture::sample::compile_input();
    input.model_request.family = neural_stream_memory_ir_core::patch::ModelFamily::LanguageModel;
    input
}

/// Typed candidate emitted by the language-model family.
#[must_use]
pub fn proposal() -> neural_stream_memory_ir_core::patch::ProposalDraft {
    let mut draft = crate::patch::fixture::sample::proposal();
    draft.family = neural_stream_memory_ir_core::patch::ModelFamily::LanguageModel;
    draft.model = neural_stream_memory_ir_core::patch::ModelIdentity::from_content(id(51));
    draft
}

/// Typed recurrent-step trace with one selected step.
#[must_use]
pub fn trace(
    settings: crate::looped::Settings,
    executed_steps: u8,
    evidence: neural_stream_memory_ir_core::looped::ExitEvidence,
) -> neural_stream_memory_ir_core::looped::StepTrace {
    let steps = usize::from(executed_steps);
    neural_stream_memory_ir_core::looped::StepTrace {
        invocation: settings.invocation,
        executed_steps,
        selected_step: 2,
        decode: vec![neural_stream_memory_ir_core::looped::DecodeStatus::Typed; steps],
        gates_ppm: vec![600_000; steps],
        evidence,
        termination: neural_stream_memory_ir_core::looped::Termination::Completed,
    }
}

/// Complete typed observation around one trace and decoded output.
#[must_use]
pub fn observation(
    trace: neural_stream_memory_ir_core::looped::StepTrace,
    decoded: crate::looped::Decoded,
) -> crate::looped::GenerationObservation {
    crate::looped::GenerationObservation {
        decoded,
        trace,
        prompt_tokens: 1_024,
        output_tokens: 256,
        elapsed_micros: 125_000,
        peak_memory_bytes: 3_221_225_472,
        faults: Vec::new(),
        private: None,
    }
}
