const RELEASE: neural_stream_memory_ir_core::operations::Release =
    neural_stream_memory_ir_core::operations::Release {
        kind: neural_stream_memory_ir_core::operations::ReleaseKind::Policy,
        identity: super::support::id(80),
        predecessor: super::support::id(79),
    };

pub(super) fn results(
    failed: Option<neural_stream_memory_ir_core::operations::Gate>,
) -> Vec<neural_stream_memory_ir_core::operations::GateResult> {
    neural_stream_memory_ir_core::operations::GATES
        .iter()
        .map(
            |gate| neural_stream_memory_ir_core::operations::GateResult {
                gate: *gate,
                is_passed: Some(*gate) != failed,
            },
        )
        .collect()
}

fn expansion() -> neural_stream_memory_ir_core::operations::Expansion {
    neural_stream_memory_ir_core::operations::Expansion {
        release: RELEASE,
        frozen_cohort: super::support::id(81),
        canary: neural_stream_memory_ir_core::operations::Canary {
            release: RELEASE.identity,
            cohort: super::support::id(81),
            results: results(None),
            throughput_delta_ppm: 0,
        },
        predecessor: neural_stream_memory_ir_core::operations::Predecessor {
            identity: RELEASE.predecessor,
            is_verified: true,
        },
        is_authority_current: true,
        is_recovery_ready: true,
    }
}

// r[verify memory_operations.rollout]
#[test]
fn passing_canary_with_verified_predecessor_expands_traffic() {
    let admitted = neural_stream_memory_ir_core::operations::select_traffic(&expansion());
    assert_eq!(
        admitted,
        Ok(neural_stream_memory_ir_core::operations::Traffic {
            release: RELEASE.identity,
            predecessor: RELEASE.predecessor,
        })
    );
    assert_eq!(neural_stream_memory_ir_core::operations::GATES.len(), 5);
}

// r[verify memory_operations.rollout]
#[test]
fn throughput_gain_never_offsets_a_failed_authority_canary() {
    let mut regressed = expansion();
    regressed.canary.results = results(Some(
        neural_stream_memory_ir_core::operations::Gate::Authority,
    ));
    regressed.canary.throughput_delta_ppm = 400_000;
    let mut missing = expansion();
    missing.canary.results.pop();
    assert_eq!(
        neural_stream_memory_ir_core::operations::select_traffic(&regressed),
        Err(
            neural_stream_memory_ir_core::operations::TrafficDenial::GateFailed(
                neural_stream_memory_ir_core::operations::Gate::Authority
            )
        )
    );
    assert_eq!(
        neural_stream_memory_ir_core::operations::select_traffic(&missing),
        Err(
            neural_stream_memory_ir_core::operations::TrafficDenial::GateMissing(
                neural_stream_memory_ir_core::operations::Gate::Latency
            )
        )
    );
}

// r[verify memory_operations.rollout]
#[test]
fn cohort_predecessor_authority_and_recovery_gate_expansion() {
    let mut cohort = expansion();
    cohort.canary.cohort = super::support::id(82);
    let mut unverified = expansion();
    unverified.predecessor.is_verified = false;
    let mut foreign = expansion();
    foreign.predecessor.identity = super::support::id(78);
    let mut stale = expansion();
    stale.is_authority_current = false;
    let mut unready = expansion();
    unready.is_recovery_ready = false;
    let mut unfrozen = expansion();
    unfrozen.frozen_cohort = super::support::id(0);
    unfrozen.canary.cohort = super::support::id(0);
    // A release recorded as its own predecessor has no rollback target.
    let mut own_predecessor = expansion();
    own_predecessor.release.predecessor = RELEASE.identity;
    own_predecessor.predecessor.identity = RELEASE.identity;
    assert!(!unready.is_recovery_ready);
    assert!(!stale.is_authority_current);
    let outcomes = [
        cohort,
        unverified,
        foreign,
        stale,
        unready,
        unfrozen,
        own_predecessor,
    ]
    .map(|row| neural_stream_memory_ir_core::operations::select_traffic(&row));
    assert_eq!(
        outcomes.map(Result::err),
        [
            Some(neural_stream_memory_ir_core::operations::TrafficDenial::CohortMismatch),
            Some(neural_stream_memory_ir_core::operations::TrafficDenial::PredecessorUnverified),
            Some(neural_stream_memory_ir_core::operations::TrafficDenial::PredecessorUnverified),
            Some(neural_stream_memory_ir_core::operations::TrafficDenial::AuthorityNotCurrent),
            Some(neural_stream_memory_ir_core::operations::TrafficDenial::RecoveryNotReady),
            Some(neural_stream_memory_ir_core::operations::TrafficDenial::CohortMismatch),
            Some(neural_stream_memory_ir_core::operations::TrafficDenial::PredecessorUnverified),
        ]
    );
}

fn rollback() -> neural_stream_memory_ir_core::operations::Rollback {
    neural_stream_memory_ir_core::operations::Rollback {
        routes: neural_stream_memory_ir_core::operations::Routes {
            active: RELEASE.identity,
            canary: None,
            is_serving: true,
        },
        active: RELEASE,
        predecessor: neural_stream_memory_ir_core::operations::Predecessor {
            identity: RELEASE.predecessor,
            is_verified: true,
        },
        is_authority_current: true,
    }
}

// r[verify memory_operations.rollout]
#[test]
fn rollback_completes_only_on_observed_switch_to_verified_predecessor() -> super::support::TestResult
{
    let plan = neural_stream_memory_ir_core::operations::plan_rollback(&rollback())
        .map_err(|_error| "verified predecessor must be admitted")?;
    let completed =
        neural_stream_memory_ir_core::operations::settle_rollback(plan, Some(RELEASE.predecessor));
    let interrupted = neural_stream_memory_ir_core::operations::settle_rollback(plan, None);
    let diverged = neural_stream_memory_ir_core::operations::settle_rollback(
        plan,
        Some(super::support::id(9)),
    );
    assert_eq!(completed.active, RELEASE.predecessor);
    assert!(completed.is_serving);
    assert_eq!(interrupted.active, RELEASE.identity);
    assert!(!interrupted.is_serving);
    assert_eq!(diverged, interrupted);

    // Only a hand-built plan can name the absent release, or the replaced
    // release itself, as its target; an observed switch to it completes
    // nothing.
    let absent_target = neural_stream_memory_ir_core::operations::RollbackPlan {
        to: super::support::id(0),
        ..plan
    };
    assert_eq!(
        neural_stream_memory_ir_core::operations::settle_rollback(
            absent_target,
            Some(super::support::id(0))
        ),
        interrupted
    );
    let own_target = neural_stream_memory_ir_core::operations::RollbackPlan {
        to: plan.from,
        ..plan
    };
    assert_eq!(
        neural_stream_memory_ir_core::operations::settle_rollback(own_target, Some(plan.from)),
        interrupted
    );
    Ok(())
}

// r[verify memory_operations.rollout]
#[test]
fn rollback_to_unverified_or_foreign_target_is_denied() {
    let mut unverified = rollback();
    unverified.predecessor.is_verified = false;
    let mut foreign = rollback();
    foreign.predecessor.identity = super::support::id(78);
    let mut moved = rollback();
    moved.routes.active = super::support::id(77);
    let mut absent_target = rollback();
    absent_target.active.predecessor = super::support::id(0);
    absent_target.predecessor.identity = super::support::id(0);
    let mut absent_active = rollback();
    absent_active.active.identity = super::support::id(0);
    absent_active.routes.active = super::support::id(0);
    let mut itself = rollback();
    itself.active.predecessor = RELEASE.identity;
    itself.predecessor.identity = RELEASE.identity;
    let outcomes = [
        unverified,
        foreign,
        moved,
        absent_target,
        absent_active,
        itself,
    ]
    .map(|row| neural_stream_memory_ir_core::operations::plan_rollback(&row));
    assert_eq!(
        outcomes.map(Result::err),
        [
            Some(neural_stream_memory_ir_core::operations::RollbackDenial::PredecessorUnverified),
            Some(neural_stream_memory_ir_core::operations::RollbackDenial::PredecessorMismatch),
            Some(neural_stream_memory_ir_core::operations::RollbackDenial::ActiveMismatch),
            Some(neural_stream_memory_ir_core::operations::RollbackDenial::UnboundRelease),
            Some(neural_stream_memory_ir_core::operations::RollbackDenial::UnboundRelease),
            Some(neural_stream_memory_ir_core::operations::RollbackDenial::PredecessorMismatch),
        ]
    );
}

#[test]
fn disabling_a_route_removes_canary_traffic_and_keeps_the_active_release() {
    let routes = neural_stream_memory_ir_core::operations::Routes {
        active: RELEASE.predecessor,
        canary: Some(RELEASE.identity),
        is_serving: true,
    };
    let disabled = neural_stream_memory_ir_core::operations::disable_route(routes);
    assert_eq!(disabled.canary, None);
    assert_eq!(disabled.active, RELEASE.predecessor);
    assert!(disabled.is_serving);
}

// One passed observation of a gate does not certify it: a second observation
// that failed must still deny broad traffic.
#[test]
fn one_failed_gate_observation_denies_even_with_a_passing_one() {
    let mut expansion = expansion();
    expansion
        .canary
        .results
        .push(neural_stream_memory_ir_core::operations::GateResult {
            gate: neural_stream_memory_ir_core::operations::Gate::Latency,
            is_passed: false,
        });
    assert_eq!(
        neural_stream_memory_ir_core::operations::select_traffic(&expansion),
        Err(
            neural_stream_memory_ir_core::operations::TrafficDenial::GateFailed(
                neural_stream_memory_ir_core::operations::Gate::Latency
            )
        )
    );
}

// A rollback without current authority is not planned, even when every route
// and predecessor fact is exact.
#[test]
fn rollback_without_current_authority_is_denied() {
    let mut stale = rollback();
    stale.is_authority_current = false;
    assert_eq!(
        neural_stream_memory_ir_core::operations::plan_rollback(&stale),
        Err(neural_stream_memory_ir_core::operations::RollbackDenial::AuthorityNotCurrent)
    );
}

// The canary must have observed the very release being expanded, and neither
// identity may be absent.
#[test]
fn the_canary_release_must_match_and_identities_must_be_present() {
    use neural_stream_memory_ir_core::operations::{select_traffic, Release, TrafficDenial};

    let mut other_release = expansion();
    other_release.canary.release = super::support::id(83);
    assert_eq!(
        select_traffic(&other_release),
        Err(TrafficDenial::ReleaseMismatch)
    );

    let mut absent_release = expansion();
    absent_release.release = Release {
        identity: super::support::id(0),
        ..RELEASE
    };
    assert_eq!(
        select_traffic(&absent_release),
        Err(TrafficDenial::UnboundRelease)
    );

    let mut absent_predecessor = expansion();
    absent_predecessor.release = Release {
        predecessor: super::support::id(0),
        ..RELEASE
    };
    assert_eq!(
        select_traffic(&absent_predecessor),
        Err(TrafficDenial::UnboundRelease)
    );
}
