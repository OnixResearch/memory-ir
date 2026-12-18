pub type Error = neural_stream_memory_ir_core::looped::Error;
pub type Member = neural_stream_memory_ir_core::looped::CohortMember;

pub const REVISION: &str = "3aaa2224253a92ca45cf2e3d427c360e1ef9c93d";

pub const fn id(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

pub fn commit() -> [u8; 20] {
    match neural_stream_memory_ir_core::looped::RevisionPin::parse(REVISION) {
        neural_stream_memory_ir_core::looped::RevisionPin::Commit(bytes) => bytes,
        neural_stream_memory_ir_core::looped::RevisionPin::Mutable => [0; 20],
    }
}

pub fn registration() -> neural_stream_memory_ir_core::looped::Registration {
    neural_stream_memory_ir_core::looped::Registration {
        member: Member::ThinkingCandidate,
        repository: id(1),
        revision: commit(),
        files: id(2),
        notice: Some(id(3)),
        code: neural_stream_memory_ir_core::looped::CodeReview::Reviewed(id(4)),
        runtime: neural_stream_memory_ir_core::looped::RuntimePin::Pinned(id(5)),
    }
}

pub fn observation() -> neural_stream_memory_ir_core::looped::Observation {
    neural_stream_memory_ir_core::looped::Observation {
        member: Member::ThinkingCandidate,
        repository: id(1),
        revision: neural_stream_memory_ir_core::looped::RevisionPin::parse(REVISION),
        files: id(2),
        notice: Some(id(3)),
        code: id(4),
        runtime: id(5),
    }
}

pub fn trace(
    executed_steps: u8,
    evidence: neural_stream_memory_ir_core::looped::ExitEvidence,
) -> neural_stream_memory_ir_core::looped::StepTrace {
    neural_stream_memory_ir_core::looped::StepTrace {
        invocation: neural_stream_memory_ir_core::looped::Invocation {
            requested_steps: 4,
            exit: neural_stream_memory_ir_core::looped::ExitPolicy::LearnedThreshold(500_000),
            cache: neural_stream_memory_ir_core::looped::CachePolicy::FullPerStep,
        },
        executed_steps,
        selected_step: 2,
        decode: vec![
            neural_stream_memory_ir_core::looped::DecodeStatus::Typed;
            usize::from(executed_steps)
        ],
        gates_ppm: vec![600_000; usize::from(executed_steps)],
        evidence,
        termination: neural_stream_memory_ir_core::looped::Termination::Completed,
    }
}
