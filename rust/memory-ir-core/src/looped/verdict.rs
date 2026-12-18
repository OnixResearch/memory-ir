/// Why the adapter decision is blocked.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BlockReason {
    /// A required cohort source failed fail-closed admission, or more sources were
    /// reported admitted than are required.
    SourceNotAdmitted,
    /// No pinned inference runtime produced observations.
    RuntimeUnavailable,
    /// The frozen fixed-depth matrix did not complete, or its arm counts are
    /// inconsistent: more arms completed than are required, or more won than
    /// completed.
    EvaluationIncomplete,
}

/// Explicit adapter decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Decision {
    /// Exact identities may be offered to a downstream composition root.
    Admitted,
    /// Required evidence could not be produced; the adapter stays inactive.
    Blocked(BlockReason),
    /// The completed evaluation found no winning eligible Ouro arm.
    NotAdopted,
}

/// Explicit decision facts supplied by the evaluation shell.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DecisionFacts {
    /// Required pilot sources.
    pub required_sources: u8,
    /// Required sources that passed admission.
    pub admitted_sources: u8,
    /// A pinned runtime produced typed observations.
    pub is_runtime_observed: bool,
    /// Required fixed-depth arms.
    pub required_arms: u8,
    /// Required fixed-depth arms that completed.
    pub completed_arms: u8,
    /// Eligible Ouro arms that beat every simpler eligible baseline; only a
    /// completed arm can win.
    pub winning_arms: u8,
}

/// Decide admitted, blocked, or not-adopted without weakening any gate.
#[must_use]
pub const fn decide_adapter(facts: DecisionFacts) -> Decision {
    if facts.required_sources == 0 || facts.admitted_sources != facts.required_sources {
        return Decision::Blocked(BlockReason::SourceNotAdmitted);
    }
    if !facts.is_runtime_observed {
        return Decision::Blocked(BlockReason::RuntimeUnavailable);
    }
    if facts.required_arms == 0
        || facts.completed_arms != facts.required_arms
        || facts.winning_arms > facts.completed_arms
    {
        return Decision::Blocked(BlockReason::EvaluationIncomplete);
    }
    if facts.winning_arms == 0 {
        return Decision::NotAdopted;
    }
    Decision::Admitted
}
