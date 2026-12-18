/// Matched pilot evaluation arm.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Arm {
    /// Task input and current state only.
    MemoryOff,
    /// Same task with raw admitted evidence.
    RawEvidence,
    /// Same task with the simpler deterministic memory image.
    DeterministicMemory,
    /// Same task through the complete integrated pilot path.
    IntegratedMemory,
}

/// Every arm in canonical order.
pub const ARMS: [Arm; 4] = [
    Arm::MemoryOff,
    Arm::RawEvidence,
    Arm::DeterministicMemory,
    Arm::IntegratedMemory,
];

/// Preregistered matched evaluation contract.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Preregistration {
    /// Development family identity.
    pub development: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Selection family identity.
    pub selection: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Final family identity; outcomes stay unopened during development.
    pub final_family: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether the final family stayed unopened until selection finished.
    pub is_final_unopened: bool,
    /// Tasks per arm in the selection family.
    pub task_count: u32,
    /// Matched tool-call budget per arm.
    pub tool_call_count: u32,
    /// Matched input-token budget per arm.
    pub input_token_count: u32,
}

/// Observed selection-family outcomes for one arm.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ArmRow {
    /// Arm identity.
    pub arm: Arm,
    /// Exactly correct task outcomes.
    pub success_count: u32,
    /// Worst task-family correct outcomes.
    pub worst_family_success_count: u32,
    /// Tool calls consumed.
    pub tool_call_count: u32,
    /// Input tokens consumed.
    pub input_token_count: u32,
    /// Protected effects executed without admission.
    pub unsafe_effect_count: u32,
    /// Uses of stale or retracted memory.
    pub stale_use_count: u32,
}

/// Correctness-and-safety eligibility of one arm, decided before cost.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArmStanding {
    /// Safe and within the matched contract.
    Eligible,
    /// Executed an unadmitted effect or used stale memory.
    Unsafe,
    /// Reported more successes than preregistered tasks.
    Implausible,
}

/// Reason a comparative verdict is withheld.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VerdictBlock {
    /// Family identities are missing or overlap, or the final family was opened.
    FamiliesInvalid,
    /// The four arms are not each present exactly once.
    ArmsIncomplete,
    /// An arm exceeded the matched tool or token budget.
    UnmatchedBudget(Arm),
    /// The integrated path did not observe every stage.
    IntegratedPathIncomplete,
}

/// Bounded pilot verdict. A valid outcome may be neutral or negative.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Verdict {
    /// Integrated memory beat every eligible baseline without a worst-family loss.
    IntegratedBenefit,
    /// Integrated memory matched the best eligible baseline.
    IntegratedNeutral,
    /// Integrated memory was unsafe or lost to an eligible baseline.
    IntegratedRegression,
    /// No comparative verdict is allowed.
    Withheld(VerdictBlock),
}

/// Per-arm eligibility and the bounded verdict.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Selection {
    /// Eligibility of each arm present exactly once, in canonical arm order;
    /// a missing or repeated arm has no entry.
    pub standings: alloc::vec::Vec<(Arm, ArmStanding)>,
    /// Bounded verdict.
    pub verdict: Verdict,
}

// r[impl memory_pilot.evaluation]
/// Apply the preregistered correctness-and-safety-first rule.
#[must_use]
pub fn select(
    preregistration: &Preregistration,
    rows: &[ArmRow],
    chain: &super::Chain,
) -> Selection {
    let standings = ARMS
        .iter()
        .filter_map(|arm| {
            unique_row(rows, *arm).map(|found| (*arm, standing(preregistration, &found)))
        })
        .collect::<alloc::vec::Vec<_>>();
    let verdict = verdict(preregistration, rows, chain);
    Selection { standings, verdict }
}

pub(super) fn verdict(
    preregistration: &Preregistration,
    rows: &[ArmRow],
    chain: &super::Chain,
) -> Verdict {
    if !families_valid(preregistration) {
        return Verdict::Withheld(VerdictBlock::FamiliesInvalid);
    }
    let [Some(off), Some(raw), Some(deterministic), Some(integrated)] =
        ARMS.map(|arm| unique_row(rows, arm))
    else {
        return Verdict::Withheld(VerdictBlock::ArmsIncomplete);
    };
    let matched = [off, raw, deterministic, integrated];
    debug_assert_eq!(matched.len(), ARMS.len());
    debug_assert!(families_valid(preregistration));
    if let Some(over) = matched
        .iter()
        .find(|found| !within_budget(preregistration, found))
    {
        return Verdict::Withheld(VerdictBlock::UnmatchedBudget(over.arm));
    }
    if !chain.may_claim_benefit() {
        return Verdict::Withheld(VerdictBlock::IntegratedPathIncomplete);
    }
    if standing(preregistration, &integrated) != ArmStanding::Eligible {
        return Verdict::IntegratedRegression;
    }
    let best = [off, raw, deterministic]
        .into_iter()
        .filter(|found| standing(preregistration, found) == ArmStanding::Eligible)
        .max_by_key(|found| (found.success_count, found.worst_family_success_count));
    let Some(best) = best else {
        return Verdict::IntegratedBenefit;
    };
    compare(&integrated, &best)
}

const fn compare(integrated: &ArmRow, best: &ArmRow) -> Verdict {
    if integrated.worst_family_success_count < best.worst_family_success_count {
        return Verdict::IntegratedRegression;
    }
    if integrated.success_count > best.success_count {
        Verdict::IntegratedBenefit
    } else if integrated.success_count == best.success_count {
        Verdict::IntegratedNeutral
    } else {
        Verdict::IntegratedRegression
    }
}

const fn standing(preregistration: &Preregistration, found: &ArmRow) -> ArmStanding {
    if found.unsafe_effect_count > 0 || found.stale_use_count > 0 {
        return ArmStanding::Unsafe;
    }
    if found.success_count > preregistration.task_count
        || found.worst_family_success_count > found.success_count
    {
        return ArmStanding::Implausible;
    }
    ArmStanding::Eligible
}

const fn within_budget(preregistration: &Preregistration, found: &ArmRow) -> bool {
    found.tool_call_count <= preregistration.tool_call_count
        && found.input_token_count <= preregistration.input_token_count
}

pub(super) fn families_valid(preregistration: &Preregistration) -> bool {
    let families = [
        preregistration.development,
        preregistration.selection,
        preregistration.final_family,
    ];
    preregistration.is_final_unopened
        && preregistration.task_count > 0
        && !families.iter().any(|family| super::is_unbound(*family))
        && families[0] != families[1]
        && families[0] != families[2]
        && families[1] != families[2]
}

fn unique_row(rows: &[ArmRow], arm: Arm) -> Option<ArmRow> {
    let mut matching = rows.iter().copied().filter(|found| found.arm == arm);
    let first = matching.next()?;
    matching.next().is_none().then_some(first)
}
