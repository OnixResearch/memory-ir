use neural_stream_memory_ir_contracts_core::ContentIdentity;
use neural_stream_memory_ir_core::recovery::{
    check_restore_request, decide_backup, decide_failover, decide_propagation, decide_replica,
    decide_restore, measure, AuthorityFacts, BackupDecision, BackupIdentity, BackupPolicy,
    BackupRefusal, ClockWindow, CopyFacts, CopyIdentity, CopyOperation, CopyOutcome, CopyRef,
    CopyRole, CorruptionControl, EpochBinding, EpochPosition, Error, FailoverDecision,
    FailoverRequest, FailoverStop, FencingIdentity, FencingObservation, IntegrityFacts,
    KeyIdentity, LagObservation, Manifest, Metrics, PointObservation, PriorTransition,
    PropagationDecision, PropagationPlan, PropagationRefusal, PropagationRequest, ReplicaDecision,
    ReplicaFacts, ReplicaIdentity, ReplicaOperation, ReplicaRequest, ReplicaView, RestoreDecision,
    RestoreIdentity, RestoreObservation, RestoreRefusal, RestoreRequest, RetentionClass,
    StagedRestore, StaleReason, WriterIdentity,
};
use neural_stream_memory_ir_store_core::store::{EpochIdentity, IdempotencyIdentity};

type TestResult = Result<(), &'static str>;

const fn identity(byte: u8) -> ContentIdentity {
    ContentIdentity::from_digest([byte; 32])
}

const fn epoch(byte: u8) -> EpochIdentity {
    EpochIdentity::from_content(identity(byte))
}

const fn binding(parent: Option<u8>, content: u8, graph: u8, history: u8) -> EpochBinding {
    EpochBinding {
        epoch: epoch(1),
        parent: match parent {
            Some(byte) => Some(epoch(byte)),
            None => None,
        },
        content_identity: identity(content),
        graph_identity: identity(graph),
        history_identity: identity(history),
    }
}

const fn policy() -> BackupPolicy {
    BackupPolicy {
        policy_identity: identity(40),
        allows_plaintext: false,
        permits_indefinite_retention: false,
        max_copies: 4,
        max_lag_epochs: 2,
    }
}

fn manifest(binding: EpochBinding) -> Manifest {
    Manifest {
        backup_identity: neural_stream_memory_ir_core::recovery::BackupIdentity::from_content(
            identity(50),
        ),
        repository_identity: identity(51),
        binding,
        policy_identity: identity(40),
        adapter_identity: identity(52),
        key_identity: Some(KeyIdentity::from_content(identity(53))),
        retention: RetentionClass::Scheduled { expires_at: 400 },
        created_at: Some(100),
        integrity: None,
    }
}

const fn verified_integrity(artifact_count: u64) -> IntegrityFacts {
    IntegrityFacts {
        is_content_verified: true,
        is_graph_verified: true,
        is_history_verified: true,
        has_complete_bytes: true,
        artifact_count,
        edge_count: 1,
    }
}

#[test]
fn repeated_complete_state_identities_and_self_parent_are_rejected() -> TestResult {
    let rejected = [
        binding(None, 11, 12, 11),
        binding(None, 11, 12, 12),
        binding(None, 11, 11, 11),
        binding(Some(1), 11, 12, 13),
    ];
    for invalid in rejected {
        assert_eq!(
            decide_backup(&manifest(invalid), policy()),
            Err(Error::InvalidEpochBinding)
        );
    }
    Ok(())
}

// The all-zero digest is the absent identity, so an epoch binding with a zero
// epoch, parent, content, graph or history identity binds nothing; backup,
// restore, replica and failover all reject it before deciding anything.
#[test]
fn absent_epoch_binding_identities_are_rejected() -> TestResult {
    let bound = binding(Some(2), 11, 12, 13);
    let at_epoch = |binding: EpochBinding| {
        let mut observed = observation();
        observed.point.restored_to.epoch = binding.epoch;
        observed
    };
    let read = |binding: EpochBinding| ReplicaRequest {
        replica: replica(binding),
        active_epoch: binding.epoch,
        operation: ReplicaOperation::Read,
        current_time: Some(150),
    };
    assert!(matches!(
        decide_backup(&manifest(bound), policy()),
        Ok(BackupDecision::Plan(_))
    ));
    assert!(matches!(
        decide_restore(&restore_request(bound), at_epoch(bound)),
        Ok(RestoreDecision::Publish(_))
    ));
    assert!(matches!(
        decide_replica(&read(bound), policy()),
        Ok(ReplicaDecision::Serve(_))
    ));
    assert!(matches!(
        decide_failover(&failover_request(bound), policy()),
        Ok(FailoverDecision::Transition(_))
    ));
    let unbound = [
        EpochBinding {
            epoch: epoch(0),
            ..bound
        },
        EpochBinding {
            parent: Some(epoch(0)),
            ..bound
        },
        EpochBinding {
            content_identity: identity(0),
            ..bound
        },
        EpochBinding {
            graph_identity: identity(0),
            ..bound
        },
        EpochBinding {
            history_identity: identity(0),
            ..bound
        },
    ];
    for invalid in unbound {
        assert_eq!(
            decide_backup(&manifest(invalid), policy()),
            Err(Error::InvalidEpochBinding)
        );
        assert_eq!(
            decide_restore(&restore_request(invalid), at_epoch(invalid)),
            Err(Error::InvalidEpochBinding)
        );
        assert_eq!(
            decide_replica(&read(invalid), policy()),
            Err(Error::InvalidEpochBinding)
        );
        assert_eq!(
            decide_failover(&failover_request(invalid), policy()),
            Err(Error::InvalidEpochBinding)
        );
    }
    Ok(())
}

#[test]
fn distinct_complete_state_identities_plan_without_claiming_observation() -> TestResult {
    let plan = decide_backup(&manifest(binding(None, 11, 12, 13)), policy())
        .map_err(|_error| "binding must be accepted")?;
    let BackupDecision::Plan(plan) = plan else {
        return Err("an unobserved backup must plan");
    };
    assert!(!plan.is_observed);
    assert_eq!(plan.binding.content_identity, identity(11));
    Ok(())
}

#[test]
fn observed_verified_copy_requires_a_creation_observation() -> TestResult {
    let mut verified = manifest(binding(None, 11, 12, 13));
    verified.integrity = Some(verified_integrity(3));
    let decision =
        decide_backup(&verified, policy()).map_err(|_error| "binding must be accepted")?;
    let BackupDecision::Observe(plan) = decision else {
        return Err("a verified copy must be observed");
    };
    assert!(plan.is_observed);

    for invalid in [
        IntegrityFacts {
            is_content_verified: false,
            ..verified_integrity(3)
        },
        IntegrityFacts {
            is_graph_verified: false,
            ..verified_integrity(3)
        },
        IntegrityFacts {
            is_history_verified: false,
            ..verified_integrity(3)
        },
        IntegrityFacts {
            has_complete_bytes: false,
            ..verified_integrity(3)
        },
    ] {
        let mut incomplete = manifest(binding(None, 11, 12, 13));
        incomplete.integrity = Some(invalid);
        assert_eq!(
            decide_backup(&incomplete, policy()).map_err(|_error| "binding must be accepted")?,
            BackupDecision::Refuse(BackupRefusal::UnverifiedCopy)
        );
    }

    let mut unobserved_creation = verified;
    unobserved_creation.created_at = None;
    assert_eq!(
        decide_backup(&unobserved_creation, policy())
            .map_err(|_error| "binding must be accepted")?,
        BackupDecision::Refuse(BackupRefusal::MissingCreationObservation)
    );

    let mut empty = manifest(binding(None, 11, 12, 13));
    empty.integrity = Some(verified_integrity(0));
    assert_eq!(
        decide_backup(&empty, policy()).map_err(|_error| "binding must be accepted")?,
        BackupDecision::Refuse(BackupRefusal::UnverifiedCopy)
    );
    Ok(())
}

#[test]
fn expired_schedule_and_missing_key_refuse_before_any_plan() -> TestResult {
    let mut expired = manifest(binding(None, 11, 12, 13));
    expired.created_at = Some(400);
    assert_eq!(
        decide_backup(&expired, policy()).map_err(|_error| "binding must be accepted")?,
        BackupDecision::Refuse(BackupRefusal::RetentionExpired)
    );

    let mut indefinite = manifest(binding(None, 11, 12, 13));
    indefinite.retention = RetentionClass::Indefinite;
    assert_eq!(
        decide_backup(&indefinite, policy()).map_err(|_error| "binding must be accepted")?,
        BackupDecision::Refuse(BackupRefusal::RetentionNotPermitted)
    );

    let mut keyless = manifest(binding(None, 11, 12, 13));
    keyless.key_identity = None;
    assert_eq!(
        decide_backup(&keyless, policy()).map_err(|_error| "binding must be accepted")?,
        BackupDecision::Refuse(BackupRefusal::MissingKeyIdentity)
    );

    let permitted = indefinite;
    let mut policy_permitting_indefinite = policy();
    policy_permitting_indefinite.permits_indefinite_retention = true;
    assert!(matches!(
        decide_backup(&permitted, policy_permitting_indefinite)
            .map_err(|_error| "binding must be accepted")?,
        BackupDecision::Plan(_)
    ));
    Ok(())
}

// The all-zero digest is the absent identity: a backup that names it as its
// backup, repository, adapter or hold identity binds nothing and is rejected,
// and a zero key identity is no observed key, so the copy is refused.
#[test]
fn absent_backup_identities_are_rejected() -> TestResult {
    let bound = manifest(binding(None, 11, 12, 13));
    assert!(matches!(
        decide_backup(&bound, policy()),
        Ok(BackupDecision::Plan(_))
    ));
    let mut held = bound.clone();
    held.retention = RetentionClass::Held {
        hold_identity: identity(110),
    };
    assert!(matches!(
        decide_backup(&held, policy()),
        Ok(BackupDecision::Plan(_))
    ));

    let mut keyless = bound.clone();
    keyless.key_identity = Some(KeyIdentity::from_content(identity(0)));
    assert_eq!(
        decide_backup(&keyless, policy()),
        Ok(BackupDecision::Refuse(BackupRefusal::MissingKeyIdentity))
    );
    let mut observed = bound.clone();
    observed.integrity = Some(verified_integrity(3));
    assert!(matches!(
        decide_backup(&observed, policy()),
        Ok(BackupDecision::Observe(_))
    ));
    observed.key_identity = Some(KeyIdentity::from_content(identity(0)));
    assert_eq!(
        decide_backup(&observed, policy()),
        Ok(BackupDecision::Refuse(BackupRefusal::MissingKeyIdentity))
    );

    let mut unbound = bound.clone();
    unbound.backup_identity = BackupIdentity::from_content(identity(0));
    assert_eq!(
        decide_backup(&unbound, policy()),
        Err(Error::MissingIdentity("backup"))
    );
    let mut unbound = bound.clone();
    unbound.repository_identity = identity(0);
    assert_eq!(
        decide_backup(&unbound, policy()),
        Err(Error::MissingIdentity("repository"))
    );
    let mut unbound = bound.clone();
    unbound.adapter_identity = identity(0);
    assert_eq!(
        decide_backup(&unbound, policy()),
        Err(Error::MissingIdentity("adapter"))
    );
    let mut unbound = held;
    unbound.retention = RetentionClass::Held {
        hold_identity: identity(0),
    };
    assert_eq!(
        decide_backup(&unbound, policy()),
        Err(Error::MissingIdentity("retention"))
    );
    Ok(())
}

fn staged(binding: EpochBinding) -> StagedRestore {
    StagedRestore {
        content_identity: binding.content_identity,
        graph_identity: binding.graph_identity,
        history_identity: binding.history_identity,
        policy_identity: identity(40),
        is_isolated: true,
        targets_active_repository: false,
        retention: RetentionClass::Scheduled { expires_at: 400 },
        corruption: CorruptionControl {
            injected: 2,
            detected: 2,
            missing_edges: 0,
        },
    }
}

fn authority() -> AuthorityFacts {
    AuthorityFacts {
        decision_identity: identity(60),
        can_transition_role: true,
        can_publish_restore: true,
        observed_at: 100,
        valid_until: 300,
    }
}

fn observation() -> RestoreObservation {
    RestoreObservation {
        point: PointObservation {
            lost_from: EpochPosition {
                epoch: epoch(1),
                sequence: 9,
            },
            restored_to: EpochPosition {
                epoch: epoch(1),
                sequence: 6,
            },
        },
        clock: Some(ClockWindow {
            started_at: 100,
            finished_at: 160,
        }),
    }
}

fn restore_request(binding: EpochBinding) -> RestoreRequest {
    RestoreRequest {
        restore_identity: RestoreIdentity::from_content(identity(70)),
        backup_identity: BackupIdentity::from_content(identity(50)),
        binding,
        policy_identity: identity(40),
        staged: staged(binding),
        authority: Some(authority()),
        current_time: Some(150),
    }
}

#[test]
fn restore_publishes_only_through_current_authority_and_measured_facts() -> TestResult {
    let request = restore_request(binding(None, 11, 12, 13));
    let decision =
        decide_restore(&request, observation()).map_err(|_error| "binding must be accepted")?;
    let RestoreDecision::Publish(plan) = decision else {
        return Err("current authority must admit publication");
    };
    assert_eq!(plan.metrics.recovery_point_transactions, 3);
    assert_eq!(plan.metrics.recovery_time_seconds, Some(60));
    let publication = plan.publication.ok_or("publication must be planned")?;
    assert_eq!(publication.epoch, request.binding.epoch);
    assert_eq!(publication.authority_decision_identity, identity(60));

    let mut unobserved_clock = observation();
    unobserved_clock.clock = None;
    let RestoreDecision::Publish(unmeasured) =
        decide_restore(&request, unobserved_clock).map_err(|_error| "binding must be accepted")?
    else {
        return Err("publication must not depend on a clock observation");
    };
    assert_eq!(unmeasured.metrics.recovery_time_seconds, None);
    Ok(())
}

// Restore and failover authority cannot be observed after their decision instant.
#[test]
fn authority_must_be_observed_no_later_than_restore_or_failover_decision() -> TestResult {
    let binding = binding(None, 11, 12, 13);

    let mut restore = restore_request(binding);
    restore.authority = Some(AuthorityFacts {
        observed_at: 150,
        ..authority()
    });
    assert!(matches!(
        decide_restore(&restore, observation()).map_err(|_error| "binding must be accepted")?,
        RestoreDecision::Publish(_)
    ));
    restore.authority = Some(AuthorityFacts {
        observed_at: 151,
        ..authority()
    });
    assert_eq!(
        decide_restore(&restore, observation()).map_err(|_error| "binding must be accepted")?,
        RestoreDecision::Refuse(RestoreRefusal::AuthorityExpired)
    );

    let mut failover = failover_request(binding);
    failover.authority = Some(AuthorityFacts {
        observed_at: 150,
        ..authority()
    });
    assert!(matches!(
        decide_failover(&failover, policy()).map_err(|_error| "binding must be accepted")?,
        FailoverDecision::Transition(_)
    ));
    failover.authority = Some(AuthorityFacts {
        observed_at: 151,
        ..authority()
    });
    assert_eq!(
        decide_failover(&failover, policy()).map_err(|_error| "binding must be accepted")?,
        FailoverDecision::Stop(FailoverStop::AuthorityStale)
    );
    Ok(())
}

#[test]
fn restore_stages_without_publication_when_authority_is_absent() -> TestResult {
    let mut request = restore_request(binding(None, 11, 12, 13));
    request.authority = None;
    let decision =
        decide_restore(&request, observation()).map_err(|_error| "binding must be accepted")?;
    let RestoreDecision::Stage(plan) = decision else {
        return Err("staging must not publish");
    };
    assert!(plan.publication.is_none());
    assert_eq!(plan.epoch, request.binding.epoch);
    Ok(())
}

#[test]
fn restore_refuses_vacuous_control_mismatch_and_stale_authority() -> TestResult {
    let binding = binding(None, 11, 12, 13);

    let mut vacuous = restore_request(binding);
    vacuous.staged.corruption = CorruptionControl {
        injected: 0,
        detected: 0,
        missing_edges: 0,
    };
    assert_eq!(
        decide_restore(&vacuous, observation()).map_err(|_error| "binding must be accepted")?,
        RestoreDecision::Refuse(RestoreRefusal::CorruptionControlFailed)
    );

    let mut undetected = restore_request(binding);
    undetected.staged.corruption = CorruptionControl {
        injected: 2,
        detected: 1,
        missing_edges: 0,
    };
    assert_eq!(
        decide_restore(&undetected, observation()).map_err(|_error| "binding must be accepted")?,
        RestoreDecision::Refuse(RestoreRefusal::CorruptionControlFailed)
    );

    let mut graph = restore_request(binding);
    graph.staged.graph_identity = identity(14);
    assert_eq!(
        decide_restore(&graph, observation()).map_err(|_error| "binding must be accepted")?,
        RestoreDecision::Refuse(RestoreRefusal::GraphClosureMismatch)
    );

    let mut history = restore_request(binding);
    history.staged.history_identity = identity(15);
    assert_eq!(
        decide_restore(&history, observation()).map_err(|_error| "binding must be accepted")?,
        RestoreDecision::Refuse(RestoreRefusal::HistoryMismatch)
    );

    let mut shared = restore_request(binding);
    shared.staged.is_isolated = false;
    assert_eq!(
        decide_restore(&shared, observation()).map_err(|_error| "binding must be accepted")?,
        RestoreDecision::Refuse(RestoreRefusal::StagingNotIsolated)
    );

    let mut in_place = restore_request(binding);
    in_place.staged.targets_active_repository = true;
    assert_eq!(
        decide_restore(&in_place, observation()).map_err(|_error| "binding must be accepted")?,
        RestoreDecision::Refuse(RestoreRefusal::TargetsActiveRepository)
    );

    let mut stale = restore_request(binding);
    stale.authority = Some(AuthorityFacts {
        valid_until: 140,
        ..authority()
    });
    assert_eq!(
        decide_restore(&stale, observation()).map_err(|_error| "binding must be accepted")?,
        RestoreDecision::Refuse(RestoreRefusal::AuthorityExpired)
    );

    let mut denied = restore_request(binding);
    denied.authority = Some(AuthorityFacts {
        can_publish_restore: false,
        ..authority()
    });
    assert_eq!(
        decide_restore(&denied, observation()).map_err(|_error| "binding must be accepted")?,
        RestoreDecision::Refuse(RestoreRefusal::AuthorityDenied)
    );

    let mut clockless = restore_request(binding);
    clockless.current_time = None;
    assert_eq!(
        decide_restore(&clockless, observation()).map_err(|_error| "binding must be accepted")?,
        RestoreDecision::Refuse(RestoreRefusal::MissingClock)
    );

    let mut foreign_content = restore_request(binding);
    foreign_content.staged.content_identity = identity(16);
    assert_eq!(
        decide_restore(&foreign_content, observation())
            .map_err(|_error| "binding must be accepted")?,
        RestoreDecision::Refuse(RestoreRefusal::CanonicalIdentityMismatch)
    );

    let mut foreign_policy = restore_request(binding);
    foreign_policy.staged.policy_identity = identity(41);
    assert_eq!(
        decide_restore(&foreign_policy, observation())
            .map_err(|_error| "binding must be accepted")?,
        RestoreDecision::Refuse(RestoreRefusal::PolicyIncompatible)
    );

    let mut missing_graph_edge = restore_request(binding);
    missing_graph_edge.staged.corruption.missing_edges = 1;
    assert_eq!(
        decide_restore(&missing_graph_edge, observation())
            .map_err(|_error| "binding must be accepted")?,
        RestoreDecision::Refuse(RestoreRefusal::GraphClosureMismatch)
    );

    // Staged retention expires exclusively: a copy scheduled to expire at the
    // decision instant is already inadmissible.
    let mut expiring = restore_request(binding);
    expiring.staged.retention = RetentionClass::Scheduled { expires_at: 150 };
    assert_eq!(
        decide_restore(&expiring, observation()).map_err(|_error| "binding must be accepted")?,
        RestoreDecision::Refuse(RestoreRefusal::RetentionInadmissible)
    );
    let mut retained = restore_request(binding);
    retained.staged.retention = RetentionClass::Scheduled { expires_at: 151 };
    assert!(matches!(
        decide_restore(&retained, observation()).map_err(|_error| "binding must be accepted")?,
        RestoreDecision::Publish(_)
    ));
    // A staged copy kept indefinitely never expires, so it stays admissible.
    let mut indefinite = restore_request(binding);
    indefinite.staged.retention = RetentionClass::Indefinite;
    assert!(matches!(
        decide_restore(&indefinite, observation()).map_err(|_error| "binding must be accepted")?,
        RestoreDecision::Publish(_)
    ));

    // The observed restore point must land on the bound epoch.
    let mut elsewhere = observation();
    elsewhere.point.restored_to.epoch = epoch(2);
    assert_eq!(
        decide_restore(&restore_request(binding), elsewhere)
            .map_err(|_error| "binding must be accepted")?,
        RestoreDecision::Refuse(RestoreRefusal::CanonicalIdentityMismatch)
    );
    Ok(())
}

// The all-zero digest is the absent identity: a restore that names it as its
// restore, backup or staged hold identity, or as its reviewed policy, binds
// nothing, so it is rejected before staging or publication is planned.
#[test]
fn absent_restore_identities_are_rejected() -> TestResult {
    let bound = restore_request(binding(None, 11, 12, 13));
    let mut held = bound;
    held.staged.retention = RetentionClass::Held {
        hold_identity: identity(110),
    };
    for control in [bound, held] {
        assert!(matches!(
            decide_restore(&control, observation()),
            Ok(RestoreDecision::Publish(_))
        ));
        let staging = RestoreRequest {
            authority: None,
            ..control
        };
        assert!(matches!(
            decide_restore(&staging, observation()),
            Ok(RestoreDecision::Stage(_))
        ));
    }

    let mut restore = bound;
    restore.restore_identity = RestoreIdentity::from_content(identity(0));
    let mut backup = bound;
    backup.backup_identity = BackupIdentity::from_content(identity(0));
    let mut unreviewed = bound;
    unreviewed.policy_identity = identity(0);
    unreviewed.staged.policy_identity = identity(0);
    let mut hold = held;
    hold.staged.retention = RetentionClass::Held {
        hold_identity: identity(0),
    };
    for (invalid, expected) in [
        (restore, Error::MissingIdentity("restore")),
        (backup, Error::MissingIdentity("backup")),
        (unreviewed, Error::InvalidPolicy),
        (hold, Error::MissingIdentity("staged.retention")),
    ] {
        assert_eq!(decide_restore(&invalid, observation()), Err(expected));
        let staging = RestoreRequest {
            authority: None,
            ..invalid
        };
        assert_eq!(decide_restore(&staging, observation()), Err(expected));
    }
    Ok(())
}

fn check_restore(request: &RestoreRequest) -> Result<(), Error> {
    check_restore_request(
        request.restore_identity,
        request.backup_identity,
        &request.binding,
        request.policy_identity,
        request.authority,
    )
}

// The request check rejects, without any staged fact, exactly what the restore
// decision rejects first, so a shell can refuse before it stages anything. A
// defect only the staged copy shows passes the check and is still rejected by
// the decision.
#[test]
fn restore_request_check_rejects_without_staged_facts() -> TestResult {
    let bound = restore_request(binding(None, 11, 12, 13));
    assert_eq!(check_restore(&bound), Ok(()));

    let mut self_parent = bound;
    self_parent.binding.parent = Some(self_parent.binding.epoch);
    let mut restore = bound;
    restore.restore_identity = RestoreIdentity::from_content(identity(0));
    let mut backup = bound;
    backup.backup_identity = BackupIdentity::from_content(identity(0));
    let mut unreviewed = bound;
    unreviewed.policy_identity = identity(0);
    let mut backward = bound;
    backward.authority = Some(AuthorityFacts {
        valid_until: authority().observed_at,
        ..authority()
    });
    for (invalid, expected) in [
        (self_parent, Error::InvalidEpochBinding),
        (restore, Error::MissingIdentity("restore")),
        (backup, Error::MissingIdentity("backup")),
        (unreviewed, Error::InvalidPolicy),
        (backward, Error::InvalidAuthorityWindow),
    ] {
        assert_eq!(check_restore(&invalid), Err(expected));
        assert_eq!(decide_restore(&invalid, observation()), Err(expected));
    }

    let mut held = bound;
    held.staged.retention = RetentionClass::Held {
        hold_identity: identity(0),
    };
    assert_eq!(check_restore(&held), Ok(()));
    assert_eq!(
        decide_restore(&held, observation()),
        Err(Error::MissingIdentity("staged.retention"))
    );
    Ok(())
}

fn replica(binding: EpochBinding) -> ReplicaFacts {
    ReplicaFacts {
        replica_identity: ReplicaIdentity::from_content(identity(80)),
        binding,
        source_writer: WriterIdentity::from_content(identity(81)),
        lag: Some(LagObservation {
            epochs_behind: 1,
            observed_at: 140,
        }),
        is_read_only: true,
    }
}

// r[verify recovery_extraction.behavior.replica_never_writes]
#[test]
fn replica_serves_reads_only_within_policy_lag() -> TestResult {
    let binding = binding(None, 11, 12, 13);
    let request = ReplicaRequest {
        replica: replica(binding),
        active_epoch: binding.epoch,
        operation: ReplicaOperation::Read,
        current_time: Some(150),
    };
    let decision =
        decide_replica(&request, policy()).map_err(|_error| "binding must be accepted")?;
    let ReplicaDecision::Serve(view) = decision else {
        return Err("a current read-only replica must serve");
    };
    assert!(!view.is_write_authorized);
    assert_eq!(view.lag_epochs, Some(1));

    let write = ReplicaRequest {
        operation: ReplicaOperation::Transaction,
        ..request
    };
    assert_eq!(
        decide_replica(&write, policy()).map_err(|_error| "binding must be accepted")?,
        ReplicaDecision::DenyWrite(view_of(&write))
    );

    let stale_lag = ReplicaRequest {
        replica: ReplicaFacts {
            lag: Some(LagObservation {
                epochs_behind: 3,
                observed_at: 140,
            }),
            ..replica(binding)
        },
        ..request
    };
    assert_eq!(
        decide_replica(&stale_lag, policy()).map_err(|_error| "binding must be accepted")?,
        ReplicaDecision::DenyStale(view_of(&stale_lag), StaleReason::LagExceedsPolicy)
    );

    let writable = ReplicaRequest {
        replica: ReplicaFacts {
            is_read_only: false,
            ..replica(binding)
        },
        ..request
    };
    assert_eq!(
        decide_replica(&writable, policy()).map_err(|_error| "binding must be accepted")?,
        ReplicaDecision::DenyStale(view_of(&writable), StaleReason::NotReadOnly)
    );

    let other_epoch = ReplicaRequest {
        active_epoch: epoch(2),
        ..request
    };
    assert_eq!(
        decide_replica(&other_epoch, policy()).map_err(|_error| "binding must be accepted")?,
        ReplicaDecision::DenyStale(view_of(&other_epoch), StaleReason::NotAtActiveEpoch)
    );

    // A lag observation from the decision instant serves; one from the future, a
    // missing observation and a missing clock do not.
    let lag_at = |observed_at: i64| ReplicaRequest {
        replica: ReplicaFacts {
            lag: Some(LagObservation {
                epochs_behind: 1,
                observed_at,
            }),
            ..replica(binding)
        },
        ..request
    };
    assert!(matches!(
        decide_replica(&lag_at(150), policy()).map_err(|_error| "binding must be accepted")?,
        ReplicaDecision::Serve(_)
    ));
    let at_max_lag = ReplicaRequest {
        replica: ReplicaFacts {
            lag: Some(LagObservation {
                epochs_behind: policy().max_lag_epochs,
                observed_at: 140,
            }),
            ..replica(binding)
        },
        ..request
    };
    assert!(matches!(
        decide_replica(&at_max_lag, policy()).map_err(|_error| "binding must be accepted")?,
        ReplicaDecision::Serve(_)
    ));
    let future_lag = lag_at(151);
    assert_eq!(
        decide_replica(&future_lag, policy()).map_err(|_error| "binding must be accepted")?,
        ReplicaDecision::DenyStale(view_of(&future_lag), StaleReason::MissingClock)
    );
    let unobserved = ReplicaRequest {
        replica: ReplicaFacts {
            lag: None,
            ..replica(binding)
        },
        ..request
    };
    assert_eq!(
        decide_replica(&unobserved, policy()).map_err(|_error| "binding must be accepted")?,
        ReplicaDecision::DenyStale(view_of(&unobserved), StaleReason::MissingLagObservation)
    );
    let clockless = ReplicaRequest {
        current_time: None,
        ..request
    };
    assert_eq!(
        decide_replica(&clockless, policy()).map_err(|_error| "binding must be accepted")?,
        ReplicaDecision::DenyStale(view_of(&clockless), StaleReason::MissingClock)
    );
    Ok(())
}

// The all-zero digest is the absent identity: a replica observed under it, or
// replicating from a writer named by it, binds nothing, so it is rejected
// before any read is served or any write is denied.
#[test]
fn absent_replica_identities_are_rejected() -> TestResult {
    let binding = binding(None, 11, 12, 13);
    let read = ReplicaRequest {
        replica: replica(binding),
        active_epoch: binding.epoch,
        operation: ReplicaOperation::Read,
        current_time: Some(150),
    };
    let write = ReplicaRequest {
        operation: ReplicaOperation::Transaction,
        ..read
    };
    assert_eq!(
        decide_replica(&read, policy()),
        Ok(ReplicaDecision::Serve(view_of(&read)))
    );
    assert_eq!(
        decide_replica(&write, policy()),
        Ok(ReplicaDecision::DenyWrite(view_of(&write)))
    );
    for request in [read, write] {
        let mut unbound = request;
        unbound.replica.replica_identity = ReplicaIdentity::from_content(identity(0));
        assert_eq!(
            decide_replica(&unbound, policy()),
            Err(Error::MissingIdentity("replica"))
        );
        let mut unbound = request;
        unbound.replica.source_writer = WriterIdentity::from_content(identity(0));
        assert_eq!(
            decide_replica(&unbound, policy()),
            Err(Error::MissingIdentity("source_writer"))
        );
    }
    Ok(())
}

/// The view a decision must carry for one request.
fn view_of(request: &ReplicaRequest) -> ReplicaView {
    ReplicaView {
        replica_identity: request.replica.replica_identity,
        source_writer: request.replica.source_writer,
        epoch: request.replica.binding.epoch,
        lag_epochs: request.replica.lag.map(|lag| lag.epochs_behind),
        is_write_authorized: false,
    }
}

fn failover_request(binding: EpochBinding) -> FailoverRequest {
    FailoverRequest {
        prior_writer: WriterIdentity::from_content(identity(81)),
        replica: replica(binding),
        active_epoch: binding.epoch,
        idempotency_identity: IdempotencyIdentity::from_content(identity(90)),
        request_identity: identity(91),
        policy_identity: identity(40),
        fencing: Some(FencingObservation {
            fencing_identity: FencingIdentity::from_content(identity(92)),
            writer: WriterIdentity::from_content(identity(81)),
            is_fenced: true,
            observed_at: 140,
        }),
        authority: Some(authority()),
        prior: None,
        current_time: Some(150),
    }
}

#[test]
fn failover_requires_fencing_and_never_promotes_a_writable_replica() -> TestResult {
    let binding = binding(None, 11, 12, 13);
    let request = failover_request(binding);
    let decision =
        decide_failover(&request, policy()).map_err(|_error| "binding must be accepted")?;
    let FailoverDecision::Transition(plan) = decision else {
        return Err("fenced writer must admit the transition");
    };
    assert_eq!(plan.fenced_writer, request.prior_writer);
    assert_eq!(plan.active_writer, request.replica.replica_identity);
    assert_eq!(plan.epoch, binding.epoch);

    // Without a clock no authority is current, so the role transition stops.
    assert_eq!(
        decide_failover(
            &FailoverRequest {
                current_time: None,
                ..request
            },
            policy(),
        )
        .map_err(|_error| "binding must be accepted")?,
        FailoverDecision::Stop(FailoverStop::AuthorityStale)
    );

    let replay = decide_failover(
        &FailoverRequest {
            prior: Some(PriorTransition {
                idempotency_identity: request.idempotency_identity,
                request_identity: request.request_identity,
                active_writer: WriterIdentity::from_content(identity(81)),
            }),
            ..request
        },
        policy(),
    )
    .map_err(|_error| "binding must be accepted")?;
    assert!(matches!(replay, FailoverDecision::Replay(_)));

    assert_eq!(
        decide_failover(
            &FailoverRequest {
                prior: Some(PriorTransition {
                    idempotency_identity: request.idempotency_identity,
                    request_identity: identity(99),
                    active_writer: WriterIdentity::from_content(identity(81)),
                }),
                ..request
            },
            policy(),
        ),
        Err(Error::TransitionIdentityConflict)
    );

    assert_eq!(
        decide_failover(
            &FailoverRequest {
                fencing: None,
                ..request
            },
            policy(),
        )
        .map_err(|_error| "binding must be accepted")?,
        FailoverDecision::Stop(FailoverStop::FencingUnknown)
    );

    assert_eq!(
        decide_failover(
            &FailoverRequest {
                fencing: Some(FencingObservation {
                    is_fenced: false,
                    ..FencingObservation {
                        fencing_identity: FencingIdentity::from_content(identity(92)),
                        writer: WriterIdentity::from_content(identity(81)),
                        is_fenced: true,
                        observed_at: 140,
                    }
                }),
                ..request
            },
            policy(),
        )
        .map_err(|_error| "binding must be accepted")?,
        FailoverDecision::Stop(FailoverStop::FencingFailed)
    );

    assert_eq!(
        decide_failover(
            &FailoverRequest {
                replica: ReplicaFacts {
                    is_read_only: false,
                    ..replica(binding)
                },
                ..request
            },
            policy(),
        )
        .map_err(|_error| "binding must be accepted")?,
        FailoverDecision::Stop(FailoverStop::ReplicaNotReadOnly)
    );

    let stop = |request: FailoverRequest| -> Result<FailoverDecision, &'static str> {
        decide_failover(&request, policy()).map_err(|_error| "binding must be accepted")
    };
    let fencing = |writer: u8, observed_at: i64| {
        Some(FencingObservation {
            fencing_identity: FencingIdentity::from_content(identity(92)),
            writer: WriterIdentity::from_content(identity(writer)),
            is_fenced: true,
            observed_at,
        })
    };
    assert_eq!(
        stop(FailoverRequest {
            authority: Some(AuthorityFacts {
                can_transition_role: false,
                ..authority()
            }),
            ..request
        })?,
        FailoverDecision::Stop(FailoverStop::AuthorityDenied)
    );
    assert_eq!(
        stop(FailoverRequest {
            authority: Some(AuthorityFacts {
                valid_until: 150,
                ..authority()
            }),
            ..request
        })?,
        FailoverDecision::Stop(FailoverStop::AuthorityStale)
    );
    assert_eq!(
        stop(FailoverRequest {
            active_epoch: epoch(2),
            ..request
        })?,
        FailoverDecision::Stop(FailoverStop::ReplicaNotAdmitted)
    );
    assert_eq!(
        stop(FailoverRequest {
            fencing: fencing(82, 140),
            ..request
        })?,
        FailoverDecision::Stop(FailoverStop::FencingWriterMismatch)
    );
    // Fencing observed at the decision instant admits the transition; fencing
    // reported from the future is not an observation.
    assert!(matches!(
        stop(FailoverRequest {
            fencing: fencing(81, 150),
            ..request
        })?,
        FailoverDecision::Transition(_)
    ));
    assert_eq!(
        stop(FailoverRequest {
            fencing: fencing(81, 151),
            ..request
        })?,
        FailoverDecision::Stop(FailoverStop::FencingUnknown)
    );
    Ok(())
}

// The all-zero digest is the absent identity: a failover that names it as the
// prior writer, the replica, its source writer, the transition's idempotency
// or request identity, or any identity of a retained prior transition binds
// nothing and is rejected before any replay; a fencing observation with the
// zero fencing identity is no fencing result, so the role change stops.
#[test]
fn absent_failover_identities_are_rejected() -> TestResult {
    let request = failover_request(binding(None, 11, 12, 13));
    let prior = PriorTransition {
        idempotency_identity: request.idempotency_identity,
        request_identity: request.request_identity,
        active_writer: WriterIdentity::from_content(identity(80)),
    };
    let replayed = FailoverRequest {
        prior: Some(prior),
        ..request
    };
    assert!(matches!(
        decide_failover(&request, policy()),
        Ok(FailoverDecision::Transition(_))
    ));
    assert_eq!(
        decide_failover(&replayed, policy()),
        Ok(FailoverDecision::Replay(prior))
    );

    let zero_writer = WriterIdentity::from_content(identity(0));
    let zero_idempotency = IdempotencyIdentity::from_content(identity(0));
    let mut prior_writer = request;
    prior_writer.prior_writer = zero_writer;
    prior_writer.fencing = request.fencing.map(|fencing| FencingObservation {
        writer: zero_writer,
        ..fencing
    });
    let mut replica = request;
    replica.replica.replica_identity = ReplicaIdentity::from_content(identity(0));
    let mut source_writer = request;
    source_writer.replica.source_writer = zero_writer;
    let mut idempotency = request;
    idempotency.idempotency_identity = zero_idempotency;
    let mut request_identity = request;
    request_identity.request_identity = identity(0);
    let replayed_idempotency = FailoverRequest {
        idempotency_identity: zero_idempotency,
        prior: Some(PriorTransition {
            idempotency_identity: zero_idempotency,
            ..prior
        }),
        ..request
    };
    let unmatched_prior = FailoverRequest {
        prior: Some(PriorTransition {
            idempotency_identity: zero_idempotency,
            ..prior
        }),
        ..request
    };
    let prior_request = FailoverRequest {
        prior: Some(PriorTransition {
            request_identity: identity(0),
            ..prior
        }),
        ..request
    };
    let prior_writer_replayed = FailoverRequest {
        prior: Some(PriorTransition {
            active_writer: zero_writer,
            ..prior
        }),
        ..request
    };
    for (invalid, field) in [
        (prior_writer, "prior_writer"),
        (replica, "replica"),
        (source_writer, "source_writer"),
        (idempotency, "idempotency"),
        (request_identity, "request"),
        (replayed_idempotency, "idempotency"),
        (unmatched_prior, "prior.idempotency"),
        (prior_request, "prior.request"),
        (prior_writer_replayed, "prior.active_writer"),
    ] {
        assert_eq!(
            decide_failover(&invalid, policy()),
            Err(Error::MissingIdentity(field))
        );
    }

    let unfenced = FailoverRequest {
        fencing: request.fencing.map(|fencing| FencingObservation {
            fencing_identity: FencingIdentity::from_content(identity(0)),
            ..fencing
        }),
        ..request
    };
    assert_eq!(
        decide_failover(&unfenced, policy()),
        Ok(FailoverDecision::Stop(FailoverStop::FencingUnknown))
    );
    Ok(())
}

// The prior writer must be fenced before another writer becomes active, so a
// replica that is the fenced writer itself is never admitted for promotion.
#[test]
fn failover_never_promotes_the_fenced_writer() -> TestResult {
    let request = failover_request(binding(None, 11, 12, 13));
    assert!(matches!(
        decide_failover(&request, policy()),
        Ok(FailoverDecision::Transition(_))
    ));
    let mut fenced = request;
    fenced.replica.replica_identity =
        ReplicaIdentity::from_content(request.prior_writer.content_identity());
    assert_eq!(
        decide_failover(&fenced, policy()),
        Ok(FailoverDecision::Stop(FailoverStop::ReplicaNotAdmitted))
    );
    Ok(())
}

// A replica is admitted for promotion only as it would be for a read: it must
// bind a lag observation, observed no later than the decision instant, within
// the reviewed lag bound. Freshness alone still grants nothing.
#[test]
fn failover_admits_only_a_replica_within_policy_lag() -> TestResult {
    let request = failover_request(binding(None, 11, 12, 13));
    let lagging = |lag: Option<LagObservation>| FailoverRequest {
        replica: ReplicaFacts {
            lag,
            ..request.replica
        },
        ..request
    };
    let observed = |epochs_behind: u64, observed_at: i64| {
        Some(LagObservation {
            epochs_behind,
            observed_at,
        })
    };
    for admitted in [
        request,
        lagging(observed(policy().max_lag_epochs, 140)),
        lagging(observed(1, 150)),
    ] {
        assert!(matches!(
            decide_failover(&admitted, policy()),
            Ok(FailoverDecision::Transition(_))
        ));
    }
    for stale in [
        lagging(None),
        lagging(observed(policy().max_lag_epochs + 1, 140)),
        lagging(observed(1, 151)),
    ] {
        assert_eq!(
            decide_failover(&stale, policy()),
            Ok(FailoverDecision::Stop(FailoverStop::ReplicaNotAdmitted))
        );
    }
    Ok(())
}

// Missing authority is reported before the otherwise valid fencing and replica checks.
#[test]
fn failover_without_authority_reports_missing_authority() -> TestResult {
    let binding = binding(None, 11, 12, 13);
    let request = FailoverRequest {
        authority: None,
        ..failover_request(binding)
    };
    assert_eq!(
        decide_failover(&request, policy()).map_err(|_error| "binding must be accepted")?,
        FailoverDecision::Stop(FailoverStop::MissingAuthority)
    );
    Ok(())
}

fn copy(byte: u8, outcome: Option<CopyOutcome>) -> CopyFacts {
    CopyFacts {
        copy_identity: CopyIdentity::from_content(identity(byte)),
        role: CopyRole::Backup,
        retention: RetentionClass::Scheduled { expires_at: 400 },
        outcome,
    }
}

fn propagation(operation: CopyOperation, copies: Vec<CopyFacts>) -> PropagationRequest {
    PropagationRequest {
        payload_identity: CopyIdentity::from_content(identity(100)),
        policy_identity: identity(40),
        operation,
        active_hold: None,
        copies,
        is_enumeration_complete: true,
        max_copies: 4,
        current_time: Some(150),
    }
}

const fn held(byte: u8) -> RetentionClass {
    RetentionClass::Held {
        hold_identity: identity(byte),
    }
}

// The all-zero digest is the absent identity: a propagation that names it as
// its payload, reviewed policy, active hold, a copy, or a copy's declared or
// reported hold binds nothing, so it is rejected before any copy is planned.
#[test]
fn absent_propagation_identities_are_rejected() -> TestResult {
    let purged = || copy(101, Some(CopyOutcome::Purged));
    let base = propagation(CopyOperation::Purge, vec![purged()]);
    let withdrawn = CopyFacts {
        retention: held(110),
        ..copy(101, Some(CopyOutcome::Withdrawn))
    };
    let retained = |byte: u8| {
        copy(
            102,
            Some(CopyOutcome::Retained {
                retention: held(byte),
            }),
        )
    };
    let hold = |hold: u8, request: &PropagationRequest| PropagationRequest {
        active_hold: Some(identity(hold)),
        ..request.clone()
    };
    let withdrawal = propagation(CopyOperation::Withdraw, vec![withdrawn]);
    let enforcement = propagation(CopyOperation::EnforceRetention, vec![retained(110)]);
    for control in [&base, &withdrawal, &hold(110, &withdrawal), &enforcement] {
        assert!(matches!(
            decide_propagation(control),
            Ok(PropagationDecision::Complete(_))
        ));
    }
    assert!(matches!(
        decide_propagation(&hold(110, &base)),
        Ok(PropagationDecision::Withhold(_))
    ));

    let cases = [
        (
            PropagationRequest {
                payload_identity: CopyIdentity::from_content(identity(0)),
                ..base.clone()
            },
            Error::MissingIdentity("payload"),
        ),
        (
            PropagationRequest {
                policy_identity: identity(0),
                ..base.clone()
            },
            Error::InvalidPolicy,
        ),
        (hold(0, &base), Error::MissingIdentity("active_hold")),
        (hold(0, &withdrawal), Error::MissingIdentity("active_hold")),
        (
            propagation(CopyOperation::Purge, vec![purged(), copy(0, None)]),
            Error::MissingIdentity("copy"),
        ),
        (
            propagation(
                CopyOperation::Purge,
                vec![purged(), copy(0, Some(CopyOutcome::Purged))],
            ),
            Error::MissingIdentity("copy"),
        ),
        (
            propagation(
                CopyOperation::Withdraw,
                vec![
                    withdrawn,
                    CopyFacts {
                        retention: held(0),
                        ..copy(102, Some(CopyOutcome::Withdrawn))
                    },
                ],
            ),
            Error::MissingIdentity("copy.retention"),
        ),
        (
            propagation(
                CopyOperation::EnforceRetention,
                vec![
                    retained(110),
                    CopyFacts {
                        copy_identity: CopyIdentity::from_content(identity(103)),
                        ..retained(0)
                    },
                ],
            ),
            Error::MissingIdentity("copy.outcome"),
        ),
    ];
    for (invalid, expected) in cases {
        assert_eq!(decide_propagation(&invalid), Err(expected));
    }
    Ok(())
}

/// The plan a propagation decision must carry for one request, given the
/// copies it names as pending and resolved and the hold that applies.
fn plan_of(
    request: &PropagationRequest,
    pending: &[u8],
    resolved: &[u8],
    hold_identity: Option<ContentIdentity>,
) -> PropagationPlan {
    let named = |bytes: &[u8]| {
        bytes
            .iter()
            .map(|byte| CopyRef {
                copy_identity: CopyIdentity::from_content(identity(*byte)),
                role: CopyRole::Backup,
            })
            .collect()
    };
    PropagationPlan {
        payload_identity: request.payload_identity,
        operation: request.operation,
        policy_identity: request.policy_identity,
        pending: named(pending),
        resolved: named(resolved),
        hold_identity,
        is_complete: pending.is_empty(),
    }
}

// A hold an enumerated copy declares, or reports retaining it under, keeps
// that copy regardless of any schedule, so a purge over it is withheld like a
// purge under a request hold, naming the least such hold whatever the copy
// order and wherever it was found; a request hold still names itself, and a
// copy hold never withholds a withdrawal or a retention enforcement.
#[test]
fn a_hold_a_copy_declares_or_reports_withholds_a_purge() -> TestResult {
    let pending = |byte: u8, hold: Option<u8>| CopyFacts {
        retention: hold.map_or(RetentionClass::Scheduled { expires_at: 400 }, held),
        ..copy(byte, None)
    };
    let purged = copy(101, Some(CopyOutcome::Purged));
    let unheld = propagation(CopyOperation::Purge, vec![purged, pending(102, None)]);
    assert_eq!(
        decide_propagation(&unheld),
        Ok(PropagationDecision::Incomplete(Box::new(plan_of(
            &unheld,
            &[102],
            &[101],
            None
        ))))
    );

    let held_copy = propagation(CopyOperation::Purge, vec![purged, pending(102, Some(110))]);
    assert_eq!(
        decide_propagation(&held_copy),
        Ok(PropagationDecision::Withhold(Box::new(plan_of(
            &held_copy,
            &[102],
            &[101],
            Some(identity(110))
        ))))
    );
    let held_purged = propagation(
        CopyOperation::Purge,
        vec![CopyFacts {
            retention: held(110),
            ..purged
        }],
    );
    assert_eq!(
        decide_propagation(&held_purged),
        Ok(PropagationDecision::Withhold(Box::new(plan_of(
            &held_purged,
            &[],
            &[101],
            Some(identity(110))
        ))))
    );
    let reported = |byte: u8, hold: u8| CopyFacts {
        outcome: Some(CopyOutcome::Retained {
            retention: held(hold),
        }),
        ..copy(byte, None)
    };
    let held_outcome = propagation(CopyOperation::Purge, vec![reported(101, 110)]);
    assert_eq!(
        decide_propagation(&held_outcome),
        Ok(PropagationDecision::Withhold(Box::new(plan_of(
            &held_outcome,
            &[101],
            &[],
            Some(identity(110))
        ))))
    );

    for copies in [
        vec![pending(102, Some(111)), pending(103, Some(110))],
        vec![pending(103, Some(110)), pending(102, Some(111))],
        vec![pending(102, Some(111)), reported(103, 110)],
        vec![reported(103, 110), pending(102, Some(111))],
        vec![pending(102, Some(110)), reported(103, 111)],
        vec![reported(103, 111), pending(102, Some(110))],
    ] {
        let two_holds = propagation(CopyOperation::Purge, copies);
        let Ok(PropagationDecision::Withhold(plan)) = decide_propagation(&two_holds) else {
            return Err("every copy hold must withhold the purge");
        };
        assert_eq!(plan.hold_identity, Some(identity(110)));
    }
    let request_hold = PropagationRequest {
        active_hold: Some(identity(112)),
        ..held_copy.clone()
    };
    assert_eq!(
        decide_propagation(&request_hold),
        Ok(PropagationDecision::Withhold(Box::new(plan_of(
            &request_hold,
            &[102],
            &[101],
            Some(identity(112))
        ))))
    );

    let enforcement = propagation(CopyOperation::EnforceRetention, vec![reported(101, 110)]);
    assert_eq!(
        decide_propagation(&enforcement),
        Ok(PropagationDecision::Complete(Box::new(plan_of(
            &enforcement,
            &[],
            &[101],
            None
        ))))
    );
    let withdrawal = propagation(
        CopyOperation::Withdraw,
        vec![CopyFacts {
            retention: held(110),
            ..copy(101, Some(CopyOutcome::Withdrawn))
        }],
    );
    assert_eq!(
        decide_propagation(&withdrawal),
        Ok(PropagationDecision::Complete(Box::new(plan_of(
            &withdrawal,
            &[],
            &[101],
            None
        ))))
    );
    Ok(())
}

// Expiry is exclusive: re-applying retention is observed only for a copy still
// retained at the decision instant, so a copy reported retained under a
// schedule that expires at or before now stays pending; a hold or indefinite
// retention never expires.
#[test]
fn retention_enforcement_needs_a_schedule_that_outlives_now() -> TestResult {
    let retained = |retention: RetentionClass| {
        propagation(
            CopyOperation::EnforceRetention,
            vec![copy(101, Some(CopyOutcome::Retained { retention }))],
        )
    };
    for current in [
        RetentionClass::Scheduled { expires_at: 151 },
        held(110),
        RetentionClass::Indefinite,
    ] {
        let request = retained(current);
        assert_eq!(
            decide_propagation(&request),
            Ok(PropagationDecision::Complete(Box::new(plan_of(
                &request,
                &[],
                &[101],
                None
            ))))
        );
    }
    for expires_at in [150, 100] {
        let request = retained(RetentionClass::Scheduled { expires_at });
        assert_eq!(
            decide_propagation(&request),
            Ok(PropagationDecision::Incomplete(Box::new(plan_of(
                &request,
                &[101],
                &[],
                None
            ))))
        );
    }
    Ok(())
}

// A plan names its pending and resolved copies in canonical copy-identity
// order, so the decision does not depend on the order copies were enumerated.
#[test]
fn propagation_names_copies_in_copy_identity_order() -> TestResult {
    let purged = |byte: u8| copy(byte, Some(CopyOutcome::Purged));
    let enumerated = propagation(
        CopyOperation::Purge,
        vec![purged(101), copy(102, None), copy(103, None), purged(104)],
    );
    let reversed = propagation(
        CopyOperation::Purge,
        vec![purged(104), copy(103, None), copy(102, None), purged(101)],
    );
    for request in [&enumerated, &reversed] {
        assert_eq!(
            decide_propagation(request),
            Ok(PropagationDecision::Incomplete(Box::new(plan_of(
                &enumerated,
                &[102, 103],
                &[101, 104],
                None
            ))))
        );
    }
    Ok(())
}

// Only a purged payload is unavailable; retained bytes remain available.
#[test]
fn payload_availability_tracks_observed_purge_state() {
    assert!(CopyOutcome::Purged.is_payload_unavailable());
    assert!(!CopyOutcome::Retained {
        retention: RetentionClass::Scheduled { expires_at: 400 },
    }
    .is_payload_unavailable());
}

#[test]
fn propagation_reports_every_enumerated_copy_before_completion() -> TestResult {
    let request = PropagationRequest {
        payload_identity: CopyIdentity::from_content(identity(100)),
        policy_identity: identity(40),
        operation: CopyOperation::Purge,
        active_hold: None,
        copies: vec![copy(101, Some(CopyOutcome::Purged)), copy(102, None)],
        is_enumeration_complete: true,
        max_copies: 4,
        current_time: Some(150),
    };
    let decision = decide_propagation(&request).map_err(|_error| "request must validate")?;
    let PropagationDecision::Incomplete(plan) = decision else {
        return Err("an unobserved copy keeps the plan incomplete");
    };
    assert!(!plan.is_complete);
    assert_eq!(plan.pending.len(), 1);
    assert_eq!(plan.resolved.len(), 1);

    let complete = PropagationRequest {
        copies: vec![copy(101, Some(CopyOutcome::Purged))],
        ..request.clone()
    };
    let decision = decide_propagation(&complete).map_err(|_error| "request must validate")?;
    assert!(matches!(decision, PropagationDecision::Complete(_)));

    let retained = PropagationRequest {
        operation: CopyOperation::EnforceRetention,
        copies: vec![copy(
            101,
            Some(CopyOutcome::Retained {
                retention: RetentionClass::Scheduled { expires_at: 400 },
            }),
        )],
        ..request.clone()
    };
    assert!(matches!(
        decide_propagation(&retained).map_err(|_error| "request must validate")?,
        PropagationDecision::Complete(_)
    ));

    let withdrawn = PropagationRequest {
        operation: CopyOperation::Withdraw,
        copies: vec![copy(101, Some(CopyOutcome::Withdrawn))],
        ..request.clone()
    };
    assert!(matches!(
        decide_propagation(&withdrawn).map_err(|_error| "request must validate")?,
        PropagationDecision::Complete(_)
    ));

    let held = PropagationRequest {
        active_hold: Some(identity(110)),
        ..complete
    };
    let decision = decide_propagation(&held).map_err(|_error| "request must validate")?;
    let PropagationDecision::Withhold(plan) = decision else {
        return Err("an active hold must withhold a purge");
    };
    assert_eq!(plan.hold_identity, Some(identity(110)));

    let held_withdrawal = PropagationRequest {
        operation: CopyOperation::Withdraw,
        active_hold: Some(identity(110)),
        copies: vec![copy(101, Some(CopyOutcome::Withdrawn))],
        ..request.clone()
    };
    assert!(matches!(
        decide_propagation(&held_withdrawal).map_err(|_error| "request must validate")?,
        PropagationDecision::Complete(_)
    ));

    let duplicate = PropagationRequest {
        copies: vec![copy(101, None), copy(101, None)],
        ..request.clone()
    };
    assert_eq!(
        decide_propagation(&duplicate),
        Err(Error::DuplicateEntry("copies"))
    );

    let unbounded = PropagationRequest {
        max_copies: 0,
        copies: Vec::new(),
        ..request.clone()
    };
    assert_eq!(decide_propagation(&unbounded), Err(Error::InvalidPolicy));

    let clockless = PropagationRequest {
        current_time: None,
        ..request
    };
    assert_eq!(
        decide_propagation(&clockless),
        Ok(PropagationDecision::Refuse(
            PropagationRefusal::MissingClock
        ))
    );
    Ok(())
}

#[test]
fn empty_enumeration_never_claims_a_complete_purge() -> TestResult {
    let request = PropagationRequest {
        payload_identity: CopyIdentity::from_content(identity(100)),
        policy_identity: identity(40),
        operation: CopyOperation::Purge,
        active_hold: None,
        copies: Vec::new(),
        is_enumeration_complete: true,
        max_copies: 4,
        current_time: Some(150),
    };
    let decision = decide_propagation(&request).map_err(|_error| "request must validate")?;
    let PropagationDecision::Incomplete(plan) = decision else {
        return Err("an enumeration of nothing cannot prove a complete purge");
    };
    assert!(!plan.is_complete);
    assert!(plan.pending.is_empty());
    assert!(plan.resolved.is_empty());
    Ok(())
}

// The copies supplied never prove that no other copy exists: whatever the
// operation, a plan completes only when the enumeration itself was observed
// complete, independently of the copies that happened to be listed.
#[test]
fn a_complete_claim_needs_an_observed_complete_enumeration() -> TestResult {
    for (operation, outcome) in [
        (CopyOperation::Purge, CopyOutcome::Purged),
        (CopyOperation::Withdraw, CopyOutcome::Withdrawn),
        (
            CopyOperation::EnforceRetention,
            CopyOutcome::Retained {
                retention: RetentionClass::Scheduled { expires_at: 400 },
            },
        ),
    ] {
        let complete = propagation(operation, vec![copy(101, Some(outcome))]);
        assert_eq!(
            decide_propagation(&complete),
            Ok(PropagationDecision::Complete(Box::new(plan_of(
                &complete,
                &[],
                &[101],
                None
            ))))
        );
        let partial = PropagationRequest {
            is_enumeration_complete: false,
            ..complete
        };
        assert_eq!(
            decide_propagation(&partial),
            Ok(PropagationDecision::Incomplete(Box::new(PropagationPlan {
                is_complete: false,
                ..plan_of(&partial, &[], &[101], None)
            })))
        );
    }
    Ok(())
}

#[test]
fn unbound_authority_decision_never_authorizes_an_effect() -> TestResult {
    let binding = binding(None, 11, 12, 13);
    let mut restore = restore_request(binding);
    restore.authority = Some(AuthorityFacts {
        decision_identity: identity(0),
        ..authority()
    });
    assert_eq!(
        decide_restore(&restore, observation()).map_err(|_error| "binding must be accepted")?,
        RestoreDecision::Refuse(RestoreRefusal::AuthorityDenied)
    );

    let mut failover = failover_request(binding);
    failover.authority = Some(AuthorityFacts {
        decision_identity: identity(0),
        ..authority()
    });
    assert_eq!(
        decide_failover(&failover, policy()).map_err(|_error| "binding must be accepted")?,
        FailoverDecision::Stop(FailoverStop::AuthorityDenied)
    );
    Ok(())
}

#[test]
fn unbound_reviewed_policy_identity_is_not_a_policy() -> TestResult {
    let mut policy = policy();
    policy.policy_identity = identity(0);
    let mut manifest = manifest(binding(None, 11, 12, 13));
    manifest.policy_identity = identity(0);
    assert_eq!(decide_backup(&manifest, policy), Err(Error::InvalidPolicy));

    // A manifest written under another reviewed policy is not this policy's backup.
    let mut foreign = crate::manifest(binding(None, 11, 12, 13));
    foreign.policy_identity = identity(41);
    assert_eq!(
        decide_backup(&foreign, crate::policy()),
        Err(Error::PolicyMismatch)
    );
    Ok(())
}

// A failover request names the reviewed policy it was made under; a request
// naming another policy, or none, is not this policy's role transition, even
// when a prior transition would otherwise be replayed.
#[test]
fn failover_request_must_bind_the_reviewed_policy() -> TestResult {
    let request = failover_request(binding(None, 11, 12, 13));
    assert!(matches!(
        decide_failover(&request, policy()),
        Ok(FailoverDecision::Transition(_))
    ));
    let replayed = FailoverRequest {
        prior: Some(PriorTransition {
            idempotency_identity: request.idempotency_identity,
            request_identity: request.request_identity,
            active_writer: WriterIdentity::from_content(identity(80)),
        }),
        ..request
    };
    assert!(matches!(
        decide_failover(&replayed, policy()),
        Ok(FailoverDecision::Replay(_))
    ));
    for foreign in [identity(41), identity(0)] {
        for candidate in [request, replayed] {
            let mismatched = FailoverRequest {
                policy_identity: foreign,
                ..candidate
            };
            assert_eq!(
                decide_failover(&mismatched, policy()),
                Err(Error::PolicyMismatch)
            );
        }
    }
    Ok(())
}

// The declared copy bound is inclusive and rejects one more.
#[test]
fn declared_copy_limit_is_inclusive_and_exclusive_by_one() -> TestResult {
    let propagation = |count: u16| PropagationRequest {
        payload_identity: CopyIdentity::from_content(identity(100)),
        policy_identity: identity(40),
        operation: CopyOperation::Purge,
        active_hold: None,
        copies: (0..count)
            .map(|index| {
                copy(
                    u8::try_from(101 + index).unwrap(),
                    Some(CopyOutcome::Purged),
                )
            })
            .collect(),
        is_enumeration_complete: true,
        max_copies: 4,
        current_time: Some(150),
    };

    let decision = decide_propagation(&propagation(4)).map_err(|_error| "request must validate")?;
    let PropagationDecision::Complete(plan) = decision else {
        return Err("four observed copies at the bound must complete");
    };
    assert_eq!(plan.resolved.len(), 4);

    assert_eq!(
        decide_propagation(&propagation(5)),
        Err(Error::LimitExceeded("copies"))
    );
    Ok(())
}

// A reviewed policy needs a positive copy and lag bound, and an authority window
// may not end at or before it starts.
#[test]
fn zero_policy_bounds_and_reversed_authority_windows_are_refused() -> TestResult {
    let binding = binding(None, 11, 12, 13);

    let mut no_copies = policy();
    no_copies.max_copies = 0;
    assert_eq!(
        decide_backup(&manifest(binding), no_copies),
        Err(Error::InvalidPolicy)
    );

    let mut no_lag = policy();
    no_lag.max_lag_epochs = 0;
    assert_eq!(
        decide_backup(&manifest(binding), no_lag),
        Err(Error::InvalidPolicy)
    );

    for run_backward in [
        |authority: &mut AuthorityFacts| authority.valid_until = authority.observed_at,
        |authority: &mut AuthorityFacts| authority.valid_until = authority.observed_at - 1,
    ] {
        let mut restore = restore_request(binding);
        let mut facts = authority();
        run_backward(&mut facts);
        restore.authority = Some(facts);
        assert_eq!(
            decide_restore(&restore, observation()),
            Err(Error::InvalidAuthorityWindow)
        );

        let mut failover = failover_request(binding);
        let mut facts = authority();
        run_backward(&mut facts);
        failover.authority = Some(facts);
        assert_eq!(
            decide_failover(&failover, policy()),
            Err(Error::InvalidAuthorityWindow)
        );
    }
    Ok(())
}

// A clock window that ends before it starts measured no recovery time, so the
// measurement and restore admission both reject it instead of reporting a
// negative duration; a window that ends where it starts measures zero.
#[test]
fn backward_clock_windows_are_refused() -> TestResult {
    let window = |started_at: i64, finished_at: i64| ClockWindow {
        started_at,
        finished_at,
    };
    assert_eq!(
        measure(observation().point, Some(window(160, 160))),
        Ok(Metrics {
            restored_epoch: epoch(1),
            recovery_point_transactions: 3,
            recovery_time_seconds: Some(0),
        })
    );
    assert_eq!(
        measure(observation().point, Some(window(160, 159))),
        Err(Error::InvalidClockWindow)
    );

    let request = restore_request(binding(None, 11, 12, 13));
    let mut instant = observation();
    instant.clock = Some(window(160, 160));
    let RestoreDecision::Publish(plan) =
        decide_restore(&request, instant).map_err(|_error| "binding must be accepted")?
    else {
        return Err("a zero-length window must still publish");
    };
    assert_eq!(plan.metrics.recovery_time_seconds, Some(0));
    let mut backward = observation();
    backward.clock = Some(window(160, 100));
    assert_eq!(
        decide_restore(&request, backward),
        Err(Error::InvalidClockWindow)
    );
    Ok(())
}

// A replayed failover still validates the supplied authority window: a window
// that ends at or before it starts is malformed input, not a replay.
#[test]
fn failover_replay_rejects_a_reversed_authority_window() -> TestResult {
    let request = failover_request(binding(None, 11, 12, 13));
    let replayed = FailoverRequest {
        prior: Some(PriorTransition {
            idempotency_identity: request.idempotency_identity,
            request_identity: request.request_identity,
            active_writer: WriterIdentity::from_content(identity(80)),
        }),
        ..request
    };
    assert!(matches!(
        decide_failover(&replayed, policy()),
        Ok(FailoverDecision::Replay(_))
    ));
    for valid_until in [100, 99] {
        let reversed = FailoverRequest {
            authority: Some(AuthorityFacts {
                valid_until,
                ..authority()
            }),
            ..replayed
        };
        assert_eq!(
            decide_failover(&reversed, policy()),
            Err(Error::InvalidAuthorityWindow)
        );
    }
    Ok(())
}

// Restore rejects repeated complete-state identities before measuring the point.
#[test]
fn restore_rejects_repeated_epoch_binding_identities() {
    let invalid = binding(None, 11, 12, 11);
    assert_eq!(
        decide_restore(&restore_request(invalid), observation()),
        Err(Error::InvalidEpochBinding)
    );
}

// Replica decisions validate their reviewed bounds before evaluating freshness.
#[test]
fn replica_rejects_zero_policy_lag_bound() {
    let binding = binding(None, 11, 12, 13);
    let request = ReplicaRequest {
        replica: replica(binding),
        active_epoch: binding.epoch,
        operation: neural_stream_memory_ir_core::recovery::ReplicaOperation::Read,
        current_time: Some(150),
    };
    let mut invalid_policy = policy();
    invalid_policy.max_lag_epochs = 0;
    assert_eq!(
        decide_replica(&request, invalid_policy),
        Err(Error::InvalidPolicy)
    );
}

// A replica cannot be admitted from a binding that repeats a state identity.
#[test]
fn replica_rejects_repeated_epoch_binding_identities() {
    let invalid = binding(None, 11, 12, 11);
    let request = ReplicaRequest {
        replica: replica(invalid),
        active_epoch: invalid.epoch,
        operation: neural_stream_memory_ir_core::recovery::ReplicaOperation::Read,
        current_time: Some(150),
    };
    assert_eq!(
        decide_replica(&request, policy()),
        Err(Error::InvalidEpochBinding)
    );
}

// Failover decisions validate their reviewed copy bound before planning a role change.
#[test]
fn failover_rejects_zero_policy_copy_bound() {
    let binding = binding(None, 11, 12, 13);
    let request = failover_request(binding);
    let mut invalid_policy = policy();
    invalid_policy.max_copies = 0;
    assert_eq!(
        decide_failover(&request, invalid_policy),
        Err(Error::InvalidPolicy)
    );
}

// Failover cannot promote a replica whose binding repeats a state identity.
#[test]
fn failover_rejects_repeated_epoch_binding_identities() {
    let invalid = binding(None, 11, 12, 11);
    assert_eq!(
        decide_failover(&failover_request(invalid), policy()),
        Err(Error::InvalidEpochBinding)
    );
}
