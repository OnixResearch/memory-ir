/// One completed or incomplete fixed-depth arm result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ArmOutcome {
    /// Evaluated cohort member.
    pub member: super::CohortMember,
    /// Actual fixed execution depth.
    pub depth: u8,
    /// The frozen evaluation completed for this arm.
    pub is_completed: bool,
    /// The arm passed every correctness-first eligibility gate.
    pub is_eligible: bool,
    /// Held-out quality in parts per million.
    pub quality_ppm: u32,
}

/// Why the 2.6B upper bound may not run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EscalationDenial {
    /// No completed eligible 1.4B arm exists.
    NoEligibleResult,
    /// An eligible 1.4B arm already met the quality target.
    TargetMet,
    /// Upper-bound results cannot justify their own escalation.
    UpperBoundEvidence,
    /// Two outcomes report the same member and depth, so that arm has no single
    /// result.
    DuplicateArm,
    /// The target or an outcome quality exceeds one million parts per million.
    QualityOutOfRange,
}

/// Frozen escalation rule outcome.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Escalation {
    /// The upper bound may be requested.
    Permitted,
    /// The upper bound must not be downloaded or loaded.
    Denied(EscalationDenial),
}

/// Permit the upper bound only when an eligible 1.4B arm misses the target.
///
/// Quality and target are parts per million: a value above one million is
/// denied as [`EscalationDenial::QualityOutOfRange`]. Each member and depth is
/// one arm: outcomes that repeat an arm are denied as
/// [`EscalationDenial::DuplicateArm`], whatever their order.
#[must_use]
pub fn decide_escalation(outcomes: &[ArmOutcome], target_ppm: u32) -> Escalation {
    let is_in_range = target_ppm <= 1_000_000
        && outcomes
            .iter()
            .all(|outcome| outcome.quality_ppm <= 1_000_000);
    if !is_in_range {
        return Escalation::Denied(EscalationDenial::QualityOutOfRange);
    }
    let mut arms = alloc::collections::BTreeSet::new();
    if !outcomes
        .iter()
        .all(|outcome| arms.insert((outcome.member, outcome.depth)))
    {
        return Escalation::Denied(EscalationDenial::DuplicateArm);
    }
    if outcomes
        .iter()
        .any(|outcome| outcome.member == super::CohortMember::UpperBound)
    {
        return Escalation::Denied(EscalationDenial::UpperBoundEvidence);
    }
    let best = outcomes
        .iter()
        .filter(|outcome| outcome.is_completed && outcome.is_eligible)
        .filter(|outcome| (1..=super::TRAINED_DEPTH).contains(&outcome.depth))
        .map(|outcome| outcome.quality_ppm)
        .max();
    match best {
        None => Escalation::Denied(EscalationDenial::NoEligibleResult),
        Some(quality) if quality >= target_ppm => Escalation::Denied(EscalationDenial::TargetMet),
        Some(_) => Escalation::Permitted,
    }
}
