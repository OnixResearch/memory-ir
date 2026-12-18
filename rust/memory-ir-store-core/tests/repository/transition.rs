#[derive(Debug)]
enum TestError {
    Domain,
    Store,
    UnexpectedDecision,
}

impl From<neural_stream_memory_ir_contracts_core::DomainError> for TestError {
    fn from(_value: neural_stream_memory_ir_contracts_core::DomainError) -> Self {
        Self::Domain
    }
}

impl From<neural_stream_memory_ir_store_core::store::TransitionError> for TestError {
    fn from(_value: neural_stream_memory_ir_store_core::store::TransitionError) -> Self {
        Self::Store
    }
}

type TestResult = Result<(), TestError>;

mod support;

fn plan() -> Result<neural_stream_memory_ir_store_core::store::TransactionPlan, TestError> {
    let decision = neural_stream_memory_ir_store_core::store::decide_transaction(
        &support::state()?,
        support::request()?,
        support::policy(),
    )?;
    if let neural_stream_memory_ir_store_core::store::TransactionDecision::Plan(plan) = decision {
        Ok(*plan)
    } else {
        Err(TestError::UnexpectedDecision)
    }
}

#[test]
fn atomic_plan_binds_every_change_and_parent() -> TestResult {
    let plan = plan()?;
    assert_eq!(plan.epoch.parent(), Some(support::epoch(2)));
    assert_eq!(plan.epoch.identity(), support::epoch(23));
    assert_eq!(plan.artifact_writes.len(), 1);
    assert_eq!(plan.edge_changes.len(), 1);
    assert_eq!(plan.status_changes.len(), 1);
    assert_eq!(plan.events.len(), 1);
    assert_eq!(plan.publication.epoch, support::epoch(23));
    assert!(!plan.is_rollback);
    Ok(())
}

// r[verify store_extraction.boundary.stale_parent]
#[test]
fn stale_parent_and_identity_reuse_fail_closed() -> TestResult {
    let current = support::state()?;
    let mut stale = support::request()?;
    stale.expected_parent = support::epoch(99);
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_transaction(
            &current,
            stale,
            support::policy()
        ),
        Err(neural_stream_memory_ir_store_core::store::TransitionError::StaleParent)
    );

    let mut replay_state = current;
    replay_state
        .prior_outcomes
        .push(neural_stream_memory_ir_store_core::store::PriorOutcome {
            transaction_identity: support::request()?.transaction_identity,
            idempotency_identity: support::request()?.idempotency_identity,
            request_identity: support::request()?.request_identity,
            expected_parent: support::epoch(2),
            transition_epoch: support::epoch(23),
            publication_epoch: support::epoch(23),
            phase: neural_stream_memory_ir_store_core::store::ObservedPhase::Published,
        });
    let replay = neural_stream_memory_ir_store_core::store::decide_transaction(
        &replay_state,
        support::request()?,
        support::policy(),
    )?;
    assert!(matches!(
        replay,
        neural_stream_memory_ir_store_core::store::TransactionDecision::Replay(_)
    ));
    let mut changed = support::request()?;
    changed.request_identity =
        neural_stream_memory_ir_store_core::store::RequestIdentity::from_content(support::content(
            98,
        ));
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_transaction(
            &replay_state,
            changed,
            support::policy()
        ),
        Err(neural_stream_memory_ir_store_core::store::TransitionError::TransactionReplayConflict)
    );
    // The idempotency identity alone must also match: a replay with the same
    // transaction and request but a new idempotency is a conflict, not a replay.
    let mut changed_idempotency = support::request()?;
    changed_idempotency.idempotency_identity =
        neural_stream_memory_ir_store_core::store::IdempotencyIdentity::from_content(
            support::content(97),
        );
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_transaction(
            &replay_state,
            changed_idempotency,
            support::policy()
        ),
        Err(neural_stream_memory_ir_store_core::store::TransitionError::TransactionReplayConflict)
    );
    Ok(())
}

#[test]
fn immutable_artifact_and_missing_time_fail_closed() -> TestResult {
    let current = support::state()?;
    let mut overwrite = support::request()?;
    overwrite.artifact_writes = vec![support::artifact("source", 99, true)?];
    overwrite.edge_changes.clear();
    overwrite.status_changes.clear();
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_transaction(
            &current,
            overwrite,
            support::policy()
        ),
        Err(neural_stream_memory_ir_store_core::store::TransitionError::ImmutableArtifactConflict)
    );
    let mut duplicate = support::request()?;
    duplicate
        .artifact_writes
        .push(support::artifact("new", 30, false)?);
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_transaction(
            &current,
            duplicate,
            support::policy()
        ),
        Err(neural_stream_memory_ir_store_core::store::TransitionError::DuplicateArtifact)
    );
    let mut missing_time = support::request()?;
    missing_time.current_time = None;
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_transaction(
            &current,
            missing_time,
            support::policy()
        ),
        Err(neural_stream_memory_ir_store_core::store::TransitionError::MissingCurrentTime)
    );
    Ok(())
}

#[test]
fn rollback_selects_retained_epoch_without_deletion() -> TestResult {
    let current = support::state()?;
    let mut already_active = support::request()?;
    already_active.mode = neural_stream_memory_ir_store_core::store::TransactionMode::Rollback {
        target: current.active_epoch.identity(),
    };
    already_active.events[0].kind =
        neural_stream_memory_ir_store_core::store::EventKind::RollbackPlanned;
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_transaction(
            &current,
            already_active,
            support::policy()
        ),
        Err(neural_stream_memory_ir_store_core::store::TransitionError::RollbackTargetNotPrior)
    );
    // A target that is neither active nor retained cannot be selected.
    let mut unretained = support::request()?;
    unretained.mode = neural_stream_memory_ir_store_core::store::TransactionMode::Rollback {
        target: support::epoch(9),
    };
    unretained.artifact_writes.clear();
    unretained.edge_changes.clear();
    unretained.status_changes.clear();
    unretained.events[0].kind =
        neural_stream_memory_ir_store_core::store::EventKind::RollbackPlanned;
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_transaction(
            &current,
            unretained,
            support::policy()
        ),
        Err(neural_stream_memory_ir_store_core::store::TransitionError::RollbackTargetMissing)
    );
    let mut rollback = support::request()?;
    rollback.mode = neural_stream_memory_ir_store_core::store::TransactionMode::Rollback {
        target: support::epoch(1),
    };
    rollback.artifact_writes.clear();
    rollback.edge_changes.clear();
    rollback.status_changes.clear();
    rollback.events[0].kind = neural_stream_memory_ir_store_core::store::EventKind::RollbackPlanned;
    let decision = neural_stream_memory_ir_store_core::store::decide_transaction(
        &current,
        rollback,
        support::policy(),
    )?;
    let neural_stream_memory_ir_store_core::store::TransactionDecision::Plan(plan) = decision
    else {
        return Err(TestError::UnexpectedDecision);
    };
    assert!(plan.is_rollback);
    assert_eq!(plan.publication.epoch, support::epoch(1));
    assert!(plan.artifact_writes.is_empty());
    assert_eq!(current.artifacts.len(), 1);
    assert!(current.artifacts[0].is_evidence);
    Ok(())
}

#[test]
fn malformed_state_policy_and_event_mode_fail_closed() -> TestResult {
    let mut malformed = support::state()?;
    malformed.artifacts.push(malformed.artifacts[0].clone());
    let mut repeated_epoch = support::state()?;
    repeated_epoch
        .retained_epochs
        .push(repeated_epoch.active_epoch);
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_transaction(
            &repeated_epoch,
            support::request()?,
            support::policy()
        ),
        Err(neural_stream_memory_ir_store_core::store::TransitionError::InvalidRepositoryState)
    );
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_transaction(
            &malformed,
            support::request()?,
            support::policy()
        ),
        Err(neural_stream_memory_ir_store_core::store::TransitionError::InvalidRepositoryState)
    );
    let mut invalid_policy = support::policy();
    invalid_policy.max_events = 0;
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_transaction(
            &support::state()?,
            support::request()?,
            invalid_policy
        ),
        Err(neural_stream_memory_ir_store_core::store::TransitionError::InvalidRepositoryPolicy)
    );
    let mut mismatched_event = support::request()?;
    mismatched_event.events[0].kind =
        neural_stream_memory_ir_store_core::store::EventKind::RollbackPlanned;
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_transaction(
            &support::state()?,
            mismatched_event,
            support::policy()
        ),
        Err(neural_stream_memory_ir_store_core::store::TransitionError::EventModeMismatch)
    );
    Ok(())
}

#[test]
fn recovery_requests_only_the_missing_effect() -> TestResult {
    let plan = plan()?;
    let base = |phase| neural_stream_memory_ir_store_core::store::RecoveryRequest {
        plan: &plan,
        observed_phase: phase,
        observed_transaction: plan.transaction_identity,
        observed_transition_epoch: plan.epoch.identity(),
        observed_publication_epoch: plan.publication.epoch,
        current_authority: support::authority(),
        current_time: Some(150),
    };
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_recovery(base(
            neural_stream_memory_ir_store_core::store::ObservedPhase::Prepared
        ))?,
        neural_stream_memory_ir_store_core::store::RecoveryDecision::AbortPrepared
    );
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_recovery(base(
            neural_stream_memory_ir_store_core::store::ObservedPhase::FailedBeforeCommit
        ))?,
        neural_stream_memory_ir_store_core::store::RecoveryDecision::StopBeforeCommit
    );
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_recovery(base(
            neural_stream_memory_ir_store_core::store::ObservedPhase::Committed
        ))?,
        neural_stream_memory_ir_store_core::store::RecoveryDecision::Publish(plan.publication)
    );
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_recovery(base(
            neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationFailed
        ))?,
        neural_stream_memory_ir_store_core::store::RecoveryDecision::Publish(plan.publication)
    );
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_recovery(base(
            neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationUncertain
        ))?,
        neural_stream_memory_ir_store_core::store::RecoveryDecision::CommittedUnpublished
    );
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_recovery(base(
            neural_stream_memory_ir_store_core::store::ObservedPhase::Published
        ))?,
        neural_stream_memory_ir_store_core::store::RecoveryDecision::Acknowledge
    );
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_recovery(base(
            neural_stream_memory_ir_store_core::store::ObservedPhase::Acknowledged
        ))?,
        neural_stream_memory_ir_store_core::store::RecoveryDecision::Complete
    );
    Ok(())
}

#[test]
fn contradictory_edge_mutations_and_unbound_identities_fail_closed() -> TestResult {
    let current = support::state()?;
    let mut both = support::request()?;
    both.edge_changes
        .push(neural_stream_memory_ir_store_core::store::EdgeChange {
            mutation: neural_stream_memory_ir_store_core::store::EdgeMutation::Remove,
            ..both.edge_changes[0].clone()
        });
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_transaction(
            &current,
            both,
            support::policy()
        ),
        Err(neural_stream_memory_ir_store_core::store::TransitionError::DuplicateChange)
    );

    let mut unrelated = support::request()?;
    unrelated
        .edge_changes
        .push(neural_stream_memory_ir_store_core::store::EdgeChange {
            relation: neural_stream_memory_ir_planner_core::RelationKind::Contradicts,
            mutation: neural_stream_memory_ir_store_core::store::EdgeMutation::Remove,
            ..unrelated.edge_changes[0].clone()
        });
    let decision = neural_stream_memory_ir_store_core::store::decide_transaction(
        &current,
        unrelated,
        support::policy(),
    )?;
    assert!(matches!(
        decision,
        neural_stream_memory_ir_store_core::store::TransactionDecision::Plan(_)
    ));

    let mut unbound_policy = support::policy();
    unbound_policy.policy_identity = support::content(0);
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_transaction(
            &current,
            support::request()?,
            unbound_policy
        ),
        Err(neural_stream_memory_ir_store_core::store::TransitionError::InvalidRepositoryPolicy)
    );

    let mut unbound_authority = support::request()?;
    unbound_authority.authority.decision_identity = support::content(0);
    assert_eq!(
        neural_stream_memory_ir_store_core::store::decide_transaction(
            &current,
            unbound_authority,
            support::policy()
        ),
        Err(neural_stream_memory_ir_store_core::store::TransitionError::AuthorityRejected)
    );
    Ok(())
}

// An edge change may not join an artifact to itself, for either mutation, any
// relation kind, a current or a staged artifact, and after a valid edge change:
// contracts validation refuses a self-reference and query provenance refuses an
// edge that starts at its own record. The same edge between two distinct
// artifacts plans.
#[test]
fn a_self_edge_change_is_refused() -> TestResult {
    use neural_stream_memory_ir_contracts_core::ArtifactId;
    use neural_stream_memory_ir_planner_core::RelationKind;
    use neural_stream_memory_ir_store_core::store::{
        decide_transaction, EdgeChange, EdgeMutation, TransactionDecision, TransitionError,
    };

    let state = support::state()?;
    let edge = |source: &str, target: &str, relation, mutation| -> Result<_, TestError> {
        Ok(EdgeChange {
            source: ArtifactId::parse(source)?,
            target: ArtifactId::parse(target)?,
            relation,
            mutation,
        })
    };
    let relations = [
        RelationKind::DerivedFrom,
        RelationKind::Supports,
        RelationKind::Contradicts,
        RelationKind::Supersedes,
    ];
    for relation in relations {
        for mutation in [EdgeMutation::Add, EdgeMutation::Remove] {
            let mut distinct = support::request()?;
            distinct.edge_changes = vec![edge("source", "new", relation, mutation)?];
            assert!(matches!(
                decide_transaction(&state, distinct, support::policy()),
                Ok(TransactionDecision::Plan(_))
            ));
            // "source" is a current artifact and "new" a staged one.
            for artifact in ["source", "new"] {
                let mut looped = support::request()?;
                looped.edge_changes = vec![edge(artifact, artifact, relation, mutation)?];
                assert_eq!(
                    decide_transaction(&state, looped, support::policy()),
                    Err(TransitionError::SelfEdge)
                );
            }
        }
    }

    let mut after_valid = support::request()?;
    after_valid.edge_changes.push(edge(
        "new",
        "new",
        RelationKind::Supports,
        EdgeMutation::Add,
    )?);
    assert_eq!(
        decide_transaction(&state, after_valid, support::policy()),
        Err(TransitionError::SelfEdge)
    );
    Ok(())
}

// Every declared transaction bound is inclusive at its maximum and rejects one
// more; the four collections are checked separately so a swapped comparison in
// one of them cannot hide behind another.
#[test]
fn transaction_limits_are_inclusive_and_exclusive_by_one() -> TestResult {
    use neural_stream_memory_ir_store_core::store::{
        EdgeChange, EdgeMutation, EventChange, EventKind, StatusChange, TransactionDecision,
    };

    let current = support::state()?;
    let policy = support::policy();

    let writes = |count: u16| -> Result<Vec<_>, TestError> {
        (0..count)
            .map(|index| {
                support::artifact(&format!("new-{index}"), 60 + index as u8, false)
                    .map_err(TestError::from)
            })
            .collect()
    };
    let edges = |count: u16| -> Result<Vec<_>, TestError> {
        // Sources and targets are disjoint, so no edge joins an artifact to
        // itself.
        let sources = ["source", "new-0"];
        let targets = ["new-1", "new-2"];
        let relations = [
            neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom,
            neural_stream_memory_ir_planner_core::RelationKind::Supports,
        ];
        let mut changes = Vec::new();
        for index in 0..count {
            changes.push(EdgeChange {
                source: neural_stream_memory_ir_contracts_core::ArtifactId::parse(
                    sources[(index % 2) as usize],
                )?,
                target: neural_stream_memory_ir_contracts_core::ArtifactId::parse(
                    targets[((index / 2) % 2) as usize],
                )?,
                relation: relations[((index / 4) % 2) as usize],
                mutation: EdgeMutation::Add,
            });
        }
        Ok(changes)
    };
    let statuses = |count: u16| -> Result<Vec<_>, TestError> {
        let mut changes = Vec::new();
        for index in 0..count {
            let name = if index == 0 {
                "source".to_owned()
            } else {
                format!("new-{}", index - 1)
            };
            changes.push(StatusChange {
                artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(name)?,
                status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate,
            });
        }
        Ok(changes)
    };
    let events = |count: u16| -> Result<Vec<_>, TestError> {
        Ok((0..count)
            .map(|index| EventChange {
                event_identity: support::content(100 + index as u8),
                kind: EventKind::CommitPlanned,
            })
            .collect())
    };

    let request = |writes: Vec<_>, edges: Vec<_>, statuses: Vec<_>, events: Vec<_>| {
        let mut request = support::request().unwrap();
        request.artifact_writes = writes;
        request.edge_changes = edges;
        request.status_changes = statuses;
        request.events = events;
        request
    };

    for count in [
        policy.max_artifact_writes,
        policy.max_edge_changes,
        policy.max_status_changes,
        policy.max_events,
    ] {
        assert_eq!(count, 8);
    }

    let at_maximum = request(writes(8)?, edges(8)?, statuses(8)?, events(8)?);
    let decision = neural_stream_memory_ir_store_core::store::decide_transaction(
        &current, at_maximum, policy,
    )?;
    let TransactionDecision::Plan(plan) = decision else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(plan.artifact_writes.len(), 8);
    assert_eq!(plan.edge_changes.len(), 8);
    assert_eq!(plan.status_changes.len(), 8);
    assert_eq!(plan.events.len(), 8);

    let over = [
        request(writes(9)?, edges(8)?, statuses(8)?, events(8)?),
        request(writes(8)?, edges(9)?, statuses(8)?, events(8)?),
        request(writes(8)?, edges(8)?, statuses(9)?, events(8)?),
        request(writes(8)?, edges(8)?, statuses(8)?, events(9)?),
    ];
    for request in over {
        assert_eq!(
            neural_stream_memory_ir_store_core::store::decide_transaction(
                &current,
                request,
                policy
            ),
            Err(neural_stream_memory_ir_store_core::store::TransitionError::TransactionLimitExceeded)
        );
    }
    Ok(())
}

// Every identity the plan records or binds must be present: the retry keys, the
// epoch parent and successor, the three next-set identities, the staged artifact
// contents, and the appended events.
#[test]
fn absent_plan_identities_are_refused() -> TestResult {
    use neural_stream_memory_ir_store_core::store::{
        decide_transaction, EpochIdentity, IdempotencyIdentity, RequestIdentity,
        TransactionIdentity, TransitionError,
    };

    let absent = support::content(0);
    let mut cases = Vec::new();
    let mut request = support::request()?;
    request.transaction_identity = TransactionIdentity::from_content(absent);
    cases.push(request);
    let mut request = support::request()?;
    request.idempotency_identity = IdempotencyIdentity::from_content(absent);
    cases.push(request);
    let mut request = support::request()?;
    request.request_identity = RequestIdentity::from_content(absent);
    cases.push(request);
    let mut request = support::request()?;
    request.expected_parent = EpochIdentity::from_content(absent);
    cases.push(request);
    let mut request = support::request()?;
    request.new_epoch_identity = EpochIdentity::from_content(absent);
    cases.push(request);
    let mut request = support::request()?;
    request.next_artifact_set_identity = absent;
    cases.push(request);
    let mut request = support::request()?;
    request.next_graph_identity = absent;
    cases.push(request);
    let mut request = support::request()?;
    request.next_status_set_identity = absent;
    cases.push(request);
    let mut request = support::request()?;
    request.artifact_writes[0].content_identity = absent;
    cases.push(request);
    let mut request = support::request()?;
    request.events[0].event_identity = absent;
    cases.push(request);

    for request in cases {
        assert_eq!(
            decide_transaction(&support::state()?, request, support::policy()),
            Err(TransitionError::MissingIdentity)
        );
    }
    Ok(())
}

// A rollback publishes its target, so the absent epoch is refused as a missing
// identity before replay and target selection: with the fixture state, when a
// retained epoch carries the absent identity, and when the retry keys match a
// prior outcome. A retained target still plans, and its retry still replays.
#[test]
fn an_absent_rollback_target_is_refused() -> TestResult {
    use neural_stream_memory_ir_store_core::store::{
        decide_transaction, Epoch, EpochIdentity, EventKind, ObservedPhase, PriorOutcome,
        TransactionDecision, TransactionMode, TransitionError,
    };

    let rollback = |target| -> Result<_, TestError> {
        let mut request = support::request()?;
        request.mode = TransactionMode::Rollback { target };
        request.artifact_writes.clear();
        request.edge_changes.clear();
        request.status_changes.clear();
        request.events[0].kind = EventKind::RollbackPlanned;
        Ok(request)
    };
    let request = support::request()?;
    let outcome = PriorOutcome {
        transaction_identity: request.transaction_identity,
        idempotency_identity: request.idempotency_identity,
        request_identity: request.request_identity,
        expected_parent: support::epoch(2),
        transition_epoch: support::epoch(23),
        publication_epoch: support::epoch(1),
        phase: ObservedPhase::Published,
    };
    let mut replayed = support::state()?;
    replayed.prior_outcomes.push(outcome);

    let decision = decide_transaction(
        &support::state()?,
        rollback(support::epoch(1))?,
        support::policy(),
    )?;
    let TransactionDecision::Plan(plan) = decision else {
        return Err(TestError::UnexpectedDecision);
    };
    assert_eq!(plan.publication.epoch, support::epoch(1));
    assert_eq!(
        decide_transaction(&replayed, rollback(support::epoch(1))?, support::policy()),
        Ok(TransactionDecision::Replay(outcome))
    );

    let absent = EpochIdentity::from_content(support::content(0));
    let mut retained_absent = support::state()?;
    retained_absent.retained_epochs[0] = Epoch::bind(
        absent,
        None,
        support::content(6),
        support::content(7),
        support::content(8),
    );
    for state in [support::state()?, retained_absent, replayed] {
        assert_eq!(
            decide_transaction(&state, rollback(absent)?, support::policy()),
            Err(TransitionError::MissingIdentity)
        );
    }
    Ok(())
}

// Recovery acts only on facts observed for this exact plan and this exact
// authority decision.
#[test]
fn recovery_refuses_mismatched_observation_or_authority_decision() -> TestResult {
    use neural_stream_memory_ir_store_core::store::{
        decide_recovery, ObservedPhase, RecoveryDecision, RecoveryRequest, TransactionIdentity,
    };

    let plan = plan()?;
    let request = |observed_transaction| RecoveryRequest {
        plan: &plan,
        observed_phase: ObservedPhase::Committed,
        observed_transaction,
        observed_transition_epoch: plan.epoch.identity(),
        observed_publication_epoch: plan.publication.epoch,
        current_authority: support::authority(),
        current_time: Some(150),
    };
    assert_eq!(
        decide_recovery(request(plan.transaction_identity)),
        Ok(RecoveryDecision::Publish(plan.publication))
    );
    let foreign = TransactionIdentity::from_content(support::content(99));
    assert_eq!(
        decide_recovery(request(foreign)),
        Err(neural_stream_memory_ir_store_core::store::TransitionError::RecoveryIdentityMismatch)
    );

    let mut foreign_authority = request(plan.transaction_identity);
    foreign_authority.current_authority.decision_identity = support::content(98);
    assert_eq!(
        decide_recovery(foreign_authority),
        Ok(RecoveryDecision::CommittedUnpublished)
    );
    Ok(())
}

// The repository state is bounded by policy: nine retained epochs, thirty-three
// artifacts, or nine prior outcomes are refused before any decision.
#[test]
fn oversized_repository_state_facts_are_refused() -> TestResult {
    use neural_stream_memory_ir_store_core::store::{
        decide_transaction, Epoch, ObservedPhase, PriorOutcome, RequestIdentity, TransitionError,
    };

    let entity = support::content(99);
    let mut at_max_epochs = support::state()?;
    for index in 0_u8..7 {
        at_max_epochs.retained_epochs.push(Epoch::bind(
            support::epoch(70 + index),
            None,
            entity,
            entity,
            entity,
        ));
    }
    assert_eq!(at_max_epochs.retained_epochs.len(), 8);
    let mut at_max_artifacts = support::state()?;
    for index in 0_u8..31 {
        at_max_artifacts.artifacts.push(support::artifact(
            &format!("boundary-{index}"),
            40 + index,
            false,
        )?);
    }
    assert_eq!(at_max_artifacts.artifacts.len(), 32);
    let mut at_max_outcomes = support::state()?;
    for index in 0_u8..8 {
        at_max_outcomes.prior_outcomes.push(PriorOutcome {
            transaction_identity:
                neural_stream_memory_ir_store_core::store::TransactionIdentity::from_content(
                    support::content(170 + index),
                ),
            idempotency_identity:
                neural_stream_memory_ir_store_core::store::IdempotencyIdentity::from_content(
                    support::content(180 + index),
                ),
            request_identity: RequestIdentity::from_content(support::content(190 + index)),
            expected_parent: support::epoch(2),
            transition_epoch: support::epoch(3),
            publication_epoch: support::epoch(3),
            phase: ObservedPhase::Committed,
        });
    }
    assert_eq!(at_max_outcomes.prior_outcomes.len(), 8);
    // These state limits are inclusive: all three exact maxima remain admissible.
    assert!(decide_transaction(&at_max_epochs, support::request()?, support::policy()).is_ok());
    assert!(decide_transaction(&at_max_artifacts, support::request()?, support::policy()).is_ok());
    assert!(decide_transaction(&at_max_outcomes, support::request()?, support::policy()).is_ok());
    let mut many_epochs = support::state()?;
    for index in 0_u8..8 {
        many_epochs.retained_epochs.push(Epoch::bind(
            support::epoch(100 + index),
            None,
            entity,
            entity,
            entity,
        ));
    }
    assert_eq!(many_epochs.retained_epochs.len(), 9);
    let mut many_artifacts = support::state()?;
    for index in 0_u8..32 {
        many_artifacts.artifacts.push(support::artifact(
            &format!("extra-{index}"),
            40 + index,
            false,
        )?);
    }
    assert_eq!(many_artifacts.artifacts.len(), 33);
    let mut many_outcomes = support::state()?;
    for index in 0_u8..9 {
        many_outcomes.prior_outcomes.push(PriorOutcome {
            transaction_identity:
                neural_stream_memory_ir_store_core::store::TransactionIdentity::from_content(
                    support::content(120 + index),
                ),
            idempotency_identity:
                neural_stream_memory_ir_store_core::store::IdempotencyIdentity::from_content(
                    support::content(140 + index),
                ),
            request_identity: RequestIdentity::from_content(support::content(160 + index)),
            expected_parent: support::epoch(2),
            transition_epoch: support::epoch(3),
            publication_epoch: support::epoch(3),
            phase: ObservedPhase::Committed,
        });
    }
    assert_eq!(many_outcomes.prior_outcomes.len(), 9);
    for state in [many_epochs, many_artifacts, many_outcomes] {
        assert_eq!(
            decide_transaction(&state, support::request()?, support::policy()),
            Err(TransitionError::InvalidRepositoryState)
        );
    }
    Ok(())
}

// Edge and status changes may only reference current or staged artifacts, and an
// event identity may appear once per transaction.
#[test]
fn unknown_artifact_endpoints_and_duplicate_events_are_refused() -> TestResult {
    use neural_stream_memory_ir_contracts_core::ArtifactId;
    use neural_stream_memory_ir_store_core::store::{decide_transaction, TransitionError};

    let ghost = ArtifactId::parse("ghost").map_err(|_error| TestError::Domain)?;
    let mut unknown_edge = support::request()?;
    unknown_edge.edge_changes[0].target = ghost.clone();
    assert_eq!(
        decide_transaction(&support::state()?, unknown_edge, support::policy()),
        Err(TransitionError::UnknownArtifact)
    );
    let mut unknown_source = support::request()?;
    unknown_source.edge_changes[0].source = ghost.clone();
    assert_eq!(
        decide_transaction(&support::state()?, unknown_source, support::policy()),
        Err(TransitionError::UnknownArtifact)
    );
    let mut unknown_status = support::request()?;
    unknown_status.status_changes[0].artifact_id = ghost;
    assert_eq!(
        decide_transaction(&support::state()?, unknown_status, support::policy()),
        Err(TransitionError::UnknownArtifact)
    );
    let mut duplicate_event = support::request()?;
    let event = duplicate_event.events[0];
    duplicate_event.events.push(event);
    assert_eq!(
        decide_transaction(&support::state()?, duplicate_event, support::policy()),
        Err(TransitionError::DuplicateChange)
    );
    Ok(())
}

// A transaction may only stage artifacts that do not exist yet; re-writing an
// existing artifact with identical content is still a duplicate change.
#[test]
fn rewriting_an_existing_artifact_is_refused() -> TestResult {
    use neural_stream_memory_ir_store_core::store::{decide_transaction, TransitionError};

    let mut rewrite = support::request()?;
    rewrite
        .artifact_writes
        .push(support::artifact("source", 10, true)?);
    assert_eq!(
        decide_transaction(&support::state()?, rewrite, support::policy()),
        Err(TransitionError::DuplicateArtifact)
    );
    Ok(())
}

// Prior outcomes are unique by both transaction and idempotency identity.
#[test]
fn duplicate_outcome_identities_invalidate_the_state() -> TestResult {
    use neural_stream_memory_ir_store_core::store::{
        decide_transaction, IdempotencyIdentity, ObservedPhase, PriorOutcome, RequestIdentity,
        TransactionIdentity, TransitionError,
    };

    let outcome = |transaction, idempotency| PriorOutcome {
        transaction_identity: TransactionIdentity::from_content(transaction),
        idempotency_identity: IdempotencyIdentity::from_content(idempotency),
        request_identity: RequestIdentity::from_content(support::content(160)),
        expected_parent: support::epoch(2),
        transition_epoch: support::epoch(3),
        publication_epoch: support::epoch(3),
        phase: ObservedPhase::Committed,
    };
    let mut shared_idempotency = support::state()?;
    shared_idempotency.prior_outcomes = vec![
        outcome(support::content(120), support::content(140)),
        outcome(support::content(121), support::content(140)),
    ];
    let mut shared_transaction = support::state()?;
    shared_transaction.prior_outcomes = vec![
        outcome(support::content(120), support::content(140)),
        outcome(support::content(120), support::content(141)),
    ];
    for state in [shared_idempotency, shared_transaction] {
        assert_eq!(
            decide_transaction(&state, support::request()?, support::policy()),
            Err(TransitionError::InvalidRepositoryState)
        );
    }
    Ok(())
}

// Every epoch fact the state supplies must be present: the identity, a declared
// parent, and the three complete-set identities, of the active epoch and of a
// retained epoch wherever it sits. A commit and a rollback to the retained
// epoch(1) both plan from the bound state and are refused when one of those
// facts is the absent identity.
#[test]
fn absent_epoch_facts_in_the_state_are_refused() -> TestResult {
    use neural_stream_memory_ir_store_core::store::{
        decide_transaction, Epoch, EpochIdentity, EventKind, RepositoryState, TransactionDecision,
        TransactionMode, TransitionError,
    };

    let absent = support::content(0);
    let absent_epoch = EpochIdentity::from_content(absent);
    let variants = |epoch: Epoch| {
        let (identity, parent) = (epoch.identity(), epoch.parent());
        let artifacts = epoch.artifact_set_identity();
        let graph = epoch.graph_identity();
        let statuses = epoch.status_set_identity();
        [
            Epoch::bind(absent_epoch, parent, artifacts, graph, statuses),
            Epoch::bind(identity, Some(absent_epoch), artifacts, graph, statuses),
            Epoch::bind(identity, parent, absent, graph, statuses),
            Epoch::bind(identity, parent, artifacts, absent, statuses),
            Epoch::bind(identity, parent, artifacts, graph, absent),
        ]
    };
    // The retained epoch(1) sits between two other bound retained epochs.
    let bound = || -> Result<RepositoryState, TestError> {
        let mut state = support::state()?;
        state.retained_epochs.insert(
            0,
            Epoch::bind(
                support::epoch(50),
                None,
                support::content(51),
                support::content(52),
                support::content(53),
            ),
        );
        state.retained_epochs.push(Epoch::bind(
            support::epoch(54),
            Some(support::epoch(1)),
            support::content(55),
            support::content(56),
            support::content(57),
        ));
        Ok(state)
    };
    let commit = support::request()?;
    let mut rollback = support::request()?;
    rollback.mode = TransactionMode::Rollback {
        target: support::epoch(1),
    };
    rollback.artifact_writes.clear();
    rollback.edge_changes.clear();
    rollback.status_changes.clear();
    rollback.events[0].kind = EventKind::RollbackPlanned;

    for (request, publication) in [
        (commit.clone(), support::epoch(23)),
        (rollback.clone(), support::epoch(1)),
    ] {
        let decision = decide_transaction(&bound()?, request, support::policy())?;
        let TransactionDecision::Plan(plan) = decision else {
            return Err(TestError::UnexpectedDecision);
        };
        assert_eq!(plan.publication.epoch, publication);
    }

    let mut states = Vec::new();
    for active in variants(bound()?.active_epoch) {
        let mut state = bound()?;
        state.active_epoch = active;
        states.push(state);
    }
    for retained in variants(bound()?.retained_epochs[1]) {
        let mut state = bound()?;
        state.retained_epochs[1] = retained;
        states.push(state);
    }
    assert_eq!(states.len(), 10);
    for state in states {
        for request in [commit.clone(), rollback.clone()] {
            assert_eq!(
                decide_transaction(&state, request, support::policy()),
                Err(TransitionError::MissingIdentity)
            );
        }
    }
    Ok(())
}

// Every identity a prior outcome supplies must be present, in the outcome the
// request would replay as well as in an unrelated one: an exact retry replays
// only a state whose outcomes are all bound.
#[test]
fn absent_prior_outcome_identities_are_refused() -> TestResult {
    use neural_stream_memory_ir_store_core::store::{
        decide_transaction, EpochIdentity, IdempotencyIdentity, ObservedPhase, PriorOutcome,
        RequestIdentity, TransactionDecision, TransactionIdentity, TransitionError,
    };

    let request = support::request()?;
    let unrelated = |byte: u8| PriorOutcome {
        transaction_identity: TransactionIdentity::from_content(support::content(byte)),
        idempotency_identity: IdempotencyIdentity::from_content(support::content(byte + 1)),
        request_identity: RequestIdentity::from_content(support::content(byte + 2)),
        expected_parent: support::epoch(1),
        transition_epoch: support::epoch(2),
        publication_epoch: support::epoch(2),
        phase: ObservedPhase::Acknowledged,
    };
    let replayed = PriorOutcome {
        transaction_identity: request.transaction_identity,
        idempotency_identity: request.idempotency_identity,
        request_identity: request.request_identity,
        expected_parent: support::epoch(2),
        transition_epoch: support::epoch(23),
        publication_epoch: support::epoch(23),
        phase: ObservedPhase::Published,
    };
    let mut bound = support::state()?;
    bound.prior_outcomes = vec![unrelated(60), replayed, unrelated(70)];
    assert_eq!(
        decide_transaction(&bound, request.clone(), support::policy()),
        Ok(TransactionDecision::Replay(replayed))
    );

    let absences: [fn(&mut PriorOutcome); 6] = [
        |outcome| {
            outcome.transaction_identity = TransactionIdentity::from_content(support::content(0));
        },
        |outcome| {
            outcome.idempotency_identity = IdempotencyIdentity::from_content(support::content(0));
        },
        |outcome| outcome.request_identity = RequestIdentity::from_content(support::content(0)),
        |outcome| outcome.expected_parent = EpochIdentity::from_content(support::content(0)),
        |outcome| outcome.transition_epoch = EpochIdentity::from_content(support::content(0)),
        |outcome| outcome.publication_epoch = EpochIdentity::from_content(support::content(0)),
    ];
    // The first outcome is unrelated to the request; the second is its replay.
    for position in [0, 1] {
        for absence in absences {
            let mut state = bound.clone();
            absence(&mut state.prior_outcomes[position]);
            assert_eq!(
                decide_transaction(&state, request.clone(), support::policy()),
                Err(TransitionError::MissingIdentity)
            );
        }
    }
    Ok(())
}

// Every artifact record the state supplies must bind present content, whether a
// change references it or not: a record with absent content can be neither an
// edge endpoint nor a status target, and cannot sit unreferenced in the state.
#[test]
fn absent_artifact_contents_in_the_state_are_refused() -> TestResult {
    use neural_stream_memory_ir_store_core::store::{
        decide_transaction, TransactionDecision, TransitionError,
    };

    let mut bound = support::state()?;
    bound
        .artifacts
        .push(support::artifact("derived", 50, false)?);
    bound.artifacts.push(support::artifact("note", 51, true)?);
    let edge_from_source = support::request()?;
    let mut status_on_source = support::request()?;
    status_on_source.artifact_writes.clear();
    status_on_source.edge_changes.clear();
    status_on_source.events.clear();
    status_on_source.status_changes[0].artifact_id =
        neural_stream_memory_ir_contracts_core::ArtifactId::parse("source")?;
    status_on_source.status_changes[0].status =
        neural_stream_memory_ir_contracts_core::ArtifactStatus::Active;
    for request in [edge_from_source.clone(), status_on_source.clone()] {
        assert!(matches!(
            decide_transaction(&bound, request, support::policy()),
            Ok(TransactionDecision::Plan(_))
        ));
    }

    // "source" is the edge source and the status target; "derived" is neither.
    for position in [0, 1] {
        let mut state = bound.clone();
        state.artifacts[position].content_identity = support::content(0);
        for request in [edge_from_source.clone(), status_on_source.clone()] {
            assert_eq!(
                decide_transaction(&state, request, support::policy()),
                Err(TransitionError::MissingIdentity)
            );
        }
    }
    Ok(())
}

// Recovery binds every observed plan fact, needs a current time, and honors the
// authority window and publication right.
#[test]
fn recovery_binds_every_plan_epoch_and_requires_current_publish_authority() -> TestResult {
    use neural_stream_memory_ir_store_core::store::{
        decide_recovery, ObservedPhase, RecoveryDecision, RecoveryRequest, TransitionError,
    };

    let plan = plan()?;
    let request = || RecoveryRequest {
        plan: &plan,
        observed_phase: ObservedPhase::Committed,
        observed_transaction: plan.transaction_identity,
        observed_transition_epoch: plan.epoch.identity(),
        observed_publication_epoch: plan.publication.epoch,
        current_authority: support::authority(),
        current_time: Some(150),
    };
    assert_eq!(
        decide_recovery(request()),
        Ok(RecoveryDecision::Publish(plan.publication))
    );

    let mut foreign_transition = request();
    foreign_transition.observed_transition_epoch =
        neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(support::content(
            97,
        ));
    assert_eq!(
        decide_recovery(foreign_transition),
        Err(TransitionError::RecoveryIdentityMismatch)
    );

    let mut foreign_publication = request();
    foreign_publication.observed_publication_epoch =
        neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(support::content(
            96,
        ));
    assert_eq!(
        decide_recovery(foreign_publication),
        Err(TransitionError::RecoveryIdentityMismatch)
    );

    let mut timeless = request();
    timeless.current_time = None;
    assert_eq!(
        decide_recovery(timeless),
        Err(TransitionError::MissingCurrentTime)
    );

    let mut at_grant = request();
    at_grant.current_time = Some(100);
    assert_eq!(
        decide_recovery(at_grant),
        Ok(RecoveryDecision::Publish(plan.publication))
    );
    let mut early = request();
    early.current_time = Some(99);
    let mut expired = request();
    expired.current_time = Some(200);
    let mut unpublishable = request();
    unpublishable.current_authority.can_publish = false;
    for offered in [early, expired, unpublishable] {
        assert_eq!(
            decide_recovery(offered),
            Ok(RecoveryDecision::CommittedUnpublished)
        );
    }
    Ok(())
}

// An idempotency identity already used by another transaction is a conflict, the
// authority must hold both commit and publish rights, and a new epoch may not
// repeat the active or a retained epoch.
#[test]
fn idempotency_reuse_authority_rights_and_epoch_reuse_fail_closed() -> TestResult {
    use neural_stream_memory_ir_store_core::store::{
        decide_transaction, IdempotencyIdentity, ObservedPhase, PriorOutcome, RequestIdentity,
        TransactionIdentity, TransitionError,
    };

    let base_request = support::request()?;
    let mut reused_state = support::state()?;
    reused_state.prior_outcomes.push(PriorOutcome {
        transaction_identity: TransactionIdentity::from_content(support::content(60)),
        idempotency_identity: IdempotencyIdentity::from_content(support::content(21)),
        request_identity: RequestIdentity::from_content(support::content(61)),
        expected_parent: base_request.expected_parent,
        transition_epoch: base_request.new_epoch_identity,
        publication_epoch: base_request.new_epoch_identity,
        phase: ObservedPhase::Committed,
    });
    assert_eq!(
        decide_transaction(&reused_state, base_request.clone(), support::policy()),
        Err(TransitionError::IdempotencyConflict)
    );

    let mut unbound = base_request.clone();
    unbound.authority.decision_identity = support::content(0);
    assert_eq!(
        decide_transaction(&support::state()?, unbound, support::policy()),
        Err(TransitionError::AuthorityRejected)
    );

    let mut unpublishable = base_request.clone();
    unpublishable.authority.can_publish = false;
    assert_eq!(
        decide_transaction(&support::state()?, unpublishable, support::policy()),
        Err(TransitionError::AuthorityRejected)
    );

    let mut uncommittable = base_request.clone();
    uncommittable.authority.can_commit = false;
    assert_eq!(
        decide_transaction(&support::state()?, uncommittable, support::policy()),
        Err(TransitionError::AuthorityRejected)
    );

    let mut reused_active = base_request.clone();
    reused_active.new_epoch_identity = support::epoch(2);
    assert_eq!(
        decide_transaction(&support::state()?, reused_active, support::policy()),
        Err(TransitionError::EpochIdentityConflict)
    );

    let mut reused_retained = base_request;
    reused_retained.new_epoch_identity = support::epoch(1);
    assert_eq!(
        decide_transaction(&support::state()?, reused_retained, support::policy()),
        Err(TransitionError::EpochIdentityConflict)
    );
    Ok(())
}

// A transaction that would apply nothing is refused rather than publishing a
// new epoch with no effects.
#[test]
fn an_empty_transaction_is_refused() -> TestResult {
    use neural_stream_memory_ir_store_core::store::{decide_transaction, TransitionError};

    let mut empty = support::request()?;
    empty.artifact_writes.clear();
    empty.edge_changes.clear();
    empty.status_changes.clear();
    empty.events.clear();
    assert_eq!(
        decide_transaction(&support::state()?, empty, support::policy()),
        Err(TransitionError::EmptyTransaction)
    );
    Ok(())
}

// A transaction with any single supported change is not an empty transaction.
#[test]
fn each_change_collection_can_supply_a_nonempty_transaction() -> TestResult {
    use neural_stream_memory_ir_store_core::store::{decide_transaction, TransactionDecision};

    // A second current artifact gives an edge-only change two distinct
    // endpoints; an edge may not join an artifact to itself.
    let mut state = support::state()?;
    state.artifacts.push(support::artifact("prior", 11, true)?);
    let policy = support::policy();
    let mut only_artifact = support::request()?;
    only_artifact.edge_changes.clear();
    only_artifact.status_changes.clear();
    only_artifact.events.clear();
    assert!(matches!(
        decide_transaction(&state, only_artifact, policy),
        Ok(TransactionDecision::Plan(_))
    ));

    let mut only_edge = support::request()?;
    only_edge.artifact_writes.clear();
    only_edge.status_changes.clear();
    only_edge.events.clear();
    only_edge.edge_changes[0].target =
        neural_stream_memory_ir_contracts_core::ArtifactId::parse("prior")
            .map_err(|_error| TestError::Domain)?;
    assert!(matches!(
        decide_transaction(&state, only_edge, policy),
        Ok(TransactionDecision::Plan(_))
    ));

    let mut only_status = support::request()?;
    only_status.artifact_writes.clear();
    only_status.edge_changes.clear();
    only_status.events.clear();
    only_status.status_changes[0].artifact_id =
        neural_stream_memory_ir_contracts_core::ArtifactId::parse("source")
            .map_err(|_error| TestError::Domain)?;
    assert!(matches!(
        decide_transaction(&state, only_status, policy),
        Ok(TransactionDecision::Plan(_))
    ));
    Ok(())
}

// Authority must be inside its observation window at the decision instant, and a
// rollback needs the explicit rollback right.
#[test]
fn expired_authority_and_missing_rollback_right_are_refused() -> TestResult {
    use neural_stream_memory_ir_store_core::store::{
        decide_transaction, TransactionMode, TransitionError,
    };

    let current = support::state()?;

    let mut expired = support::request()?;
    expired.current_time = Some(200);
    assert_eq!(
        decide_transaction(&current, expired, support::policy()),
        Err(TransitionError::AuthorityRejected)
    );

    let mut early = support::request()?;
    early.current_time = Some(99);
    assert_eq!(
        decide_transaction(&current, early, support::policy()),
        Err(TransitionError::AuthorityRejected)
    );

    let mut at_grant = support::request()?;
    at_grant.current_time = Some(100);
    assert!(decide_transaction(&current, at_grant, support::policy()).is_ok());

    let mut rollback = support::request()?;
    rollback.mode = TransactionMode::Rollback {
        target: support::epoch(1),
    };
    rollback.artifact_writes.clear();
    rollback.edge_changes.clear();
    rollback.status_changes.clear();
    rollback.events[0].kind = neural_stream_memory_ir_store_core::store::EventKind::RollbackPlanned;
    rollback.authority.can_rollback = false;
    assert_eq!(
        decide_transaction(&current, rollback, support::policy()),
        Err(TransitionError::RollbackAuthorityRejected)
    );
    Ok(())
}

// Repeating a status change for one artifact reports DuplicateChange exactly.
#[test]
fn duplicate_status_changes_report_duplicate_change() -> TestResult {
    use neural_stream_memory_ir_store_core::store::{
        decide_transaction, StatusChange, TransitionError,
    };

    let state = support::state()?;
    let mut request = support::request()?;
    let artifact_id = request.status_changes[0].artifact_id.clone();
    request.status_changes.push(StatusChange {
        artifact_id,
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
    });

    assert_eq!(
        decide_transaction(&state, request, support::policy()),
        Err(TransitionError::DuplicateChange)
    );
    Ok(())
}
