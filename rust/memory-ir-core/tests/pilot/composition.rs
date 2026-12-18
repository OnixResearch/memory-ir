// r[verify memory_pilot.composition]
#[test]
fn exact_declared_cohort_is_admitted_with_frozen_ceilings() -> super::support::TestResult {
    let composition = neural_stream_memory_ir_core::pilot::compose(
        &super::support::frozen(),
        &super::support::declared(),
    )
    .map_err(|_error| "exact cohort must compose")?;
    assert_eq!(composition.bindings().len(), 9);
    assert_eq!(composition.ceilings(), super::support::CEILINGS);
    assert_eq!(
        composition.identity(neural_stream_memory_ir_core::pilot::Role::Repository),
        Some(super::support::id(10))
    );
    Ok(())
}

// r[verify memory_pilot.composition]
#[test]
pub(super) fn ambient_repository_selection_fails_before_memory_io() {
    let mut declared = super::support::declared();
    declared
        .bindings
        .retain(|binding| binding.role != neural_stream_memory_ir_core::pilot::Role::Repository);
    assert_eq!(
        neural_stream_memory_ir_core::pilot::compose(&super::support::frozen(), &declared),
        Err(
            neural_stream_memory_ir_core::pilot::CompositionError::MissingRole(
                neural_stream_memory_ir_core::pilot::Role::Repository
            )
        )
    );
}

// r[verify memory_pilot.composition]
#[test]
fn substituted_duplicate_and_drifted_selections_are_rejected() {
    let frozen = super::support::frozen();
    let mut substituted = super::support::declared();
    substituted.bindings[2].identity = super::support::id(99);
    let mut duplicated = super::support::declared();
    duplicated.bindings.push(duplicated.bindings[6]);
    let mut widened = super::support::declared();
    widened.ceilings.tool_call_count = 7;
    let mut stale = super::support::declared();
    stale.authority_epoch = super::support::id(91);
    assert!(
        neural_stream_memory_ir_core::pilot::compose(&frozen, &super::support::declared()).is_ok()
    );
    let outcomes = [
        neural_stream_memory_ir_core::pilot::compose(&frozen, &substituted),
        neural_stream_memory_ir_core::pilot::compose(&frozen, &duplicated),
        neural_stream_memory_ir_core::pilot::compose(&frozen, &widened),
        neural_stream_memory_ir_core::pilot::compose(&frozen, &stale),
    ];
    assert_eq!(
        outcomes.map(Result::err),
        [
            Some(
                neural_stream_memory_ir_core::pilot::CompositionError::UnadmittedIdentity(
                    neural_stream_memory_ir_core::pilot::Role::Model
                )
            ),
            Some(
                neural_stream_memory_ir_core::pilot::CompositionError::DuplicateRole(
                    neural_stream_memory_ir_core::pilot::Role::Trainer
                )
            ),
            Some(neural_stream_memory_ir_core::pilot::CompositionError::CeilingsMismatch),
            Some(neural_stream_memory_ir_core::pilot::CompositionError::AuthorityEpochMismatch),
        ]
    );
}

#[test]
fn incomplete_frozen_cohort_admits_nothing() {
    let mut frozen = super::support::frozen();
    frozen.bindings.pop();
    assert_eq!(
        neural_stream_memory_ir_core::pilot::compose(&frozen, &super::support::declared()),
        Err(neural_stream_memory_ir_core::pilot::CompositionError::CohortInvalid)
    );
}

// A frozen cohort that binds a role to the absent identity is not complete, even
// when the declaration repeats the same absent identity.
#[test]
fn a_role_bound_to_the_absent_identity_admits_nothing() {
    let mut frozen = super::support::frozen();
    frozen.bindings[0].identity = super::support::id(0);
    let mut declared = super::support::declared();
    declared.bindings[0].identity = super::support::id(0);
    assert_eq!(
        neural_stream_memory_ir_core::pilot::compose(&frozen, &declared),
        Err(neural_stream_memory_ir_core::pilot::CompositionError::CohortInvalid)
    );
}

// A complete frozen cohort still requires a bound authority epoch.
#[test]
fn frozen_cohort_requires_a_bound_authority_epoch() {
    let frozen = neural_stream_memory_ir_core::pilot::FrozenCohort {
        authority_epoch: super::support::id(0),
        ..super::support::frozen()
    };
    assert_eq!(
        neural_stream_memory_ir_core::pilot::compose(&frozen, &super::support::declared()),
        Err(neural_stream_memory_ir_core::pilot::CompositionError::CohortInvalid)
    );

    let mut extra_unbound = super::support::frozen();
    extra_unbound
        .bindings
        .push(neural_stream_memory_ir_core::pilot::Binding {
            role: neural_stream_memory_ir_core::pilot::Role::Query,
            identity: super::support::id(0),
        });
    assert_eq!(
        neural_stream_memory_ir_core::pilot::compose(&extra_unbound, &super::support::declared()),
        Err(neural_stream_memory_ir_core::pilot::CompositionError::CohortInvalid)
    );
}
