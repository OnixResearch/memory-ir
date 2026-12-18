//! Pure external looped-language-model admission, work, escalation, and decision policy.
//!
//! The module receives already hashed source identities, typed recurrent-step
//! observations, and explicit evaluation facts. Snapshot retrieval, hashing,
//! custom inference code, tokenizers, tensors, devices, caches, clocks,
//! timeouts, cancellation, and receipts remain in shells. No decision here
//! grants memory, tool, promotion, controller, or deployment authority.

mod accounting;
mod cohort;
mod issue;
mod registry;
mod verdict;

pub use accounting::{
    account_work, CachePolicy, DecodeStatus, ExitEvidence, ExitPolicy, Invocation, StepTrace,
    Termination, WorkAccount,
};
pub use cohort::{decide_escalation, ArmOutcome, Escalation, EscalationDenial};
pub use issue::Error;
pub use registry::{
    admit_source, Admission, CodeReview, CohortMember, Observation, Registration, RevisionPin,
    RuntimePin,
};
pub use verdict::{decide_adapter, BlockReason, Decision, DecisionFacts};

/// Trained recurrent depth. Deeper fixed-depth arms are excluded.
pub const TRAINED_DEPTH: u8 = 4;
