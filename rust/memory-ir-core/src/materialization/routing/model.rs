/// Exact caller intent and current repository observation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Scope {
    /// Unique request identity, obtained outside the core.
    pub request: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact candidate manifest requested for inference.
    pub manifest: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current immutable repository snapshot and policy.
    pub snapshot: super::super::quiescence::Snapshot,
    /// Current task scope.
    pub task: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact inference input bytes, retained by the shell.
    pub input: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact admitted inference adapter cohort.
    pub cohort: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact admitted resource profile and limits.
    pub budget: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Explicit tensor-load ceiling covered by the exact authority scope.
    pub tensor_limit_bytes: u64,
}

/// Current inputs obtained through the authoritative repository adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Request {
    /// Complete identity of this routing attempt.
    pub scope: Scope,
    /// Current source and model facts; missing dependencies are not healthy.
    pub current: super::super::RemediationContext,
    /// Re-evaluation receipt for a derivative whose read-at-inference sources
    /// changed. Ignored unless remediation asks for re-evaluation.
    pub reevaluation: Option<super::super::ReevaluationReceipt>,
    /// An admitted exact-memory answer must take precedence over weights.
    pub exact_memory_override: bool,
}

/// Authenticated current authority for two distinct possible effects.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Authority {
    /// Exact request covered by this decision.
    pub scope: Scope,
    /// External decision identity, not a model-generated assertion.
    pub decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current permission for advisory adapter inference only.
    pub adapter_allowed: bool,
    /// Current permission for the exact fallback below.
    pub fallback: Option<super::super::FallbackBinding>,
    /// Earliest validity time.
    pub observed_at: i64,
    /// Current shell-observed time.
    pub current_time: i64,
    /// Exclusive expiry, checked again at the effect boundary.
    pub valid_until: i64,
}

/// Current verified fallback facts. A stale manifest is not fallback authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Fallback {
    /// The scope under which fallback admission was observed.
    pub scope: Scope,
    /// Current admitted deterministic implementation and disable evidence.
    pub binding: super::super::FallbackBinding,
    /// Current fallback admission, obtained outside the core.
    pub admitted: bool,
}

/// Observed lifecycle facts, authenticated and decoded by an external adapter.
/// These values are not evidence when supplied by a model or from a plan.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Evidence {
    /// Scope of the current route observation, including its snapshot.
    pub scope: Scope,
    /// Observed lifecycle state, not the manifest's structural validity.
    pub status: super::super::AdapterStatus,
    /// Observed external promotion receipt.
    pub promotion: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact verification report that passed every frozen gate.
    pub verification: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether this report passed; identity alone does not imply success.
    pub verified: bool,
    /// Exact stored tensor verified against actual bytes and format.
    pub tensor: super::super::TensorBinding,
    /// The current route fence, checked again atomically by the adapter.
    pub fenced: bool,
    /// Current admission of the verified disable path.
    pub disable_verified: bool,
}

/// Exact inference target; a fallback permit cannot load the adapter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Target {
    /// Advisory adapter tensor only.
    Adapter(super::super::TensorBinding),
    /// The independently admitted deterministic fallback only.
    Fallback(super::super::FallbackBinding),
}

/// An inference-only permit. It grants no memory, tool, or promotion authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Permit {
    pub(super) scope: Scope,
    pub(super) decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub(super) valid_until: i64,
    pub(super) not_before: i64,
    pub(super) target: Target,
}

impl Permit {
    /// Only this target can consume this permit.
    #[must_use]
    pub const fn target(self) -> Target {
        self.target
    }

    /// Exact request and snapshot to enforce atomically before inference.
    #[must_use]
    pub const fn scope(self) -> Scope {
        self.scope
    }

    /// External authority decision to recheck before inference.
    #[must_use]
    pub const fn decision(self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.decision
    }

    /// Earliest valid execution time.
    #[must_use]
    pub const fn not_before(self) -> i64 {
        self.not_before
    }

    /// Exclusive expiry. A returned plan does not freeze time or authority.
    #[must_use]
    pub const fn valid_until(self) -> i64 {
        self.valid_until
    }
}

/// Deterministic reason why the requested adapter cannot receive this request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reason {
    /// Scope or a required identity is missing or inconsistent.
    InvalidScope,
    /// An external observation or authority covers another scope.
    ObservationMismatch,
    /// Current authority denies the request or is outside its validity window.
    AuthorityDenied,
    /// Source, model, policy, compiler, or coordinator identity drifted.
    Tainted,
    /// A read-at-inference source changed and no admitted receipt re-evaluated
    /// the derivative on the current sources.
    Reevaluation,
    /// Lifecycle, tensor, verification, promotion, or disable facts are unsafe.
    NotRoutable,
    /// The task is outside the manifest scope.
    WrongTask,
    /// Exact explicit memory overrides parametric output.
    ExactMemory,
}

/// A plan only. The shell must observe any subsequent inference separately.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Decision {
    /// Permit advisory inference through the exact manifest.
    Adapter(Permit),
    /// Omit the adapter and use the separately admitted current fallback.
    Fallback {
        /// Permit restricted to the deterministic target.
        permit: Permit,
        /// Exact independently admitted fallback.
        binding: super::super::FallbackBinding,
        /// Reason that adapter inference was denied.
        reason: Reason,
    },
    /// Neither path has current permission and sufficient evidence.
    Denied(Reason),
}
