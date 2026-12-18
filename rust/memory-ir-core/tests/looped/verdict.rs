type Escalation = neural_stream_memory_ir_core::looped::Escalation;
type Denial = neural_stream_memory_ir_core::looped::EscalationDenial;
type Decision = neural_stream_memory_ir_core::looped::Decision;
type Reason = neural_stream_memory_ir_core::looped::BlockReason;

const fn outcome(
    member: crate::support::Member,
    is_eligible: bool,
    quality_ppm: u32,
) -> neural_stream_memory_ir_core::looped::ArmOutcome {
    neural_stream_memory_ir_core::looped::ArmOutcome {
        member,
        depth: 4,
        is_completed: true,
        is_eligible,
        quality_ppm,
    }
}

#[test]
fn upper_bound_requires_an_eligible_miss() {
    let decide = neural_stream_memory_ir_core::looped::decide_escalation;
    assert_eq!(
        decide(&[], 800_000),
        Escalation::Denied(Denial::NoEligibleResult)
    );
    let ineligible = [outcome(
        crate::support::Member::ThinkingCandidate,
        false,
        999_000,
    )];
    assert_eq!(
        decide(&ineligible, 800_000),
        Escalation::Denied(Denial::NoEligibleResult)
    );
    let mut incomplete = outcome(crate::support::Member::BaseControl, true, 100_000);
    incomplete.is_completed = false;
    assert_eq!(
        decide(&[incomplete], 800_000),
        Escalation::Denied(Denial::NoEligibleResult)
    );
    let met = [outcome(
        crate::support::Member::ThinkingCandidate,
        true,
        800_000,
    )];
    assert_eq!(decide(&met, 800_000), Escalation::Denied(Denial::TargetMet));
    let missed = [outcome(
        crate::support::Member::ThinkingCandidate,
        true,
        700_000,
    )];
    assert_eq!(decide(&missed, 800_000), Escalation::Permitted);
    let circular = [
        outcome(crate::support::Member::ThinkingCandidate, true, 700_000),
        outcome(crate::support::Member::UpperBound, true, 900_000),
    ];
    assert_eq!(
        decide(&circular, 800_000),
        Escalation::Denied(Denial::UpperBoundEvidence)
    );
}

// One member at one depth is one arm with one result. Two outcomes for the same
// arm contradict each other, so neither decides escalation, in either order.
#[test]
fn an_arm_reported_twice_decides_nothing() {
    let decide = neural_stream_memory_ir_core::looped::decide_escalation;
    let missed = outcome(crate::support::Member::ThinkingCandidate, true, 700_000);
    let ineligible = outcome(crate::support::Member::ThinkingCandidate, false, 700_000);
    // Controls: the eligible miss alone, or beside a distinct arm (another depth
    // of the same member, or another member at the same depth), permits.
    let mut shallower = ineligible;
    shallower.depth = 3;
    let mut other_member = ineligible;
    other_member.member = crate::support::Member::BaseControl;
    for outcomes in [
        &[missed][..],
        &[missed, shallower][..],
        &[missed, other_member][..],
    ] {
        assert_eq!(
            decide(outcomes, 800_000),
            Escalation::Permitted,
            "{outcomes:?}"
        );
    }
    assert_eq!(
        decide(&[missed, ineligible], 800_000),
        Escalation::Denied(Denial::DuplicateArm)
    );
    assert_eq!(
        decide(&[ineligible, missed], 800_000),
        Escalation::Denied(Denial::DuplicateArm)
    );
    // Identical copies of one arm's outcome are a repeated arm as well.
    assert_eq!(
        decide(&[missed, missed], 800_000),
        Escalation::Denied(Denial::DuplicateArm)
    );
}

// Quality and its target are parts per million with one million as the inclusive
// ceiling: a target above it can never be met and a quality above it was never
// measured, so either decides nothing.
#[test]
fn quality_or_target_above_one_million_ppm_decides_nothing() {
    let decide = neural_stream_memory_ir_core::looped::decide_escalation;
    let perfect = outcome(crate::support::Member::ThinkingCandidate, true, 1_000_000);
    // Control: a quality at the ceiling meets a target at the ceiling.
    assert_eq!(
        decide(&[perfect], 1_000_000),
        Escalation::Denied(Denial::TargetMet)
    );
    assert_eq!(
        decide(&[perfect], 1_000_001),
        Escalation::Denied(Denial::QualityOutOfRange)
    );
    let over = outcome(crate::support::Member::ThinkingCandidate, true, 1_000_001);
    assert_eq!(
        decide(&[over], 1_000_000),
        Escalation::Denied(Denial::QualityOutOfRange)
    );
    // Every outcome is bounded, including an ineligible one beside the
    // eligible miss: at the ceiling it permits, one above it decides nothing.
    let missed = outcome(crate::support::Member::ThinkingCandidate, true, 700_000);
    let mut shallower = outcome(crate::support::Member::ThinkingCandidate, false, 1_000_000);
    shallower.depth = 3;
    assert_eq!(decide(&[missed, shallower], 800_000), Escalation::Permitted);
    shallower.quality_ppm = 1_000_001;
    assert_eq!(
        decide(&[missed, shallower], 800_000),
        Escalation::Denied(Denial::QualityOutOfRange)
    );
}

#[test]
fn decision_distinguishes_blocked_not_adopted_and_admitted() {
    let complete = neural_stream_memory_ir_core::looped::DecisionFacts {
        required_sources: 2,
        admitted_sources: 2,
        is_runtime_observed: true,
        required_arms: 8,
        completed_arms: 8,
        winning_arms: 1,
    };
    let decide = neural_stream_memory_ir_core::looped::decide_adapter;
    assert_eq!(decide(complete), Decision::Admitted);
    let losing = neural_stream_memory_ir_core::looped::DecisionFacts {
        winning_arms: 0,
        ..complete
    };
    assert_eq!(decide(losing), Decision::NotAdopted);
    let unobserved = neural_stream_memory_ir_core::looped::DecisionFacts {
        is_runtime_observed: false,
        ..complete
    };
    assert_eq!(
        decide(unobserved),
        Decision::Blocked(Reason::RuntimeUnavailable)
    );
    let partial = neural_stream_memory_ir_core::looped::DecisionFacts {
        completed_arms: 7,
        ..complete
    };
    assert_eq!(
        decide(partial),
        Decision::Blocked(Reason::EvaluationIncomplete)
    );
    let unadmitted = neural_stream_memory_ir_core::looped::DecisionFacts {
        admitted_sources: 0,
        ..complete
    };
    assert_eq!(
        decide(unadmitted),
        Decision::Blocked(Reason::SourceNotAdmitted)
    );
}

// A verdict with no required sources or arms is vacuous and stays blocked.
#[test]
fn zero_required_sources_or_arms_block_adoption() {
    use neural_stream_memory_ir_core::looped::{
        decide_adapter, BlockReason, Decision, DecisionFacts,
    };

    let complete = DecisionFacts {
        required_sources: 2,
        admitted_sources: 2,
        is_runtime_observed: true,
        required_arms: 8,
        completed_arms: 8,
        winning_arms: 1,
    };
    assert_eq!(decide_adapter(complete), Decision::Admitted);
    let no_sources = DecisionFacts {
        required_sources: 0,
        admitted_sources: 0,
        ..complete
    };
    assert_eq!(
        decide_adapter(no_sources),
        Decision::Blocked(BlockReason::SourceNotAdmitted)
    );
    let no_arms = DecisionFacts {
        required_arms: 0,
        completed_arms: 0,
        ..complete
    };
    assert_eq!(
        decide_adapter(no_arms),
        Decision::Blocked(BlockReason::EvaluationIncomplete)
    );
}

// Only a completed arm can win: facts that report more winning arms than
// completed arms describe no evaluation, so adoption stays blocked.
#[test]
fn more_winning_than_completed_arms_block_adoption() {
    use neural_stream_memory_ir_core::looped::{
        decide_adapter, BlockReason, Decision, DecisionFacts,
    };

    let complete = DecisionFacts {
        required_sources: 2,
        admitted_sources: 2,
        is_runtime_observed: true,
        required_arms: 8,
        completed_arms: 8,
        winning_arms: 8,
    };
    // Control: every completed arm winning admits.
    assert_eq!(decide_adapter(complete), Decision::Admitted);
    let impossible = DecisionFacts {
        winning_arms: 9,
        ..complete
    };
    assert_eq!(
        decide_adapter(impossible),
        Decision::Blocked(BlockReason::EvaluationIncomplete)
    );
}

// Admitted sources and completed arms count members of the required sets, so
// neither can exceed its required total: such facts describe no admission or
// evaluation, and adoption stays blocked.
#[test]
fn counts_above_their_required_totals_block_adoption() {
    use neural_stream_memory_ir_core::looped::{
        decide_adapter, BlockReason, Decision, DecisionFacts,
    };

    let complete = DecisionFacts {
        required_sources: 2,
        admitted_sources: 2,
        is_runtime_observed: true,
        required_arms: 8,
        completed_arms: 8,
        winning_arms: 1,
    };
    // Control: exactly the required sources admitted and arms completed admits.
    assert_eq!(decide_adapter(complete), Decision::Admitted);
    let extra_source = DecisionFacts {
        admitted_sources: 3,
        ..complete
    };
    assert_eq!(
        decide_adapter(extra_source),
        Decision::Blocked(BlockReason::SourceNotAdmitted)
    );
    let extra_arm = DecisionFacts {
        completed_arms: 9,
        ..complete
    };
    assert_eq!(
        decide_adapter(extra_arm),
        Decision::Blocked(BlockReason::EvaluationIncomplete)
    );
}
