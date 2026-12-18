//! Pure integrated memory-compiler pilot policy.
//!
//! The pilot composes every foundational memory stage into one bounded,
//! content-bound path. This core owns only deterministic decisions over
//! caller-supplied facts: the frozen composition identity and effect ceilings,
//! the observed predecessor chain, stage-specific effect authority, crash
//! recovery classification, and matched arm selection. Adapters, hashing,
//! clocks, simulated hosts, stage execution, and receipts remain in shells.
//! Nothing here executes an effect, grants authority, or claims production
//! readiness.

mod arms;
mod lineage;
mod permits;
mod restart;
mod roster;

pub use arms::{
    select, Arm, ArmRow, ArmStanding, Preregistration, Selection, Verdict, VerdictBlock, ARMS,
};
pub use lineage::{
    Chain, ChainError, Completion, FallbackClaim, Predecessor, Stage, StageFacts, Standing, STAGES,
};
pub use permits::{Admission, AuthorityFact, EffectDenial, EffectPolicy, EffectRequest, Ledger};
pub use restart::{classify, CrashFacts, CrashPoint, Recovery, RecoveryDecision, CRASH_POINTS};
pub use roster::{
    compose, Binding, Ceilings, Composition, CompositionError, Declaration, FrozenCohort, Role,
    ROLES,
};

/// Return whether an identity is the all-zero placeholder.
#[must_use]
pub fn is_unbound(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> bool {
    identity.digest_bytes() == [0; 32]
}
