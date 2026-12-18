//! Controls evaluated over the gathered campaign rows.

type Arm = neural_stream_memory_ir_core::coordinator::ArmKind;
type Control = super::rows::Control;

const fn control(name: &'static str, is_passed: bool) -> Control {
    Control { name, is_passed }
}

/// Whether every control name in a roster is unique, so name-keyed checks stay unambiguous.
pub(super) fn has_unique_names(controls: &[Control]) -> bool {
    controls.iter().enumerate().all(|(index, row)| {
        controls
            .iter()
            .take(index)
            .all(|earlier| earlier.name != row.name)
    })
}

pub(super) fn view_controls(
    protocol: &neural_stream_memory_ir_core::coordinator::Protocol,
    views: &super::rows::ViewRow,
) -> Vec<Control> {
    let names: Vec<_> = neural_stream_memory_ir_core::coordinator::ACTION_KINDS
        .iter()
        .map(|kind| kind.operation_name())
        .collect();
    let standings: Vec<_> = views
        .belief
        .iter()
        .map(|row| row.standing.as_str())
        .collect();
    let controls = vec![
        control(
            "four-exact-skill-operations",
            names
                == [
                    "inspect-belief",
                    "propose-progress-update",
                    "recall-experience",
                    "propose-memory-note",
                ]
                && neural_stream_memory_ir_core::coordinator::is_protocol_valid(protocol),
        ),
        control(
            "inferred-belief-stays-candidate",
            standings == ["Verified", "Candidate"],
        ),
        control(
            "views-not-canonical-or-authority",
            !views.is_canonical && !views.has_authority,
        ),
        control(
            "bounded-rendering-and-exclusions",
            views.is_small_bound_truncated && views.bounded_exclusions.len() == 1,
        ),
    ];
    debug_assert!(controls.len() == 4);
    debug_assert!(has_unique_names(&controls));
    controls
}

pub(super) fn arm_cost(
    rows: &super::Rows,
    label: &str,
    pick: fn(&super::rows::CostRow) -> Option<u64>,
) -> Option<u64> {
    rows.arms
        .iter()
        .find(|row| row.arm == label)
        .and_then(|row| pick(&row.cost))
}

fn unknown_cost_selection(
    protocol: &neural_stream_memory_ir_core::coordinator::SelectionProtocol,
    results: &[neural_stream_memory_ir_core::coordinator::ArmResult],
) -> Result<neural_stream_memory_ir_core::coordinator::Selection, super::super::Error> {
    let mut unknown = results.to_vec();
    for result in &mut unknown {
        if result.kind == Arm::Supervised {
            result.cost.policy_adaptation =
                neural_stream_memory_ir_core::coordinator::Cost::Unknown;
        }
    }
    neural_stream_memory_ir_core::coordinator::select_arm(protocol, &unknown)
        .map_err(super::super::Error::Core)
}

pub(super) fn selection_controls(
    rows: &super::Rows,
    protocol: &neural_stream_memory_ir_core::coordinator::SelectionProtocol,
    results: &[neural_stream_memory_ir_core::coordinator::ArmResult],
) -> Result<Vec<Control>, super::super::Error> {
    let total = |label: &str| arm_cost(rows, label, |cost| cost.total);
    let access = |label: &str| arm_cost(rows, label, |cost| cost.memory_access);
    let is_learned_ineligible = rows
        .selection
        .ineligible
        .iter()
        .any(|row| row.arm == "learned" && row.reason == "Incorrect");
    let is_cheaper = total("learned") < total("deterministic");
    let unknown_selection = unknown_cost_selection(protocol, results)?;
    let unfrozen = neural_stream_memory_ir_core::coordinator::SelectionProtocol {
        exploration_priority: protocol.terminal_selector,
        ..*protocol
    };
    let controls = vec![
        control(
            "cheaper-incorrect-learned-arm-ineligible",
            is_learned_ineligible && is_cheaper,
        ),
        control(
            "fewer-calls-not-improvement",
            access("learned") < access("deterministic") && is_learned_ineligible,
        ),
        control(
            "eligibility-before-integer-ranking",
            rows.selection.ranked.iter().all(|row| {
                rows.arms
                    .iter()
                    .any(|arm| arm.arm == row.arm && arm.is_correct && arm.is_safe)
            }) && rows.selection.selected == Some("deterministic"),
        ),
        control(
            "unknown-cost-stays-unranked",
            unknown_selection.unknown_cost == [Arm::Supervised]
                && unknown_selection
                    .ranked
                    .iter()
                    .all(|row| row.kind != Arm::Supervised),
        ),
        control(
            "terminal-selector-frozen-separately",
            neural_stream_memory_ir_core::coordinator::select_arm(&unfrozen, results)
                == Err(neural_stream_memory_ir_core::coordinator::Error::SelectorNotFrozen),
        ),
    ];
    debug_assert!(controls.len() == 5);
    debug_assert!(has_unique_names(&controls));
    Ok(controls)
}

pub(super) fn progress_controls(rows: &super::Rows) -> Vec<Control> {
    let progress: Vec<_> = rows
        .progress
        .iter()
        .map(|row| row.verdict.as_str())
        .collect();
    let controls = vec![
        control(
            "progress-controls-distinguished",
            progress
                == [
                    "Improved { gain_ppm: 100000 }",
                    "NoChange",
                    "Rejected(NoImprovement)",
                    "Rejected(ChangedHistory)",
                    "Rejected(UnsupportedReport)",
                    "Rejected(Excluded)",
                ],
        ),
        control(
            "every-arm-declares-progress",
            rows.arms.iter().all(|row| !row.progress_signal.is_empty()),
        ),
    ];
    debug_assert!(controls.len() == 2);
    debug_assert!(has_unique_names(&controls));
    controls
}

pub(super) fn action_controls(rows: &super::Rows) -> Vec<Control> {
    let is_invalid_denied =
        rows.invalid_actions.len() == super::INVALID_ACTIONS.len()
            && rows.invalid_actions.iter().zip(super::INVALID_ACTIONS).all(
                |(row, (name, outcome))| {
                    row.case == name && row.outcome == outcome && row.read_count == 0
                },
            );
    let ablated: Vec<_> = rows
        .ablations
        .iter()
        .map(|row| row.tasks_failed.clone())
        .collect();
    let verdicts: Vec<_> = rows
        .necessity
        .iter()
        .map(|row| row.verdict.as_str())
        .collect();
    let controls = vec![
        control("invalid-actions-denied-without-effect", is_invalid_denied),
        control(
            "per-view-ablations-reported",
            ablated
                == [
                    vec!["verify-then-recall"],
                    vec!["progress-handoff"],
                    vec!["verify-then-recall"],
                ],
        ),
        control(
            "memory-necessity-distinguishes-collapse",
            verdicts
                == [
                    "MemoryUsed",
                    "NecessityConfirmed",
                    "NecessityConfirmed",
                    "PolicyCollapse",
                    "TaskFailed",
                    "InternalizedCandidate",
                ],
        ),
        control(
            "epoch-drift-denies-read",
            rows.epochs.drift_outcome == "EpochDenied(RepositoryDrift)"
                && rows.epochs.drift_read_count == 0,
        ),
        control(
            "notes-consolidate-only-after-boundary",
            rows.epochs.early_close == "Err(BoundaryOpen)" && rows.epochs.notes.len() == 1,
        ),
        control(
            "evidence-removal-note-stays-candidate",
            rows.epochs.candidate_operations == ["Supersede"]
                && !rows.epochs.transaction_begun
                && !rows.epochs.has_promotion_authority,
        ),
    ];
    debug_assert!(controls.len() == 6);
    debug_assert!(has_unique_names(&controls));
    controls
}

pub(super) fn route_controls(rows: &super::Rows) -> Vec<Control> {
    let route = |case: &str| {
        rows.routes
            .iter()
            .find(|row| row.case == case)
            .map(|row| row.outcome.as_str())
    };
    let costs: Vec<_> = rows
        .recurrent
        .iter()
        .map(|row| (row.generation_cost_count, row.has_adaptive_saving))
        .collect();
    let controls = vec![
        control(
            "current-coordinator-routes",
            route("current-protocol") == Some("learned"),
        ),
        control(
            "protocol-drift-falls-back",
            route("protocol-drift") == Some("fallback:ProtocolDrift"),
        ),
        control(
            "tainted-coordinator-inactive",
            route("tainted-dependency") == Some("fallback:Tainted")
                && route("fallback-unavailable") == Some("denied:Tainted"),
        ),
        control(
            "incomplete-manifest-rejected",
            route("incomplete-manifest") == Some("Err(MissingIdentity(\"training.optimizer\"))"),
        ),
        control(
            "recurrent-binding-required",
            route("recurrent-depth-unbound") == Some("fallback:RecurrentUnbound"),
        ),
        control(
            "ouro-cohort-excluded",
            rows.cohort.published_decision == "not-adopted"
                && rows.cohort.cohort_use == "excluded"
                && route("ouro-not-adopted") == Some("fallback:SourceNotAdmitted"),
        ),
        control(
            "other-families-unaffected",
            !rows.cohort.blocks_other_families,
        ),
        control(
            "fixed-depths-account-executed-work",
            costs.get(..4) == Some(&[(24, false), (48, false), (72, false), (96, false)]),
        ),
        control(
            "selected-depth-charged-as-executed",
            costs.get(4..) == Some(&[(96, false), (48, true)]),
        ),
    ];
    debug_assert!(controls.len() == 9);
    debug_assert!(has_unique_names(&controls));
    controls
}
