/// Fresh repository identities obtained by the application shell.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Snapshot {
    /// Immutable repository epoch.
    pub epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Content-bound complete repository observation.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current policy, including fallback admission.
    pub policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Caller-supplied identities for one bounded quiescence attempt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Request {
    /// Stable idempotency identity. Retries must preserve it.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact repository facts for this request.
    pub snapshot: Snapshot,
    /// Admitted effect-adapter cohort.
    pub cohort: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Admitted host resource profile.
    pub resources: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact per-request resource budget.
    pub budget: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Exact scope shared by every step, authority observation, and effect result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Scope {
    /// Explicit request and host bindings.
    pub request: Request,
    /// Exact immutable candidate manifest.
    pub manifest: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact deterministic fallback to observe.
    pub fallback: super::super::FallbackBinding,
}

/// Required order before any later rebuild decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Step {
    /// Durably refuse new adapter requests.
    FenceRoutes,
    /// Disable the adapter and drain outstanding adapter requests.
    DisableAdapter,
    /// Observe the admitted fallback with the adapter omitted.
    ObserveFallback,
}

/// Authority-neutral command. Its presence is not permission to execute.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DispatchPlan {
    /// Complete exact effect scope.
    pub scope: Scope,
    /// Required next operation.
    pub step: Step,
    /// Accepted receipt for the preceding operation, if any.
    pub previous: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

/// Current externally authenticated facts, not neural output.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AuthorityFacts {
    /// Exact command admitted by the external authority.
    pub command: DispatchPlan,
    /// Current repository identities, checked again for each step.
    pub snapshot: Snapshot,
    /// Sealed external authority decision identity.
    pub decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether the external authority currently permits this effect.
    pub allowed: bool,
    /// Earliest valid authority observation time.
    pub observed_at: i64,
    /// Current time explicitly obtained by the shell.
    pub current_time: i64,
    /// Exclusive expiry, enforced again by the effect adapter.
    pub valid_until: i64,
}

/// Core-approved dispatch. Adapters still enforce live authority atomically.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AuthorizedDispatch {
    pub(super) command: DispatchPlan,
    pub(super) decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub(super) valid_until: i64,
}

impl AuthorizedDispatch {
    /// Exact command and idempotency key.
    #[must_use]
    pub const fn command(&self) -> DispatchPlan {
        self.command
    }

    /// Exact decision to recheck at the effect boundary.
    #[must_use]
    pub const fn decision(&self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.decision
    }

    /// Exclusive expiry to enforce at the effect boundary.
    #[must_use]
    pub const fn valid_until(&self) -> i64 {
        self.valid_until
    }
}

/// Domain meaning reported by an effect adapter, subject to core validation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EffectResult {
    /// New routes were durably fenced.
    RoutesFenced,
    /// Disablement was observed; the count must reach zero.
    AdapterDisabled {
        /// Adapter requests still in flight.
        remaining: u64,
    },
    /// An actual fallback execution was observed.
    FallbackObserved {
        /// Exact executed fallback.
        identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
        /// Whether execution omitted the disabled adapter.
        adapter_omitted: bool,
    },
}

/// Returned observation. Construction alone does not validate its claims.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Observation {
    /// Exact executed command.
    pub command: DispatchPlan,
    /// Authority enforced by the effect adapter.
    pub decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Content-bound observed receipt.
    pub receipt: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reported effect meaning.
    pub result: EffectResult,
}

/// Immutable accepted progress, bounded to three observations.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Session {
    pub(super) scope: Scope,
    pub(super) observations: alloc::vec::Vec<Observation>,
}

impl Session {
    /// Inspect accepted observations only, in execution order.
    #[must_use]
    pub fn observations(&self) -> &[Observation] {
        &self.observations
    }

    /// All three observations exist. This grants no rebuild or promotion right.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.observations.len() == 3
    }

    /// Return the next command, or none on completed-state replay.
    #[must_use]
    pub fn command(&self) -> Option<DispatchPlan> {
        let step = match self.observations.len() {
            0 => Step::FenceRoutes,
            1 => Step::DisableAdapter,
            2 => Step::ObserveFallback,
            _ => return None,
        };
        Some(DispatchPlan {
            scope: self.scope,
            step,
            previous: self.observations.last().map(|value| value.receipt),
        })
    }
}

/// Deterministic quiescence rejection, separate from infrastructure failures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// Required identity or request binding is absent or inconsistent.
    InvalidRequest,
    /// No remaining step exists.
    Complete,
    /// Authority does not cover the exact command or denies it.
    AuthorityDenied,
    /// Authority observation is future-dated or expired.
    AuthorityTime,
    /// The repository or policy changed after this session began.
    SnapshotDrift,
    /// A result has the wrong binding, duplicate receipt, or unsafe meaning.
    ObservationMismatch,
}
