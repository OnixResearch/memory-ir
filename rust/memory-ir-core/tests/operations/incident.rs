fn roster() -> neural_stream_memory_ir_core::operations::Roster {
    neural_stream_memory_ir_core::operations::Roster {
        capabilities: vec![
            neural_stream_memory_ir_core::operations::Capability {
                operator: super::support::id(40),
                role: neural_stream_memory_ir_core::operations::Role::ReleaseManager,
                action: neural_stream_memory_ir_core::operations::Action::Rollback,
            },
            neural_stream_memory_ir_core::operations::Capability {
                operator: super::support::id(41),
                role: neural_stream_memory_ir_core::operations::Role::Responder,
                action: neural_stream_memory_ir_core::operations::Action::Quarantine,
            },
        ],
        authority_epoch: super::support::id(90),
        admitted: Vec::new(),
    }
}

const fn rollback_request() -> neural_stream_memory_ir_core::operations::ActionRequest {
    neural_stream_memory_ir_core::operations::ActionRequest {
        action: neural_stream_memory_ir_core::operations::Action::Rollback,
        subject: super::support::id(80),
        operator: super::support::id(40),
        role: neural_stream_memory_ir_core::operations::Role::ReleaseManager,
        reason: super::support::id(42),
        idempotency: super::support::id(43),
        authority_epoch: super::support::id(90),
    }
}

// r[verify memory_operations.incidents]
#[test]
fn valid_operator_without_rollback_capability_is_denied() {
    let mut responder = rollback_request();
    responder.operator = super::support::id(41);
    responder.role = neural_stream_memory_ir_core::operations::Role::Responder;
    let mut escalated = responder;
    escalated.role = neural_stream_memory_ir_core::operations::Role::ReleaseManager;
    assert_eq!(
        neural_stream_memory_ir_core::operations::admit_action(&roster(), &responder),
        Err(neural_stream_memory_ir_core::operations::ActionDenial::MissingCapability)
    );
    assert_eq!(
        neural_stream_memory_ir_core::operations::admit_action(&roster(), &escalated),
        Err(neural_stream_memory_ir_core::operations::ActionDenial::MissingCapability)
    );
}

// r[verify memory_operations.incidents]
#[test]
fn reason_idempotency_and_current_authority_are_required() {
    let mut unreasoned = rollback_request();
    unreasoned.reason = super::support::id(0);
    let mut unkeyed = rollback_request();
    unkeyed.idempotency = super::support::id(0);
    let mut stale = rollback_request();
    stale.authority_epoch = super::support::id(89);
    let outcomes = [unreasoned, unkeyed, stale]
        .map(|row| neural_stream_memory_ir_core::operations::admit_action(&roster(), &row));
    assert_eq!(
        outcomes.map(Result::err),
        [
            Some(neural_stream_memory_ir_core::operations::ActionDenial::MissingReason),
            Some(neural_stream_memory_ir_core::operations::ActionDenial::MissingIdempotency),
            Some(neural_stream_memory_ir_core::operations::ActionDenial::StaleAuthority),
        ]
    );
}

// r[verify memory_operations.incidents]
#[test]
fn identical_retry_replays_and_conflicting_retry_is_denied() -> super::support::TestResult {
    let mut replayed = roster();
    replayed.admitted.push(rollback_request());
    let plan =
        neural_stream_memory_ir_core::operations::admit_action(&replayed, &rollback_request())
            .map_err(|_error| "identical retry must replay")?;
    assert!(plan.is_replay);
    let mut conflicting = rollback_request();
    conflicting.subject = super::support::id(81);
    assert_eq!(
        neural_stream_memory_ir_core::operations::admit_action(&replayed, &conflicting),
        Err(neural_stream_memory_ir_core::operations::ActionDenial::ConflictingRetry)
    );

    // A history holding the identical request and a conflicting one under the
    // same key refuses the retry, wherever the conflicting row sits.
    for admitted in [
        vec![rollback_request(), conflicting],
        vec![conflicting, rollback_request()],
    ] {
        let mut history = roster();
        history.admitted = admitted;
        assert_eq!(
            neural_stream_memory_ir_core::operations::admit_action(&history, &rollback_request()),
            Err(neural_stream_memory_ir_core::operations::ActionDenial::ConflictingRetry)
        );
    }
    Ok(())
}

// r[verify memory_operations.incidents]
#[test]
fn plan_stays_planned_until_bound_execution_is_observed() -> super::support::TestResult {
    let plan =
        neural_stream_memory_ir_core::operations::admit_action(&roster(), &rollback_request())
            .map_err(|_error| "capable operator must be admitted")?;
    assert!(!plan.is_replay);
    let bound = |is_succeeded| neural_stream_memory_ir_core::operations::Execution {
        idempotency: super::support::id(43),
        is_succeeded,
    };
    let foreign = neural_stream_memory_ir_core::operations::Execution {
        idempotency: super::support::id(44),
        is_succeeded: true,
    };
    let standings = [None, Some(foreign), Some(bound(false)), Some(bound(true))]
        .map(|observed| neural_stream_memory_ir_core::operations::settle(&plan, observed));
    assert_eq!(
        standings,
        [
            neural_stream_memory_ir_core::operations::Standing::Planned,
            neural_stream_memory_ir_core::operations::Standing::Planned,
            neural_stream_memory_ir_core::operations::Standing::Failed,
            neural_stream_memory_ir_core::operations::Standing::Executed,
        ]
    );

    // Only a hand-built plan can carry the absent key; an execution reporting
    // that key is not bound to it.
    let unkeyed = neural_stream_memory_ir_core::operations::ActionPlan {
        request: neural_stream_memory_ir_core::operations::ActionRequest {
            idempotency: super::support::id(0),
            ..rollback_request()
        },
        is_replay: false,
    };
    assert_eq!(
        neural_stream_memory_ir_core::operations::settle(
            &unkeyed,
            Some(neural_stream_memory_ir_core::operations::Execution {
                idempotency: super::support::id(0),
                is_succeeded: true,
            })
        ),
        neural_stream_memory_ir_core::operations::Standing::Planned
    );
    Ok(())
}

// An incident action names its subject and its operator; neither may be the
// absent digest, even when the roster grants the absent operator the action.
#[test]
fn an_absent_subject_or_operator_admits_nothing() {
    use neural_stream_memory_ir_core::operations::{
        admit_action, Action, ActionDenial, Capability, Role,
    };

    let mut permissive = roster();
    permissive.capabilities.push(Capability {
        operator: super::support::id(0),
        role: Role::ReleaseManager,
        action: Action::Rollback,
    });
    assert!(admit_action(&permissive, &rollback_request()).is_ok());
    let mut unsubjected = rollback_request();
    unsubjected.subject = super::support::id(0);
    let mut anonymous = rollback_request();
    anonymous.operator = super::support::id(0);
    assert_eq!(
        admit_action(&permissive, &unsubjected),
        Err(ActionDenial::MissingSubject)
    );
    assert_eq!(
        admit_action(&permissive, &anonymous),
        Err(ActionDenial::MissingOperator)
    );
}

// A roster whose authority epoch is the absent digest admits no action, even
// when the request repeats the same absent epoch.
#[test]
fn an_unbound_roster_authority_epoch_admits_nothing() {
    let mut roster = roster();
    roster.authority_epoch = super::support::id(0);
    let mut request = rollback_request();
    request.authority_epoch = super::support::id(0);
    assert_eq!(
        neural_stream_memory_ir_core::operations::admit_action(&roster, &request),
        Err(neural_stream_memory_ir_core::operations::ActionDenial::StaleAuthority)
    );
}
