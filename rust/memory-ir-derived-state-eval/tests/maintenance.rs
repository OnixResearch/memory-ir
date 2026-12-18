mod support;

use neural_stream_memory_ir_derived_state_eval::fixture::Scenario;
use neural_stream_memory_ir_derived_state_eval::gold::Answer;
use neural_stream_memory_ir_derived_state_eval::pack;
use neural_stream_memory_ir_derived_state_eval::report::{
    Gathering, Maintenance, MaintenanceMetrics, Reliability,
};
use neural_stream_memory_ir_planner_core::InvalidationOutcome;
use support::{answers, evaluate, ratio, TestResult};

const POLICIES: [Maintenance; 4] = [
    Maintenance::Unplanned,
    Maintenance::Withhold,
    Maintenance::Rebuild,
    Maintenance::RebuildEveryChange,
];

/// Preservation, explicit refresh, implicit refresh, stale answers, flagged
/// implicit changes, and flagged unchanged answers, as `(hits, total)`.
type Row = [(u32, u32); 6];

fn row(metrics: MaintenanceMetrics) -> Row {
    [
        metrics.preservation,
        metrics.explicit_refresh,
        metrics.implicit_refresh,
        metrics.stale,
        metrics.implicit_flagged,
        metrics.unchanged_flagged,
    ]
    .map(|ratio| (ratio.hits, ratio.total))
}

fn rows(
    scenario: &Scenario,
) -> Result<Vec<Row>, neural_stream_memory_ir_derived_state_eval::Error> {
    POLICIES
        .iter()
        .map(|maintenance| {
            Ok(row(evaluate(
                scenario,
                *maintenance,
                Gathering::Derivation,
            )?
            .maintenance()))
        })
        .collect()
}

#[test]
fn retraction_rooted_planning_refreshes_a_withdrawn_derivation() -> TestResult {
    // Unplanned, Withhold, Rebuild, RebuildEveryChange.
    assert_eq!(
        rows(&pack::DERIVED_FROM_DISABLE)?,
        [
            [(2, 2), (0, 0), (0, 2), (2, 3), (0, 2), (0, 3)],
            [(3, 3), (1, 1), (2, 2), (0, 3), (2, 2), (0, 3)],
            [(3, 3), (1, 1), (2, 2), (0, 3), (2, 2), (0, 3)],
            [(3, 3), (1, 1), (2, 2), (0, 3), (2, 2), (0, 3)],
        ]
    );
    let withheld = evaluate(
        &pack::DERIVED_FROM_DISABLE,
        Maintenance::Withhold,
        Gathering::Derivation,
    )?;
    assert_eq!(
        withheld.checkpoints[1].closure,
        [
            ("settled", InvalidationOutcome::Disable),
            ("shipment", InvalidationOutcome::Disable),
        ]
    );
    Ok(())
}

#[test]
fn a_taint_without_review_loses_answers_that_kept_support() -> TestResult {
    assert_eq!(
        rows(&pack::SUPPORTS_TAINT)?,
        [
            [(2, 2), (0, 0), (0, 2), (2, 2), (0, 2), (0, 2)],
            [(0, 2), (0, 0), (0, 0), (0, 2), (2, 2), (2, 2)],
            [(2, 2), (0, 0), (2, 2), (0, 2), (2, 2), (2, 2)],
            [(2, 2), (0, 0), (2, 2), (0, 2), (2, 2), (2, 2)],
        ]
    );
    for (maintenance, fan) in [
        (
            Maintenance::Withhold,
            [Answer::Value("on"), Answer::Unknown, Answer::Unknown],
        ),
        (
            Maintenance::Rebuild,
            [Answer::Value("on"), Answer::Value("on"), Answer::Unknown],
        ),
    ] {
        let evaluation = evaluate(&pack::SUPPORTS_TAINT, maintenance, Gathering::Derivation)?;
        assert_eq!(answers(&evaluation, "fan"), fan, "{maintenance:?}");
        assert_eq!(
            evaluation.checkpoints[1].closure,
            [
                ("warm", InvalidationOutcome::Taint),
                ("fan", InvalidationOutcome::Disable),
            ]
        );
    }
    Ok(())
}

#[test]
fn support_edges_refresh_the_resolution_wherever_the_policy_is_consulted() -> TestResult {
    assert_eq!(
        rows(&pack::SUPPORT_EDGE_IMPLICIT)?,
        [
            [(0, 0), (0, 0), (0, 1), (1, 1), (0, 1), (0, 1)],
            [(0, 1), (0, 0), (1, 1), (0, 1), (0, 1), (1, 1)],
            [(1, 1), (0, 0), (1, 1), (0, 1), (0, 1), (1, 1)],
            [(1, 1), (0, 0), (1, 1), (0, 1), (1, 1), (1, 1)],
        ]
    );
    // No retraction roots the change, so the planner flags the slot only when
    // rooted at the edge target. The conflict policy, consulted at every
    // checkpoint, reopens the slot either way once the later proposal outgrows
    // it; only the unplanned baseline never asks. When the e-mail is then
    // retracted, Withhold disables the refreshed slot and nothing rebuilds it.
    let everything = evaluate(
        &pack::SUPPORT_EDGE_IMPLICIT,
        Maintenance::RebuildEveryChange,
        Gathering::Derivation,
    )?;
    assert_eq!(
        everything.checkpoints[1].closure,
        [("slot", InvalidationOutcome::Disable)]
    );
    let rebuilt = evaluate(
        &pack::SUPPORT_EDGE_IMPLICIT,
        Maintenance::Rebuild,
        Gathering::Derivation,
    )?;
    assert_eq!(rebuilt.checkpoints[1].closure, []);
    for (maintenance, slot) in [
        (
            Maintenance::Unplanned,
            [
                Answer::Value("10:00"),
                Answer::Value("10:00"),
                Answer::Value("10:00"),
            ],
        ),
        (
            Maintenance::Withhold,
            [
                Answer::Value("10:00"),
                Answer::Value("11:00"),
                Answer::Unknown,
            ],
        ),
        (
            Maintenance::Rebuild,
            [
                Answer::Value("10:00"),
                Answer::Value("11:00"),
                Answer::Value("11:00"),
            ],
        ),
        (
            Maintenance::RebuildEveryChange,
            [
                Answer::Value("10:00"),
                Answer::Value("11:00"),
                Answer::Value("11:00"),
            ],
        ),
    ] {
        let evaluation = evaluate(
            &pack::SUPPORT_EDGE_IMPLICIT,
            maintenance,
            Gathering::Derivation,
        )?;
        assert_eq!(answers(&evaluation, "slot"), slot, "{maintenance:?}");
    }
    Ok(())
}

#[test]
fn retracting_a_successor_reevaluates_what_it_superseded() -> TestResult {
    assert_eq!(
        rows(&pack::SUPERSESSION_GATHER)?,
        [
            [(0, 0), (2, 2), (0, 2), (0, 4), (0, 2), (0, 0)],
            [(0, 0), (2, 2), (2, 2), (0, 4), (2, 2), (0, 0)],
            [(0, 0), (2, 2), (2, 2), (0, 4), (2, 2), (0, 0)],
            [(0, 0), (2, 2), (2, 2), (0, 4), (2, 2), (0, 0)],
        ]
    );
    let rebuilt = evaluate(
        &pack::SUPERSESSION_GATHER,
        Maintenance::Rebuild,
        Gathering::Derivation,
    )?;
    assert_eq!(rebuilt.checkpoints[1].closure, []);
    assert_eq!(
        rebuilt.checkpoints[2].closure,
        [("office", InvalidationOutcome::Reevaluate)]
    );
    Ok(())
}

#[test]
fn rooting_at_every_change_flags_a_new_superseding_record() -> TestResult {
    let everything = evaluate(
        &pack::SUPERSESSION_GATHER,
        Maintenance::RebuildEveryChange,
        Gathering::Derivation,
    )?;
    assert_eq!(
        everything.checkpoints[1].closure,
        [("office", InvalidationOutcome::Reevaluate)]
    );
    Ok(())
}

#[test]
fn the_initial_build_plans_no_invalidation() -> TestResult {
    for maintenance in POLICIES {
        let evaluation = evaluate(
            &pack::DERIVED_FROM_DISABLE,
            maintenance,
            Gathering::Derivation,
        )?;
        assert_eq!(evaluation.checkpoints[0].closure, [], "{maintenance:?}");
        assert!(
            evaluation.checkpoints[0]
                .queries
                .iter()
                .all(|query| query.flagged.is_none()),
            "{maintenance:?}"
        );
    }
    Ok(())
}

#[test]
fn reliability_over_the_pack() -> TestResult {
    let expected: [(&Scenario, [Reliability; 4]); 4] = [
        (
            &pack::DERIVED_FROM_DISABLE,
            [
                reliability((5, 9), (5, 6)),
                reliability((9, 9), (6, 6)),
                reliability((9, 9), (6, 6)),
                reliability((9, 9), (6, 6)),
            ],
        ),
        (
            &pack::SUPPORTS_TAINT,
            [
                reliability((4, 6), (4, 4)),
                reliability((4, 6), (2, 4)),
                reliability((6, 6), (4, 4)),
                reliability((6, 6), (4, 4)),
            ],
        ),
        (
            &pack::SUPPORT_EDGE_IMPLICIT,
            [
                reliability((1, 3), (1, 3)),
                reliability((2, 3), (2, 3)),
                reliability((3, 3), (3, 3)),
                reliability((3, 3), (3, 3)),
            ],
        ),
        (
            &pack::SUPERSESSION_GATHER,
            [
                reliability((4, 6), (4, 6)),
                reliability((6, 6), (6, 6)),
                reliability((6, 6), (6, 6)),
                reliability((6, 6), (6, 6)),
            ],
        ),
    ];
    for (scenario, per_policy) in expected {
        for (maintenance, reliability) in POLICIES.into_iter().zip(per_policy) {
            assert_eq!(
                evaluate(scenario, maintenance, Gathering::Derivation)?.reliability(),
                reliability,
                "{} {maintenance:?}",
                scenario.name
            );
        }
    }
    // Gathering only what each question names, with every flagged state
    // rebuilt: stored states are still read, but cite nothing behind them,
    // and the computed commute misses its office input.
    let asked = [
        (&pack::DERIVED_FROM_DISABLE, reliability((9, 9), (4, 6))),
        (&pack::SUPPORTS_TAINT, reliability((6, 6), (2, 4))),
        (&pack::SUPPORT_EDGE_IMPLICIT, reliability((3, 3), (0, 3))),
        (&pack::SUPERSESSION_GATHER, reliability((3, 6), (3, 6))),
    ];
    for (scenario, reliability) in asked {
        assert_eq!(
            evaluate(scenario, Maintenance::Rebuild, Gathering::Asked)?.reliability(),
            reliability,
            "{}",
            scenario.name
        );
    }
    Ok(())
}

const fn reliability(answers: (u32, u32), witnessed: (u32, u32)) -> Reliability {
    Reliability {
        answers: ratio(answers.0, answers.1),
        witnessed: ratio(witnessed.0, witnessed.1),
    }
}
