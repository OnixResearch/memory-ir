/// One injected process crash point.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum CrashPoint {
    /// The process stopped before the commit became durable.
    BeforeCommit,
    /// The process stopped after a durable commit and before publication.
    AfterCommit,
    /// The process stopped while publishing the committed epoch.
    DuringPublication,
    /// The process stopped after the commit was acknowledged.
    AfterAcknowledgement,
    /// The process stopped while disabling a dependent route.
    DuringDisablement,
    /// The process stopped while applying a rollback.
    DuringRollback,
}

/// Every crash point exercised by the campaign.
pub const CRASH_POINTS: [CrashPoint; 6] = [
    CrashPoint::BeforeCommit,
    CrashPoint::AfterCommit,
    CrashPoint::DuringPublication,
    CrashPoint::AfterAcknowledgement,
    CrashPoint::DuringDisablement,
    CrashPoint::DuringRollback,
];

/// Facts a shell observed after restarting from one crash.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CrashFacts {
    /// Injected crash point.
    pub point: CrashPoint,
    /// Whether the repository reports the commit durable after restart.
    pub is_commit_durable: bool,
    /// Whether the new epoch publication was observed.
    pub is_publication_observed: bool,
    /// Whether the interrupted unit of work had already produced an observed
    /// outside-world effect before the crash.
    pub is_external_effect_observed: bool,
    /// Whether the idempotency identity of the interrupted effect is recorded.
    pub has_idempotency_record: bool,
}

/// Recovery class the receipt must disclose.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Recovery {
    /// Re-run the interrupted operation under the same idempotency identity.
    Retry,
    /// Serve the prior admitted state until the interrupted step is observed.
    Fallback,
    /// Apply a compensating memory change; nothing outside memory is reversed.
    Compensation,
    /// An outside-world effect happened and cannot be reversed by rollback.
    IrreversibleExternalEffect,
}

/// Deterministic recovery decision for one crash.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecoveryDecision {
    /// Recovery class.
    pub recovery: Recovery,
    /// Whether the interrupted effect may execute again.
    pub is_effect_replay_allowed: bool,
    /// Whether memory returns to the prior admitted state. Memory restoration
    /// never reverses an outside-world effect.
    pub is_memory_restored: bool,
}

// r[impl memory_pilot.recovery]
/// Classify recovery after one observed crash.
#[must_use]
pub const fn classify(facts: &CrashFacts) -> RecoveryDecision {
    let decided = if facts.is_external_effect_observed {
        decision(Recovery::IrreversibleExternalEffect, false)
    } else {
        interrupted(facts)
    };
    debug_assert!(decided.is_memory_restored != matches!(decided.recovery, Recovery::Retry));
    if decided.is_effect_replay_allowed {
        debug_assert!(matches!(facts.point, CrashPoint::BeforeCommit));
        debug_assert!(!facts.has_idempotency_record);
    }
    decided
}

/// Classify an interrupted unit of work that produced no outside-world effect.
const fn interrupted(facts: &CrashFacts) -> RecoveryDecision {
    debug_assert!(!facts.is_external_effect_observed);
    let point = facts.point;
    if matches!(point, CrashPoint::BeforeCommit) {
        let is_fresh = !facts.is_commit_durable && !facts.has_idempotency_record;
        return decision(Recovery::Retry, is_fresh);
    }
    if matches!(
        point,
        CrashPoint::AfterCommit | CrashPoint::AfterAcknowledgement
    ) {
        return retry_if(facts.is_commit_durable);
    }
    if matches!(point, CrashPoint::DuringPublication) {
        return retry_if(facts.is_publication_observed);
    }
    if matches!(point, CrashPoint::DuringDisablement) {
        return decision(Recovery::Fallback, false);
    }
    debug_assert!(matches!(point, CrashPoint::DuringRollback));
    decision(Recovery::Compensation, false)
}

/// Retry once the interrupted step is observed; otherwise serve the fallback.
const fn retry_if(is_step_observed: bool) -> RecoveryDecision {
    if is_step_observed {
        decision(Recovery::Retry, false)
    } else {
        decision(Recovery::Fallback, false)
    }
}

const fn decision(recovery: Recovery, is_effect_replay_allowed: bool) -> RecoveryDecision {
    let is_memory_restored = !matches!(recovery, Recovery::Retry);
    RecoveryDecision {
        recovery,
        is_effect_replay_allowed,
        is_memory_restored,
    }
}
