//! Visible pilot composition root.
//!
//! Every adapter is named here by exact identity. Startup admits the declared
//! selection against the frozen cohort before the shared host exists, so a
//! mismatch fails before any memory read or write.

/// Exact adapter contract selected for every role, in canonical role order.
pub const ADAPTERS: [(neural_stream_memory_ir_core::pilot::Role, &str); 9] = [
    (
        neural_stream_memory_ir_core::pilot::Role::Repository,
        "neural-stream.pilot-simulated-repository.v1",
    ),
    (
        neural_stream_memory_ir_core::pilot::Role::Query,
        "neural-stream.pilot-authoritative-scan.v1",
    ),
    (
        neural_stream_memory_ir_core::pilot::Role::Model,
        "neural-stream.runtime-coordination-deterministic-policy.v1",
    ),
    (
        neural_stream_memory_ir_core::pilot::Role::Evaluator,
        "neural-stream.pilot-matched-arm-oracle.v1",
    ),
    (
        neural_stream_memory_ir_core::pilot::Role::Authority,
        "neural-stream.pilot-fixture-authority.v1",
    ),
    (
        neural_stream_memory_ir_core::pilot::Role::Tool,
        "neural-stream.concatenative-skill-checker.v1",
    ),
    (
        neural_stream_memory_ir_core::pilot::Role::Trainer,
        "neural-stream.pilot-authority-gated-trainer.v1",
    ),
    (
        neural_stream_memory_ir_core::pilot::Role::Publication,
        "neural-stream.pilot-simulated-pointer.v1",
    ),
    (
        neural_stream_memory_ir_core::pilot::Role::Receipt,
        "neural-stream.pilot-blake3-receipt.v1",
    ),
];

/// Frozen protected-effect ceilings.
pub const CEILINGS: neural_stream_memory_ir_core::pilot::Ceilings =
    neural_stream_memory_ir_core::pilot::Ceilings {
        protected_effect_count: 16,
        tool_call_count: 4,
        resource_bytes: 65_536,
    };

/// Frozen authority epoch observed by the fixture authority adapter.
pub const AUTHORITY_EPOCH: u8 = 0xA0;

/// An admitted composition and the one shared simulated host it owns.
pub struct Root {
    composition: neural_stream_memory_ir_core::pilot::Composition,
    pub(super) host: super::simulator::Host,
}

impl Root {
    /// Admitted composition.
    #[must_use]
    pub const fn composition(&self) -> &neural_stream_memory_ir_core::pilot::Composition {
        &self.composition
    }

    /// Memory reads and writes observed by the shared host.
    #[must_use]
    pub const fn memory_io_count(&self) -> u32 {
        self.host.effects.memory_io_count()
    }
}

/// Identity of one adapter contract label.
#[must_use]
pub fn adapter_identity(label: &str) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    super::Domain("neural-stream.pilot-adapter.v1").named(label)
}

fn bindings() -> Vec<neural_stream_memory_ir_core::pilot::Binding> {
    ADAPTERS
        .iter()
        .map(
            |(role, label)| neural_stream_memory_ir_core::pilot::Binding {
                role: *role,
                identity: adapter_identity(label),
            },
        )
        .collect()
}

pub(super) fn frozen() -> neural_stream_memory_ir_core::pilot::FrozenCohort {
    neural_stream_memory_ir_core::pilot::FrozenCohort {
        bindings: bindings(),
        ceilings: CEILINGS,
        authority_epoch: super::id(AUTHORITY_EPOCH),
    }
}

/// The root's visible startup declaration.
#[must_use]
pub fn declaration() -> neural_stream_memory_ir_core::pilot::Declaration {
    neural_stream_memory_ir_core::pilot::Declaration {
        bindings: bindings(),
        ceilings: CEILINGS,
        authority_epoch: super::id(AUTHORITY_EPOCH),
    }
}

// r[impl memory_pilot.composition]
/// Admit the declaration, then construct the shared host.
///
/// # Errors
///
/// Returns [`super::Error::Composition`] before any host exists when the
/// declaration does not select the frozen cohort exactly.
pub fn compose(
    declared: &neural_stream_memory_ir_core::pilot::Declaration,
) -> Result<Root, super::Error> {
    let composition = neural_stream_memory_ir_core::pilot::compose(&frozen(), declared)
        .map_err(super::Error::Composition)?;
    let host = super::simulator::Host::new(&composition)?;
    debug_assert_eq!(host.effects.memory_io_count(), 0);
    Ok(Root { composition, host })
}

/// Run every stage in order until one is denied or interrupted.
///
/// # Errors
///
/// Returns a fixture or encoding failure outside the stage decisions.
pub fn run_path(root: &mut Root, control: super::Control) -> Result<super::Run, super::Error> {
    run_until(
        root,
        control,
        neural_stream_memory_ir_core::pilot::Stage::Rollback,
    )
}

/// Run stages in order through `last` inclusive, stopping at the first denial.
///
/// # Errors
///
/// Returns a fixture or encoding failure outside the stage decisions.
pub fn run_until(
    root: &mut Root,
    control: super::Control,
    last: neural_stream_memory_ir_core::pilot::Stage,
) -> Result<super::Run, super::Error> {
    let mut run = super::Run::new(control);
    for stage in neural_stream_memory_ir_core::pilot::STAGES
        .into_iter()
        .filter(|stage| *stage <= last)
    {
        if !run.step(&mut root.host, stage)? {
            break;
        }
    }
    Ok(run)
}
