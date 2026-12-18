//! Retries never repeat a recovery effect or lose its record.
//!
//! A receipt write that fails after an effect carries the sealed receipt back
//! to be recorded, a request the core rejects is rejected before any effect,
//! an observation of another replica than the one selected for promotion
//! fails before any fence, a failover that replays its retained prior
//! transition fences nothing, a staged copy naming an absent hold is refused
//! with a receipt, and a publication that fails after staging is recorded as
//! stopped. The host below wraps the campaign harness. It fails the next
//! receipt write once, can fault the next publication, can report observing
//! another replica than the one requested, counts every effect, and can keep
//! the state those effects leave behind: a replica that reads back writable
//! once promoted, purged copies that leave the enumeration, and the epoch the
//! active pointer names.

use super::adapter::{Config, Harness};
use super::sample;
use crate::materialization::PortFailure;
use crate::recovery::{Failure, Outcome, Receipt, Status, Unrecorded};
use neural_stream_memory_ir_core::recovery as domain;
use neural_stream_memory_ir_store_core::store::EpochIdentity;

/// One fault of the next active-pointer publication.
#[derive(Clone, Copy, Debug)]
enum PublicationFault {
    /// The port fails before the active pointer moves.
    BeforeEffect,
    /// The active pointer moves, then the port fails.
    AfterEffect,
    /// The port reports another epoch than the one requested.
    WrongEpoch,
}

/// Campaign harness that fails the next receipt write once and counts effects.
struct Host {
    inner: Harness,
    /// Whether the next receipt write fails.
    fail_next_record: bool,
    /// Fault of the next publication, when one is injected.
    publication_fault: Option<PublicationFault>,
    /// Whether effects leave state behind.
    is_stateful: bool,
    /// Whether a transition promoted the planned replica.
    is_promoted: bool,
    /// Replica the replica port reports observing in place of the requested
    /// one, when set.
    observed_replica: Option<domain::ReplicaIdentity>,
    /// Copies a purge removed.
    purged: Vec<domain::CopyIdentity>,
    /// Epoch the active pointer names, as publications left it.
    active: Option<EpochIdentity>,
    backups: u32,
    stages: u32,
    fences: u32,
    transitions: u32,
    publications: u32,
    copy_operations: u32,
    records: u32,
}

impl Host {
    /// A harness whose next receipt write fails.
    fn new(config: Config) -> Self {
        Self {
            inner: Harness::new(config),
            fail_next_record: true,
            publication_fault: None,
            is_stateful: false,
            is_promoted: false,
            observed_replica: None,
            purged: Vec::new(),
            active: None,
            backups: 0,
            stages: 0,
            fences: 0,
            transitions: 0,
            publications: 0,
            copy_operations: 0,
            records: 0,
        }
    }

    /// A harness whose receipt writes all succeed.
    fn recording(config: Config) -> Self {
        Self {
            fail_next_record: false,
            ..Self::new(config)
        }
    }

    /// Keep the state each effect leaves behind.
    fn stateful(self) -> Self {
        Self {
            is_stateful: true,
            ..self
        }
    }
}

impl crate::recovery::BackupPort for Host {
    fn create_backup(
        &mut self,
        plan: &domain::BackupPlan,
    ) -> Result<Option<crate::recovery::BackupObservation>, PortFailure> {
        self.backups += 1;
        crate::recovery::BackupPort::create_backup(&mut self.inner, plan)
    }
}

impl crate::recovery::RestorePort for Host {
    fn stage_restore(
        &mut self,
        request: &crate::recovery::RestoreStageRequest,
    ) -> Result<crate::recovery::StagingObservation, PortFailure> {
        self.stages += 1;
        crate::recovery::RestorePort::stage_restore(&mut self.inner, request)
    }
}

impl crate::commit::ActivePointerPort for Host {
    fn publish_active(
        &mut self,
        request: neural_stream_memory_ir_store_core::store::PublicationRequest,
    ) -> Result<crate::commit::PointerObservation, crate::commit::ExecutionFailure> {
        self.publications += 1;
        let fault = self.publication_fault.take();
        if matches!(fault, Some(PublicationFault::BeforeEffect)) {
            return Err(crate::commit::ExecutionFailure::PublicationAdapter);
        }
        self.active = Some(request.epoch);
        if matches!(fault, Some(PublicationFault::AfterEffect)) {
            return Err(crate::commit::ExecutionFailure::PublicationAdapter);
        }
        let mut observed =
            crate::commit::ActivePointerPort::publish_active(&mut self.inner, request)?;
        if matches!(fault, Some(PublicationFault::WrongEpoch)) {
            observed.epoch = EpochIdentity::from_content(sample::identity(0x35));
        }
        Ok(observed)
    }
}

impl crate::recovery::ReplicaPort for Host {
    fn observe_replica(
        &mut self,
        replica: domain::ReplicaIdentity,
    ) -> Result<domain::ReplicaFacts, PortFailure> {
        if self.is_stateful && self.is_promoted {
            return Ok(sample::observation::replica_facts(
                sample::Replica::Writable,
            ));
        }
        let mut facts = crate::recovery::ReplicaPort::observe_replica(&mut self.inner, replica)?;
        if let Some(other) = self.observed_replica {
            facts.replica_identity = other;
        }
        Ok(facts)
    }
}

impl crate::recovery::FencingPort for Host {
    fn fence_writer(
        &mut self,
        writer: domain::WriterIdentity,
    ) -> Result<crate::recovery::FencingObservation, PortFailure> {
        self.fences += 1;
        crate::recovery::FencingPort::fence_writer(&mut self.inner, writer)
    }
}

impl crate::recovery::FailoverPort for Host {
    fn transition_role(
        &mut self,
        plan: &domain::FailoverPlan,
    ) -> Result<crate::recovery::RoleObservation, PortFailure> {
        self.transitions += 1;
        let observed = crate::recovery::FailoverPort::transition_role(&mut self.inner, plan)?;
        self.is_promoted = observed.is_transitioned && observed.active_writer == plan.active_writer;
        Ok(observed)
    }
}

impl crate::recovery::CopyPort for Host {
    fn enumerate_copies(
        &mut self,
        payload: domain::CopyIdentity,
    ) -> Result<crate::recovery::CopyEnumeration, PortFailure> {
        let mut enumeration =
            crate::recovery::CopyPort::enumerate_copies(&mut self.inner, payload)?;
        if self.is_stateful {
            enumeration
                .copies
                .retain(|copy| !self.purged.contains(&copy.copy_identity));
        }
        Ok(enumeration)
    }

    fn apply_copy(
        &mut self,
        operation: domain::CopyOperation,
        copy: domain::CopyIdentity,
    ) -> Result<domain::CopyOutcome, PortFailure> {
        self.copy_operations += 1;
        let outcome = crate::recovery::CopyPort::apply_copy(&mut self.inner, operation, copy)?;
        if outcome == domain::CopyOutcome::Purged {
            self.purged.push(copy);
        }
        Ok(outcome)
    }
}

impl crate::recovery::ReceiptPort for Host {
    fn prior_receipt(
        &mut self,
        idempotency: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<Option<Receipt>, PortFailure> {
        crate::recovery::ReceiptPort::prior_receipt(&mut self.inner, idempotency)
    }

    fn record_receipt(&mut self, receipt: &Receipt) -> Result<(), PortFailure> {
        if self.fail_next_record {
            self.fail_next_record = false;
            return Err(PortFailure::Unavailable);
        }
        self.records += 1;
        crate::recovery::ReceiptPort::record_receipt(&mut self.inner, receipt)
    }
}

/// Return the receipt a failed receipt write carried back.
fn carried(result: Result<Outcome, Failure>) -> Unrecorded {
    let Err(Failure::Unrecorded(unrecorded)) = result else {
        panic!("a failed receipt write must carry the sealed receipt back");
    };
    unrecorded
}

/// Record a carried receipt and return it with the outcome of recording it.
fn record(host: &mut Host, unrecorded: Unrecorded) -> (Receipt, Outcome) {
    let receipt = unrecorded.receipt().clone();
    let outcome = crate::recovery::record_unrecorded(host, unrecorded)
        .expect("the carried receipt must be recorded");
    (receipt, outcome)
}

fn propagation_config() -> Config {
    Config::passed()
        .with_copy(
            sample::copy(0xe1, domain::CopyRole::Backup),
            sample::CopyBehaviour::Honours,
        )
        .with_copy(
            sample::copy(0xe2, domain::CopyRole::Replica),
            sample::CopyBehaviour::Honours,
        )
}

fn backup_request() -> crate::recovery::BackupRequest {
    sample::requests::backup_request(
        sample::requests::manifest(Some(sample::key()), sample::schedule()),
        sample::policy(),
        0xb2,
    )
}

fn restore_request() -> crate::recovery::RestoreRequest {
    sample::requests::restore_request(
        Some(sample::authority_publish()),
        Some(sample::now()),
        Some(sample::window()),
    )
}

fn failover_request(retry_byte: u8) -> crate::recovery::FailoverRequest {
    sample::requests::failover_request(Some(sample::authority_transition()), retry_byte)
}

fn purge_request() -> crate::recovery::PropagationRequest {
    sample::requests::propagation_request(
        domain::CopyOperation::Purge,
        None,
        Some(sample::now()),
        0xe0,
    )
}

// Without a receipt failure each flow records once, and an exact retry replays that receipt
// with no further effect.
#[test]
fn recorded_operations_replay_without_another_effect() {
    let mut host = Host::recording(propagation_config());

    let backup = crate::recovery::execute_backup(&mut host, backup_request()).unwrap();
    let restore = crate::recovery::execute_restore(&mut host, restore_request()).unwrap();
    let failover = crate::recovery::execute_failover(&mut host, failover_request(0xf1)).unwrap();
    let purge = crate::recovery::execute_propagation(&mut host, purge_request()).unwrap();
    let replays = [
        crate::recovery::execute_backup(&mut host, backup_request()).unwrap(),
        crate::recovery::execute_restore(&mut host, restore_request()).unwrap(),
        crate::recovery::execute_failover(&mut host, failover_request(0xf1)).unwrap(),
        crate::recovery::execute_propagation(&mut host, purge_request()).unwrap(),
    ];

    let observed = [backup, restore, failover, purge].map(|outcome| match outcome {
        Outcome::Observed(receipt) => Outcome::Replay(receipt),
        replay @ Outcome::Replay(_) => panic!("a first run must be observed, got {replay:?}"),
    });
    assert_eq!(replays, observed);
    assert_eq!(
        (
            host.backups,
            host.publications,
            host.fences,
            host.transitions,
            host.copy_operations,
            host.records
        ),
        (1, 1, 1, 1, 2, 4)
    );
}

// A backup whose receipt write fails is recorded from the carried receipt: the copy is made
// once, and an exact retry replays the recorded receipt.
#[test]
fn backup_receipt_failure_records_the_carried_receipt_without_a_second_copy() {
    let mut host = Host::new(Config::passed());

    let unrecorded = carried(crate::recovery::execute_backup(&mut host, backup_request()));
    let (receipt, outcome) = record(&mut host, unrecorded);
    let replay = crate::recovery::execute_backup(&mut host, backup_request()).unwrap();

    assert_eq!(receipt.status, Status::BackupObserved);
    assert_eq!(outcome, Outcome::Observed(Box::new(receipt.clone())));
    assert_eq!(replay, Outcome::Replay(Box::new(receipt)));
    assert_eq!((host.backups, host.records), (1, 1));
}

// A published restore whose receipt write fails is recorded from the carried receipt. An epoch
// another writer published since stays active: the restore is never published over it again.
#[test]
fn restore_receipt_failure_records_the_carried_receipt_without_republishing() {
    let mut host = Host::new(Config::passed());
    let restored = restore_request().binding.epoch;
    let newer = EpochIdentity::from_content(sample::identity(0x34));

    let unrecorded = carried(crate::recovery::execute_restore(
        &mut host,
        restore_request(),
    ));
    let active_after_restore = host.active;
    host.active = Some(newer);
    let (receipt, outcome) = record(&mut host, unrecorded);
    let replay = crate::recovery::execute_restore(&mut host, restore_request()).unwrap();

    assert_eq!(receipt.status, Status::RestorePublished);
    assert_eq!(active_after_restore, Some(restored));
    assert_eq!(outcome, Outcome::Observed(Box::new(receipt.clone())));
    assert_eq!(replay, Outcome::Replay(Box::new(receipt)));
    assert_eq!(host.active, Some(newer));
    assert_eq!((host.publications, host.records), (1, 1));
}

// A failover whose receipt write fails is recorded from the carried receipt: the prior writer
// is fenced and the replica promoted once.
#[test]
fn failover_receipt_failure_records_the_carried_receipt_without_a_second_transition() {
    let mut host = Host::new(Config::passed());

    let unrecorded = carried(crate::recovery::execute_failover(
        &mut host,
        failover_request(0xf1),
    ));
    let (receipt, outcome) = record(&mut host, unrecorded);
    let replay = crate::recovery::execute_failover(&mut host, failover_request(0xf1)).unwrap();

    assert_eq!(receipt.status, Status::FailedOver);
    assert_eq!(outcome, Outcome::Observed(Box::new(receipt.clone())));
    assert_eq!(replay, Outcome::Replay(Box::new(receipt)));
    assert_eq!((host.fences, host.transitions, host.records), (1, 1, 1));
}

// Once promoted, the replica reads back writable, so running the failover again would stop it
// as not admitted and record that no writer became active. The carried receipt keeps the
// observed transition.
#[test]
fn promoted_replica_keeps_its_observed_transition_after_a_receipt_failure() {
    let mut host = Host::new(Config::passed()).stateful();

    let unrecorded = carried(crate::recovery::execute_failover(
        &mut host,
        failover_request(0xf2),
    ));
    let (receipt, outcome) = record(&mut host, unrecorded);
    let replay = crate::recovery::execute_failover(&mut host, failover_request(0xf2)).unwrap();

    assert!(host.is_promoted);
    assert_eq!(
        (receipt.status, receipt.decision, receipt.refusal),
        (Status::FailedOver, "transition", None)
    );
    assert_eq!(outcome, Outcome::Observed(Box::new(receipt.clone())));
    assert_eq!(replay, Outcome::Replay(Box::new(receipt)));
    assert_eq!((host.fences, host.transitions, host.records), (1, 1, 1));
}

// Purged copies leave the enumeration, so running the purge again would find no copy and
// record the erasure incomplete. The carried receipt keeps the observed complete purge.
#[test]
fn purged_copies_keep_their_complete_receipt_after_a_receipt_failure() {
    let mut host = Host::new(propagation_config()).stateful();

    let unrecorded = carried(crate::recovery::execute_propagation(
        &mut host,
        purge_request(),
    ));
    let (receipt, outcome) = record(&mut host, unrecorded);
    let replay = crate::recovery::execute_propagation(&mut host, purge_request()).unwrap();

    assert_eq!(host.purged.len(), 2);
    assert_eq!(
        (receipt.status, receipt.copies_in_scope),
        (Status::CopiesComplete, 2)
    );
    assert_eq!(outcome, Outcome::Observed(Box::new(receipt.clone())));
    assert_eq!(replay, Outcome::Replay(Box::new(receipt)));
    assert_eq!((host.copy_operations, host.records), (2, 1));
}

// A failover the core rejects as invalid is rejected before the prior writer is fenced, so no
// attempt leaves a fence that no receipt records. A policy stop still fences first.
#[test]
fn rejected_failover_fences_nothing() {
    let mut mismatched = failover_request(0xf4);
    mismatched.policy_identity = sample::identity(0x42);
    let authority = sample::authority_transition();
    let mut backward = failover_request(0xf5);
    backward.authority = Some(domain::AuthorityFacts {
        valid_until: authority.observed_at,
        ..authority
    });
    let mut conflicting = failover_request(0xf6);
    conflicting.prior = Some(domain::PriorTransition {
        idempotency_identity:
            neural_stream_memory_ir_store_core::store::IdempotencyIdentity::from_content(
                conflicting.retry.idempotency_identity,
            ),
        request_identity: sample::identity(0x99),
        active_writer: domain::WriterIdentity::from_content(sample::identity(0x61)),
    });
    let mut absent = failover_request(0xf7);
    absent.prior_writer = domain::WriterIdentity::from_content(sample::identity(0));
    let mut unbounded = failover_request(0xf8);
    unbounded.policy.max_copies = 0;
    let cases = [
        (mismatched, domain::Error::PolicyMismatch),
        (backward, domain::Error::InvalidAuthorityWindow),
        (conflicting, domain::Error::TransitionIdentityConflict),
        (absent, domain::Error::MissingIdentity("prior_writer")),
        (unbounded, domain::Error::InvalidPolicy),
    ];
    for (request, expected) in cases {
        let mut host = Host::recording(Config::passed());
        for _attempt in 0..2 {
            let result = crate::recovery::execute_failover(&mut host, request.clone());
            assert!(
                matches!(result, Err(Failure::Domain(error)) if error == expected),
                "{expected:?}: {result:?}"
            );
        }
        assert_eq!(
            (host.fences, host.transitions, host.records),
            (0, 0, 0),
            "{expected:?}"
        );
    }

    let mut host = Host::recording(Config::passed());
    let stale = sample::requests::failover_request(Some(sample::expired_authority()), 0xf9);
    let Outcome::Observed(receipt) = crate::recovery::execute_failover(&mut host, stale).unwrap()
    else {
        panic!("a stale authority must record a new stop");
    };
    assert_eq!(
        (receipt.status, receipt.refusal),
        (Status::FailoverStopped, Some("authority-stale"))
    );
    assert_eq!((host.fences, host.transitions, host.records), (1, 0, 1));
}

// The core admits and promotes the replica the observation names, so an observation of another
// replica than the one the request selected fails before the prior writer is fenced, whether
// the decision would promote that replica or stop it (0x63 is the prior writer itself), and a
// retry fails the same way. An observation of the selected replica still fails over.
#[test]
fn observation_of_another_replica_fails_before_fencing() {
    for other in [0x66, 0x63] {
        let mut host = Host::recording(Config::passed());
        host.observed_replica = Some(domain::ReplicaIdentity::from_content(sample::identity(
            other,
        )));
        for _attempt in 0..2 {
            let result = crate::recovery::execute_failover(&mut host, failover_request(0xf3));
            assert!(
                matches!(result, Err(Failure::ObservationMismatch)),
                "{other:#x}: {result:?}"
            );
        }
        assert_eq!(
            (host.fences, host.transitions, host.records),
            (0, 0, 0),
            "{other:#x}"
        );
    }

    let mut host = Host::recording(Config::passed());
    let Outcome::Observed(receipt) =
        crate::recovery::execute_failover(&mut host, failover_request(0xf3)).unwrap()
    else {
        panic!("an observation of the selected replica must record a new transition");
    };
    assert_eq!(
        (receipt.status, receipt.decision),
        (Status::FailedOver, "transition")
    );
    assert_eq!((host.fences, host.transitions, host.records), (1, 1, 1));
}

// A failover naming a retained prior transition with its own retry identities replays it, and
// a replay repeats no effect: the prior writer is not fenced again, whether the fencing port
// would observe it fenced, still writing, or fail. A prior transition under another retry
// identity is no replay, so that failover is fenced and transitioned as usual.
#[test]
fn replayed_prior_transition_fences_nothing() {
    let prior = |idempotency, request| domain::PriorTransition {
        idempotency_identity:
            neural_stream_memory_ir_store_core::store::IdempotencyIdentity::from_content(
                idempotency,
            ),
        request_identity: request,
        active_writer: domain::WriterIdentity::from_content(sample::identity(0x61)),
    };
    for fencing in [
        sample::Fencing::Fenced,
        sample::Fencing::StillWriting,
        sample::Fencing::Unobserved,
    ] {
        let mut host = Host::recording(Config {
            fencing,
            ..Config::passed()
        });
        let mut request = failover_request(0xfa);
        request.prior = Some(prior(
            request.retry.idempotency_identity,
            request.retry.request_identity,
        ));

        let Outcome::Observed(receipt) =
            crate::recovery::execute_failover(&mut host, request).unwrap()
        else {
            panic!("{fencing:?}: a replayed prior transition must record a new receipt");
        };

        assert_eq!(
            (receipt.status, receipt.decision, receipt.refusal),
            (Status::FailedOver, "replay", None),
            "{fencing:?}"
        );
        assert_eq!(
            (
                receipt.fenced_writer_blake3.as_deref(),
                receipt.fencing_blake3.as_deref()
            ),
            (None, None),
            "{fencing:?}"
        );
        assert_eq!(
            (host.fences, host.transitions, host.records),
            (0, 0, 1),
            "{fencing:?}"
        );
    }

    let mut host = Host::recording(Config::passed());
    let mut request = failover_request(0xfb);
    request.prior = Some(prior(sample::identity(0xfc), sample::identity(0xfd)));
    let Outcome::Observed(receipt) = crate::recovery::execute_failover(&mut host, request).unwrap()
    else {
        panic!("a prior transition under another retry identity must not replay");
    };
    assert_eq!(
        (receipt.status, receipt.decision),
        (Status::FailedOver, "transition")
    );
    assert_eq!((host.fences, host.transitions, host.records), (1, 1, 1));
}

// A restore the core rejects on its own facts, or whose recovery point or clock window cannot
// be measured, is rejected before staging, so no attempt stages a copy that no receipt
// records. A policy refusal still stages first.
#[test]
fn rejected_restore_stages_nothing() {
    let mut absent_restore = restore_request();
    absent_restore.restore_identity = domain::RestoreIdentity::from_content(sample::identity(0));
    let mut absent_backup = restore_request();
    absent_backup.backup_identity = domain::BackupIdentity::from_content(sample::identity(0));
    let mut self_parent = restore_request();
    self_parent.binding.parent = Some(self_parent.binding.epoch);
    let mut unreviewed = restore_request();
    unreviewed.policy_identity = sample::identity(0);
    let authority = sample::authority_publish();
    let mut backward = restore_request();
    backward.authority = Some(domain::AuthorityFacts {
        valid_until: authority.observed_at,
        ..authority
    });
    let mut unmeasured = restore_request();
    unmeasured.observation.point.restored_to.sequence =
        unmeasured.observation.point.lost_from.sequence + 1;
    let mut backward_clock = restore_request();
    backward_clock.observation.clock = Some(domain::ClockWindow {
        started_at: 4_004,
        finished_at: 3_900,
    });
    let cases = [
        (absent_restore, domain::Error::MissingIdentity("restore")),
        (absent_backup, domain::Error::MissingIdentity("backup")),
        (self_parent, domain::Error::InvalidEpochBinding),
        (unreviewed, domain::Error::InvalidPolicy),
        (backward, domain::Error::InvalidAuthorityWindow),
        (unmeasured, domain::Error::InvalidPointObservation),
        (backward_clock, domain::Error::InvalidClockWindow),
    ];
    for (request, expected) in cases {
        let mut host = Host::recording(Config::passed());
        for _attempt in 0..2 {
            let result = crate::recovery::execute_restore(&mut host, request.clone());
            assert!(
                matches!(result, Err(Failure::Domain(error)) if error == expected),
                "{expected:?}: {result:?}"
            );
        }
        assert_eq!(
            (host.stages, host.publications, host.records),
            (0, 0, 0),
            "{expected:?}"
        );
    }

    let mut host = Host::recording(Config::passed());
    let stale = sample::requests::restore_request(
        Some(sample::expired_authority()),
        Some(sample::now()),
        Some(sample::window()),
    );
    let Outcome::Observed(receipt) = crate::recovery::execute_restore(&mut host, stale).unwrap()
    else {
        panic!("a stale authority must record a new refusal");
    };
    assert_eq!(
        (receipt.status, receipt.refusal),
        (Status::Refused, Some("authority-expired"))
    );
    assert_eq!((host.stages, host.publications, host.records), (1, 0, 1));
}

// A publication whose port fails after staging is recorded as a stopped publication beside the
// staged effect, whether or not the pointer moved first, so an exact retry replays that receipt
// and never publishes the restored epoch over one published since. A publication observed at
// another epoch is still a mismatch with no receipt.
#[test]
fn failed_publication_is_recorded_stopped_and_replayed() {
    let restored = restore_request().binding.epoch;
    let newer = EpochIdentity::from_content(sample::identity(0x34));
    for (fault, moved) in [
        (PublicationFault::BeforeEffect, None),
        (PublicationFault::AfterEffect, Some(restored)),
    ] {
        let mut host = Host::recording(Config::passed());
        host.publication_fault = Some(fault);

        let Outcome::Observed(receipt) =
            crate::recovery::execute_restore(&mut host, restore_request()).unwrap()
        else {
            panic!("{fault:?}: a failed publication must record a new receipt");
        };
        assert_eq!(host.active, moved, "{fault:?}");
        host.active = Some(newer);
        let replay = crate::recovery::execute_restore(&mut host, restore_request()).unwrap();

        assert_eq!(
            (receipt.status, receipt.decision, receipt.refusal),
            (
                Status::PublicationStopped,
                "stage",
                Some("publication-unobserved")
            ),
            "{fault:?}"
        );
        assert!(!receipt.is_observed, "{fault:?}");
        let expected_epoch = crate::recovery::evidence::identity_hex(restored.content_identity());
        assert_eq!(
            receipt.publication_epoch_blake3.as_deref(),
            Some(expected_epoch.as_str()),
            "{fault:?}"
        );
        assert_eq!(receipt.publication_phase, None, "{fault:?}");
        assert_eq!(
            receipt
                .effects
                .iter()
                .map(|effect| (effect.action, effect.outcome, effect.is_observed))
                .collect::<Vec<_>>(),
            [("stage", "staged", true)],
            "{fault:?}"
        );
        assert_eq!(replay, Outcome::Replay(receipt), "{fault:?}");
        assert_eq!(
            (host.stages, host.publications, host.records),
            (1, 1, 1),
            "{fault:?}"
        );
        assert_eq!(host.active, Some(newer), "{fault:?}");
    }

    let mut host = Host::recording(Config::passed());
    host.publication_fault = Some(PublicationFault::WrongEpoch);
    let result = crate::recovery::execute_restore(&mut host, restore_request());
    assert!(
        matches!(result, Err(Failure::ObservationMismatch)),
        "{result:?}"
    );
    assert_eq!((host.stages, host.publications, host.records), (1, 1, 0));
}

// A complete staging whose staged copy reports a hold with the all-zero identity names no hold:
// it is refused with a receipt after staging, so an exact retry replays the refusal and stages
// nothing more. A staged copy held under a real hold is still decided and published.
#[test]
fn absent_staged_hold_is_refused_once_after_staging() {
    let held = |hold_identity| domain::StagedRestore {
        retention: domain::RetentionClass::Held { hold_identity },
        ..super::adapter::staged_facts()
    };
    let mut host = Host::recording(Config {
        staged: Some(held(sample::identity(0))),
        ..Config::passed()
    });

    let Outcome::Observed(receipt) =
        crate::recovery::execute_restore(&mut host, restore_request()).unwrap()
    else {
        panic!("an absent staged hold must record a new refusal");
    };
    let replay = crate::recovery::execute_restore(&mut host, restore_request()).unwrap();

    assert_eq!(
        (receipt.status, receipt.decision, receipt.refusal),
        (Status::Refused, "refuse", Some("staged-hold-absent"))
    );
    let restore = crate::recovery::evidence::identity_hex(
        restore_request().restore_identity.content_identity(),
    );
    assert_eq!(receipt.restore_blake3.as_deref(), Some(restore.as_str()));
    assert_eq!(
        (receipt.retention, receipt.is_staging_isolated),
        (Some("held"), Some(true))
    );
    assert!(receipt.effects.is_empty());
    assert_eq!(replay, Outcome::Replay(receipt));
    assert_eq!((host.stages, host.publications, host.records), (1, 0, 1));

    let mut host = Host::recording(Config {
        staged: Some(held(sample::identity(0x73))),
        ..Config::passed()
    });
    let Outcome::Observed(receipt) =
        crate::recovery::execute_restore(&mut host, restore_request()).unwrap()
    else {
        panic!("a staged copy under a real hold must record a new receipt");
    };
    assert_eq!(
        (receipt.status, receipt.refusal),
        (Status::RestorePublished, None)
    );
    assert_eq!((host.stages, host.publications, host.records), (1, 1, 1));
}
