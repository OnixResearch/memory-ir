/// Requested and executed recurrent depth plus exit and cache policies.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecurrentBinding {
    /// Requested depth, exit policy, and cache policy.
    pub invocation: crate::looped::Invocation,
    /// Executed depth observed during evaluation.
    pub executed_steps: u8,
}

/// Coordinator model architecture.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Architecture {
    /// Single-pass model.
    Standard,
    /// Recurrent model with its complete depth binding.
    Recurrent(RecurrentBinding),
}

/// Required model source and runtime admission decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SourceAdmission {
    /// Identity of the published decision.
    pub decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Published decision.
    pub decision: crate::looped::Decision,
}

/// A trained coordinator and every identity it must bind.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrainedCandidate {
    /// Complete parametric manifest with coordinator and fallback bindings.
    pub manifest: crate::materialization::AdapterManifest,
    /// Model source and runtime admission decision.
    pub source: SourceAdmission,
    /// Model architecture binding.
    pub architecture: Architecture,
}

/// Current routing facts supplied by the shell.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RouteFacts {
    /// Current action protocol identity.
    pub protocol_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current repository epoch.
    pub repository_epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether remediation reported taint or identity drift.
    pub is_tainted: bool,
    /// Whether the deterministic fallback is currently admitted.
    pub is_fallback_admitted: bool,
}

/// Why a learned coordinator stays inactive.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InactiveReason {
    /// The manifest has no coordinator binding.
    NotCoordinator,
    /// The coordinator was trained for another action protocol.
    ProtocolDrift,
    /// The coordinator was trained against another repository epoch.
    EpochDrift,
    /// A dependency or identity is tainted.
    Tainted,
    /// The model source or runtime decision did not admit the model.
    SourceNotAdmitted,
    /// The recurrent depth binding is incomplete or inconsistent, or its learned
    /// exit threshold exceeds one million parts per million.
    RecurrentUnbound,
}

/// Coordinator routing result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Route {
    /// The learned coordinator may propose actions for this scope.
    Learned {
        /// Admitted manifest identity.
        manifest: neural_stream_memory_ir_contracts_core::ContentIdentity,
        /// Source decision identity.
        source_decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    },
    /// The admitted deterministic fallback proposes actions instead.
    Fallback {
        /// Fallback binding from the manifest.
        binding: crate::materialization::FallbackBinding,
        /// Why the learned coordinator is inactive.
        reason: InactiveReason,
    },
    /// Neither the coordinator nor its fallback is admissible.
    Denied(InactiveReason),
}

/// Route a coordinator candidate or fall back without weakening any gate.
#[must_use]
pub fn route_trained(candidate: &TrainedCandidate, facts: RouteFacts) -> Route {
    let bindings = candidate.manifest.bindings();
    let reason = inactive_reason(candidate, facts);
    match reason {
        None => Route::Learned {
            manifest: bindings.identity,
            source_decision: candidate.source.decision_identity,
        },
        Some(reason) if facts.is_fallback_admitted => Route::Fallback {
            binding: bindings.fallback,
            reason,
        },
        Some(reason) => Route::Denied(reason),
    }
}

pub(super) fn inactive_reason(
    candidate: &TrainedCandidate,
    facts: RouteFacts,
) -> Option<InactiveReason> {
    let Some(coordinator) = candidate.manifest.bindings().coordinator else {
        return Some(InactiveReason::NotCoordinator);
    };
    if coordinator.action_protocol != facts.protocol_identity {
        return Some(InactiveReason::ProtocolDrift);
    }
    if coordinator.repository_epoch != facts.repository_epoch {
        return Some(InactiveReason::EpochDrift);
    }
    if facts.is_tainted {
        return Some(InactiveReason::Tainted);
    }
    let is_admitted = candidate.source.decision == crate::looped::Decision::Admitted
        && candidate.source.decision_identity.digest_bytes() != [0; 32];
    if !is_admitted {
        return Some(InactiveReason::SourceNotAdmitted);
    }
    debug_assert_eq!(coordinator.action_protocol, facts.protocol_identity);
    debug_assert!(!facts.is_tainted);
    if let Architecture::Recurrent(binding) = candidate.architecture {
        if !is_recurrent_bound(binding) {
            return Some(InactiveReason::RecurrentUnbound);
        }
    }
    None
}

/// Whether requested and executed depth are consistent with the exit policy.
///
/// A fixed-depth exit must execute the requested depth. A learned threshold is
/// a gate probability in parts per million, so one above one million can never
/// be reached and binds no exit.
#[must_use]
pub const fn is_recurrent_bound(binding: RecurrentBinding) -> bool {
    let requested = binding.invocation.requested_steps;
    let executed = binding.executed_steps;
    let is_requested_valid = requested >= 1 && requested <= crate::looped::TRAINED_DEPTH;
    let is_executed_valid = executed >= 1 && executed <= requested;
    let is_exit_consistent = match binding.invocation.exit {
        crate::looped::ExitPolicy::FixedDepth => executed == requested,
        crate::looped::ExitPolicy::LearnedThreshold(threshold_ppm) => threshold_ppm <= 1_000_000,
    };
    is_requested_valid && is_executed_valid && is_exit_consistent
}

/// Whether a model cohort is usable or recorded as excluded.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CohortUse {
    /// The exact admitted cohort may be offered through the policy adapter.
    Admitted,
    /// The cohort is excluded; other model families are unaffected.
    Excluded(crate::looped::Decision),
}

/// Map a published source and runtime decision to cohort use.
#[must_use]
pub const fn cohort_use(decision: crate::looped::Decision) -> CohortUse {
    if matches!(decision, crate::looped::Decision::Admitted) {
        CohortUse::Admitted
    } else {
        CohortUse::Excluded(decision)
    }
}
