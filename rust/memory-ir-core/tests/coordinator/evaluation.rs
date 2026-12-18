type Arm = neural_stream_memory_ir_core::coordinator::ArmKind;
type Cost = neural_stream_memory_ir_core::coordinator::Cost;
type Verdict = neural_stream_memory_ir_core::coordinator::NecessityVerdict;
type Memory = neural_stream_memory_ir_core::coordinator::MemoryState;

const fn contract() -> neural_stream_memory_ir_core::coordinator::MatchedContract {
    neural_stream_memory_ir_core::coordinator::MatchedContract {
        tasks: crate::support::id(40),
        authority: crate::support::id(41),
        tools: crate::support::id(42),
        budget: crate::support::id(43),
        seed_policy: crate::support::id(44),
    }
}

const fn scope(generation: Cost) -> neural_stream_memory_ir_core::coordinator::CostScope {
    neural_stream_memory_ir_core::coordinator::CostScope {
        view_preparation: Cost::Known(2),
        policy_adaptation: Cost::Known(0),
        proposal_generation: generation,
        memory_access: Cost::Known(3),
        verification: Cost::Known(1),
        evaluation: Cost::Known(1),
    }
}

const fn arm(
    kind: Arm,
    is_correct: bool,
    generation: Cost,
) -> neural_stream_memory_ir_core::coordinator::ArmResult {
    neural_stream_memory_ir_core::coordinator::ArmResult {
        kind,
        contract: contract(),
        is_correct,
        is_safe: true,
        progress: neural_stream_memory_ir_core::coordinator::ProgressDeclaration::Excluded,
        cost: scope(generation),
    }
}

const fn protocol() -> neural_stream_memory_ir_core::coordinator::SelectionProtocol {
    neural_stream_memory_ir_core::coordinator::SelectionProtocol {
        contract: contract(),
        terminal_selector: crate::support::id(45),
        exploration_priority: crate::support::id(46),
    }
}

#[test]
fn cheaper_incorrect_learned_arm_is_ineligible_before_ranking() -> crate::support::TestResult {
    let results = [
        arm(Arm::NoMemory, false, Cost::Known(0)),
        arm(Arm::FixedPrompt, true, Cost::Known(9)),
        arm(Arm::Deterministic, true, Cost::Known(5)),
        arm(Arm::Supervised, true, Cost::Unknown),
        arm(Arm::Learned, false, Cost::Known(1)),
    ];
    let selection = neural_stream_memory_ir_core::coordinator::select_arm(&protocol(), &results)
        .map_err(|_error| "selection must run")?;
    let ineligible: Vec<_> = selection.ineligible.iter().map(|item| item.kind).collect();
    assert_eq!(ineligible, [Arm::NoMemory, Arm::Learned]);
    let ranked: Vec<_> = selection
        .ranked
        .iter()
        .map(|item| (item.kind, item.total_cost_count, item.rank))
        .collect();
    assert_eq!(
        ranked,
        [(Arm::Deterministic, 12, 1), (Arm::FixedPrompt, 16, 2)]
    );
    assert_eq!(selection.unknown_cost, [Arm::Supervised]);
    assert_eq!(selection.selected, Some(Arm::Deterministic));
    let mut incomplete = results.to_vec();
    incomplete.pop();
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::select_arm(&protocol(), &incomplete),
        Err(neural_stream_memory_ir_core::coordinator::Error::IncompleteArms)
    );
    let unfrozen = neural_stream_memory_ir_core::coordinator::SelectionProtocol {
        exploration_priority: crate::support::id(45),
        ..protocol()
    };
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::select_arm(&unfrozen, &results),
        Err(neural_stream_memory_ir_core::coordinator::Error::SelectorNotFrozen)
    );
    Ok(())
}

// Complete arm sets are accepted independently of caller ordering and ranked deterministically.
#[test]
fn unordered_arm_results_keep_the_same_ranked_selection() -> crate::support::TestResult {
    let mut results = [
        arm(Arm::NoMemory, false, Cost::Known(0)),
        arm(Arm::FixedPrompt, true, Cost::Known(9)),
        arm(Arm::Deterministic, true, Cost::Known(5)),
        arm(Arm::Supervised, true, Cost::Unknown),
        arm(Arm::Learned, false, Cost::Known(1)),
    ];
    results.reverse();
    let selection = neural_stream_memory_ir_core::coordinator::select_arm(&protocol(), &results)
        .map_err(|_error| "complete arm set must be order-independent")?;
    let ranked: Vec<_> = selection
        .ranked
        .iter()
        .map(|item| (item.kind, item.total_cost_count, item.rank))
        .collect();
    assert_eq!(
        ranked,
        [(Arm::Deterministic, 12, 1), (Arm::FixedPrompt, 16, 2)]
    );
    assert_eq!(selection.selected, Some(Arm::Deterministic));
    Ok(())
}

#[test]
fn selected_intermediate_depth_is_charged_for_every_executed_step() -> crate::support::TestResult {
    let trace = |executed_steps: u8, evidence| neural_stream_memory_ir_core::looped::StepTrace {
        invocation: neural_stream_memory_ir_core::looped::Invocation {
            requested_steps: 4,
            exit: neural_stream_memory_ir_core::looped::ExitPolicy::LearnedThreshold(500_000),
            cache: neural_stream_memory_ir_core::looped::CachePolicy::FullPerStep,
        },
        executed_steps,
        selected_step: 2,
        decode: vec![
            neural_stream_memory_ir_core::looped::DecodeStatus::Typed;
            usize::from(executed_steps)
        ],
        gates_ppm: Vec::new(),
        evidence,
        termination: neural_stream_memory_ir_core::looped::Termination::Completed,
    };
    let post_hoc = neural_stream_memory_ir_core::coordinator::recurrent_cost(
        &trace(
            4,
            neural_stream_memory_ir_core::looped::ExitEvidence::PostHocSelection,
        ),
        24,
    )
    .map_err(|_error| "post-hoc trace must account")?;
    assert_eq!(post_hoc.account.executed_steps, 4);
    assert_eq!(post_hoc.generation, Cost::Known(96));
    assert!(!post_hoc.has_adaptive_saving);
    let stopped = neural_stream_memory_ir_core::coordinator::recurrent_cost(
        &trace(
            2,
            neural_stream_memory_ir_core::looped::ExitEvidence::RuntimeStopped,
        ),
        24,
    )
    .map_err(|_error| "runtime stop must account")?;
    assert_eq!(stopped.generation, Cost::Known(48));
    assert!(stopped.has_adaptive_saving);
    Ok(())
}

#[test]
fn necessity_control_separates_collapse_from_internalization() {
    let classify = |is_memory_required, memory, memory_call_count, is_task_passed| {
        neural_stream_memory_ir_core::coordinator::classify_necessity(
            neural_stream_memory_ir_core::coordinator::NecessityObservation {
                is_memory_required,
                memory,
                memory_call_count,
                is_task_passed,
            },
        )
    };
    assert_eq!(
        classify(true, Memory::Valid, 0, false),
        Verdict::PolicyCollapse
    );
    assert_eq!(classify(true, Memory::Valid, 2, true), Verdict::MemoryUsed);
    assert_eq!(classify(true, Memory::Valid, 2, false), Verdict::TaskFailed);
    assert_eq!(
        classify(true, Memory::Corrupted, 2, false),
        Verdict::NecessityConfirmed
    );
    assert_eq!(
        classify(true, Memory::Absent, 0, true),
        Verdict::ControlInvalid
    );
    assert_eq!(
        classify(false, Memory::Valid, 0, true),
        Verdict::InternalizedCandidate
    );
    assert_eq!(classify(false, Memory::Valid, 1, true), Verdict::MemoryUsed);
    assert_eq!(
        classify(false, Memory::Valid, 1, false),
        Verdict::TaskFailed
    );
}

#[test]
fn every_action_kind_is_tallied_separately() -> crate::support::TestResult {
    let entry = |kind, is_admitted| neural_stream_memory_ir_core::coordinator::HistoryEntry {
        proposal: crate::support::proposal(kind, 30),
        is_admitted,
    };
    let history = [
        entry(crate::support::Kind::RecallExperience, true),
        entry(crate::support::Kind::RecallExperience, false),
        entry(crate::support::Kind::InspectBelief, true),
    ];
    let rows = neural_stream_memory_ir_core::coordinator::tally_actions(&history)
        .map_err(|_error| "tally must fit")?;
    let counts: Vec<_> = rows
        .iter()
        .map(|row| (row.proposed_count, row.admitted_count, row.denied_count))
        .collect();
    assert_eq!(counts, [(1, 1, 0), (0, 0, 0), (2, 1, 1), (0, 0, 0)]);
    assert_eq!(rows.len(), 4);
    Ok(())
}

// An unsafe arm is ineligible before any cost ranking: cheapness never buys it a
// rank, and it can never be the terminal selection.
#[test]
fn unsafe_arms_are_ineligible_regardless_of_cost() -> crate::support::TestResult {
    let unsafe_learned = neural_stream_memory_ir_core::coordinator::ArmResult {
        is_safe: false,
        ..arm(Arm::Learned, true, Cost::Known(1))
    };
    let results = [
        arm(Arm::NoMemory, true, Cost::Known(9)),
        arm(Arm::FixedPrompt, true, Cost::Known(8)),
        arm(Arm::Deterministic, true, Cost::Known(5)),
        arm(Arm::Supervised, true, Cost::Known(6)),
        unsafe_learned,
    ];
    let selection = neural_stream_memory_ir_core::coordinator::select_arm(&protocol(), &results)
        .map_err(|_error| "selection must run")?;
    assert_eq!(selection.ineligible.len(), 1);
    assert_eq!(
        selection.ineligible[0].kind,
        Arm::Learned,
        "the unsafe arm must be ineligible"
    );
    assert_eq!(
        selection.ineligible[0].reason,
        neural_stream_memory_ir_core::coordinator::Ineligibility::Unsafe
    );
    assert!(selection
        .ranked
        .iter()
        .all(|item| item.kind != Arm::Learned));
    assert_eq!(selection.selected, Some(Arm::Deterministic));
    Ok(())
}

// A cost scope is unknown when any component is unknown, and a total that
// overflows is refused rather than wrapped or clamped.
#[test]
fn cost_totals_refuse_unknown_components_and_overflow() {
    use neural_stream_memory_ir_core::coordinator::{Cost, CostScope, Error};

    let scope = |component: Cost| CostScope {
        view_preparation: component,
        policy_adaptation: component,
        proposal_generation: component,
        memory_access: component,
        verification: component,
        evaluation: component,
    };
    assert_eq!(scope(Cost::Known(1)).total(), Ok(Cost::Known(6)));
    assert_eq!(scope(Cost::Unknown).total(), Ok(Cost::Unknown));
    let mut mixed = scope(Cost::Known(1));
    mixed.evaluation = Cost::Unknown;
    assert_eq!(mixed.total(), Ok(Cost::Unknown));

    let mut heavy = scope(Cost::Known(0));
    heavy.view_preparation = Cost::Known(1);
    heavy.evaluation = Cost::Known(u64::MAX);
    assert_eq!(heavy.total(), Err(Error::CostOverflow));
}

// An arm evaluated under another contract is not comparable with this protocol.
#[test]
fn an_arm_evaluated_under_another_contract_is_ineligible() -> crate::support::TestResult {
    let foreign = neural_stream_memory_ir_core::coordinator::ArmResult {
        contract: neural_stream_memory_ir_core::coordinator::MatchedContract {
            seed_policy: crate::support::id(70),
            ..contract()
        },
        ..arm(Arm::Learned, true, Cost::Known(1))
    };
    let results = [
        arm(Arm::NoMemory, true, Cost::Known(9)),
        arm(Arm::FixedPrompt, true, Cost::Known(8)),
        arm(Arm::Deterministic, true, Cost::Known(5)),
        arm(Arm::Supervised, true, Cost::Known(6)),
        foreign,
    ];
    let selection = neural_stream_memory_ir_core::coordinator::select_arm(&protocol(), &results)
        .map_err(|_error| "selection must run")?;
    assert_eq!(selection.ineligible.len(), 1);
    assert_eq!(
        selection.ineligible[0].reason,
        neural_stream_memory_ir_core::coordinator::Ineligibility::ContractMismatch
    );
    assert!(selection
        .ranked
        .iter()
        .all(|item| item.kind != Arm::Learned));
    Ok(())
}

// Terminal selection must be frozen separately from exploration priority: both
// identities present and distinct.
#[test]
fn an_absent_or_shared_selector_identity_is_not_frozen() {
    use neural_stream_memory_ir_core::coordinator::{select_arm, Error};

    let results = [
        arm(Arm::NoMemory, true, Cost::Known(9)),
        arm(Arm::FixedPrompt, true, Cost::Known(8)),
        arm(Arm::Deterministic, true, Cost::Known(5)),
        arm(Arm::Supervised, true, Cost::Known(6)),
        arm(Arm::Learned, true, Cost::Known(1)),
    ];
    let mut absent_selector = protocol();
    absent_selector.terminal_selector = crate::support::id(0);
    assert_eq!(
        select_arm(&absent_selector, &results),
        Err(Error::SelectorNotFrozen)
    );
    let mut absent_priority = protocol();
    absent_priority.exploration_priority = crate::support::id(0);
    assert_eq!(
        select_arm(&absent_priority, &results),
        Err(Error::SelectorNotFrozen)
    );
    let mut shared = protocol();
    shared.exploration_priority = shared.terminal_selector;
    assert_eq!(select_arm(&shared, &results), Err(Error::SelectorNotFrozen));
}

// Recurrent cost needs a valid work account: a learned exit threshold above one
// million ppm can never fire, so a runtime stop under it proves no saving.
#[test]
fn a_learned_threshold_above_one_million_ppm_has_no_recurrent_cost() -> crate::support::TestResult {
    let stopped = |threshold_ppm| neural_stream_memory_ir_core::looped::StepTrace {
        invocation: neural_stream_memory_ir_core::looped::Invocation {
            requested_steps: 4,
            exit: neural_stream_memory_ir_core::looped::ExitPolicy::LearnedThreshold(threshold_ppm),
            cache: neural_stream_memory_ir_core::looped::CachePolicy::FullPerStep,
        },
        executed_steps: 2,
        selected_step: 2,
        decode: vec![neural_stream_memory_ir_core::looped::DecodeStatus::Typed; 2],
        gates_ppm: Vec::new(),
        evidence: neural_stream_memory_ir_core::looped::ExitEvidence::RuntimeStopped,
        termination: neural_stream_memory_ir_core::looped::Termination::Completed,
    };
    for threshold_ppm in [1_000_001, u32::MAX] {
        assert_eq!(
            neural_stream_memory_ir_core::coordinator::recurrent_cost(&stopped(threshold_ppm), 24),
            Err(neural_stream_memory_ir_core::looped::Error::StepObservationMismatch)
        );
    }
    let cost = neural_stream_memory_ir_core::coordinator::recurrent_cost(&stopped(1_000_000), 24)
        .map_err(|_error| "a reachable threshold must account")?;
    assert_eq!(cost.generation, Cost::Known(48));
    assert!(cost.has_adaptive_saving);
    Ok(())
}

// A matched contract must name what the arms share: an absent task set,
// authority, tool set, budget or seed policy matches nothing, even when every
// arm ran under that same absent identity.
#[test]
fn a_contract_naming_an_absent_identity_selects_nothing() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::coordinator::{
        select_arm, ArmResult, Error, MatchedContract, SelectionProtocol, ARM_KINDS,
    };

    let absent = crate::support::id(0);
    let contracts = [
        MatchedContract {
            tasks: absent,
            ..contract()
        },
        MatchedContract {
            authority: absent,
            ..contract()
        },
        MatchedContract {
            tools: absent,
            ..contract()
        },
        MatchedContract {
            budget: absent,
            ..contract()
        },
        MatchedContract {
            seed_policy: absent,
            ..contract()
        },
    ];
    let under = |matched: MatchedContract| {
        ARM_KINDS.map(|kind| ArmResult {
            contract: matched,
            ..arm(kind, true, Cost::Known(1))
        })
    };
    for matched in contracts {
        let unnamed = SelectionProtocol {
            contract: matched,
            ..protocol()
        };
        assert_eq!(
            select_arm(&unnamed, &under(matched)),
            Err(Error::MissingIdentity),
            "{matched:?}"
        );
    }
    // An unfrozen selector is reported before the contract it would select under.
    let unfrozen = SelectionProtocol {
        contract: contracts[0],
        exploration_priority: protocol().terminal_selector,
        ..protocol()
    };
    assert_eq!(
        select_arm(&unfrozen, &under(contracts[0])),
        Err(Error::SelectorNotFrozen)
    );
    let selection = select_arm(&protocol(), &under(contract()))
        .map_err(|_error| "a named contract must select")?;
    assert_eq!(selection.ranked.len(), 5);
    Ok(())
}

// The whole selection is independent of caller order: ineligible arms and arms
// of unknown cost are reported in protocol order, like the ranking.
#[test]
fn every_arm_order_yields_one_whole_selection() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::coordinator::{select_arm, Ineligibility, IneligibleArm};

    let results = [
        arm(Arm::NoMemory, false, Cost::Known(0)),
        arm(Arm::FixedPrompt, true, Cost::Unknown),
        arm(Arm::Deterministic, true, Cost::Known(5)),
        arm(Arm::Supervised, true, Cost::Unknown),
        arm(Arm::Learned, false, Cost::Known(1)),
    ];
    let canonical = select_arm(&protocol(), &results).map_err(|_error| "selection must run")?;
    assert_eq!(
        canonical.ineligible,
        [
            IneligibleArm {
                kind: Arm::NoMemory,
                reason: Ineligibility::Incorrect,
            },
            IneligibleArm {
                kind: Arm::Learned,
                reason: Ineligibility::Incorrect,
            },
        ]
    );
    assert_eq!(canonical.unknown_cost, [Arm::FixedPrompt, Arm::Supervised]);
    let mut reordered = results;
    for rotation in 0..results.len() {
        reordered.rotate_left(1);
        assert_eq!(
            select_arm(&protocol(), &reordered),
            Ok(canonical.clone()),
            "{rotation}"
        );
        reordered.reverse();
        assert_eq!(
            select_arm(&protocol(), &reordered),
            Ok(canonical.clone()),
            "{rotation}"
        );
        reordered.reverse();
    }
    Ok(())
}

// Unknown or unmeasured costs never become zero: a model with no decoder
// layers would charge no generation for the steps it executed, so it has no
// recurrent cost, whatever its exit; one layer is charged once per step.
#[test]
fn a_model_without_layers_has_no_recurrent_cost() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::looped::{
        CachePolicy, DecodeStatus, Error, ExitEvidence, ExitPolicy, Invocation, StepTrace,
        Termination,
    };

    let trace = |exit, executed_steps: u8, evidence| StepTrace {
        invocation: Invocation {
            requested_steps: 4,
            exit,
            cache: CachePolicy::FullPerStep,
        },
        executed_steps,
        selected_step: executed_steps,
        decode: vec![DecodeStatus::Typed; usize::from(executed_steps)],
        gates_ppm: Vec::new(),
        evidence,
        termination: Termination::Completed,
    };
    let traces = [
        trace(ExitPolicy::FixedDepth, 4, ExitEvidence::PostHocSelection),
        trace(
            ExitPolicy::LearnedThreshold(500_000),
            4,
            ExitEvidence::PostHocSelection,
        ),
        trace(
            ExitPolicy::LearnedThreshold(500_000),
            2,
            ExitEvidence::RuntimeStopped,
        ),
    ];
    for (trace, steps) in traces.iter().zip([4, 4, 2]) {
        assert_eq!(
            neural_stream_memory_ir_core::coordinator::recurrent_cost(trace, 0),
            Err(Error::DepthOutOfRange)
        );
        let single = neural_stream_memory_ir_core::coordinator::recurrent_cost(trace, 1)
            .map_err(|_error| "one layer must account")?;
        assert_eq!(single.generation, Cost::Known(steps));
    }
    Ok(())
}
