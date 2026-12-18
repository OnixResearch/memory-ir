pub type TestResult = Result<(), &'static str>;

pub const fn id(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

pub const CEILINGS: neural_stream_memory_ir_core::pilot::Ceilings =
    neural_stream_memory_ir_core::pilot::Ceilings {
        protected_effect_count: 4,
        tool_call_count: 6,
        resource_bytes: 4096,
    };

pub fn bindings() -> Vec<neural_stream_memory_ir_core::pilot::Binding> {
    neural_stream_memory_ir_core::pilot::ROLES
        .iter()
        .zip(10_u8..)
        .map(
            |(role, byte)| neural_stream_memory_ir_core::pilot::Binding {
                role: *role,
                identity: id(byte),
            },
        )
        .collect()
}

pub fn frozen() -> neural_stream_memory_ir_core::pilot::FrozenCohort {
    neural_stream_memory_ir_core::pilot::FrozenCohort {
        bindings: bindings(),
        ceilings: CEILINGS,
        authority_epoch: id(90),
    }
}

pub fn declared() -> neural_stream_memory_ir_core::pilot::Declaration {
    neural_stream_memory_ir_core::pilot::Declaration {
        bindings: bindings(),
        ceilings: CEILINGS,
        authority_epoch: id(90),
    }
}

/// Observed facts for one stage whose predecessor is the prior stage output.
pub fn observed(
    stage: neural_stream_memory_ir_core::pilot::Stage,
) -> neural_stream_memory_ir_core::pilot::StageFacts {
    let ordinal = stage_byte(stage);
    neural_stream_memory_ir_core::pilot::StageFacts {
        stage,
        standing: neural_stream_memory_ir_core::pilot::Standing::Observed,
        input: id(ordinal.wrapping_add(100)),
        output: id(ordinal),
        policy: id(200),
        authority: id(201),
        predecessor: stage.predecessor().map(|previous| {
            neural_stream_memory_ir_core::pilot::Predecessor {
                stage: previous,
                standing: neural_stream_memory_ir_core::pilot::Standing::Observed,
                output: id(stage_byte(previous)),
            }
        }),
    }
}

pub fn stage_byte(stage: neural_stream_memory_ir_core::pilot::Stage) -> u8 {
    neural_stream_memory_ir_core::pilot::STAGES
        .iter()
        .zip(1_u8..)
        .find(|(candidate, _byte)| **candidate == stage)
        .map_or(0, |(_candidate, byte)| byte)
}

/// Bind every stage through `last` inclusive.
pub fn chain_through(
    last: neural_stream_memory_ir_core::pilot::Stage,
) -> Result<
    neural_stream_memory_ir_core::pilot::Chain,
    neural_stream_memory_ir_core::pilot::ChainError,
> {
    let mut chain = neural_stream_memory_ir_core::pilot::Chain::new();
    for stage in neural_stream_memory_ir_core::pilot::STAGES
        .iter()
        .copied()
        .filter(|stage| *stage <= last)
    {
        let (next, bound) = chain.bind(observed(stage));
        bound?;
        chain = next;
    }
    Ok(chain)
}
