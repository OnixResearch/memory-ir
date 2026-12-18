//! Backup and replica application flows.
//!
//! The deterministic core decides. This shell issues adapter requests, folds
//! reported observations back into domain facts, and records only observed
//! outcomes. A plan is never reported as an executed effect, and no backup or
//! replica observation grants write or promotion authority.

pub(super) mod effects;
pub(super) mod erasure;

/// Operation label and exact adapter identity that open one receipt header.
pub(super) struct HeaderSpec<'a> {
    /// Operation label: backup, restore, replica, failover, or propagation.
    pub operation: &'static str,
    /// Exact inbound adapter identity retained in the receipt.
    pub adapter_identity: &'a str,
}

/// Observed result of one recovery operation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// Exact prior receipt returned without another adapter call.
    Replay(Box<super::evidence::Receipt>),
    /// New adapter observations recorded in this receipt.
    Observed(Box<super::evidence::Receipt>),
}

/// Sealed receipt of one operation that the receipt adapter failed to record.
///
/// The operation already ran, so every effect the receipt names happened.
/// [`record_unrecorded`] records the receipt without another adapter effect.
#[derive(Debug)]
pub struct Unrecorded {
    /// Retry-coalescing identity the receipt is recorded under.
    idempotency_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Sealed receipt of the operation.
    receipt: Box<super::evidence::Receipt>,
}

impl Unrecorded {
    /// Return the sealed receipt, which names every effect the operation
    /// performed.
    #[must_use]
    pub fn receipt(&self) -> &super::evidence::Receipt {
        &self.receipt
    }
}

/// Exact retry identities shared by every recovery request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Retry {
    /// Retry-coalescing identity for this operation.
    pub idempotency_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Content identity of the complete request.
    pub request_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Complete backup application request.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BackupRequest {
    /// Exact retry identities.
    pub retry: Retry,
    /// Transport-neutral backup facts. Its creation time and integrity
    /// results are ignored: only the backup port observes a completion.
    pub manifest: neural_stream_memory_ir_core::recovery::Manifest,
    /// Reviewed recovery policy.
    pub policy: neural_stream_memory_ir_core::recovery::BackupPolicy,
    /// Exact adapter identity retained in the receipt.
    pub adapter_identity: String,
    /// Injected fault label, when this is a bounded drill.
    pub fault: Option<&'static str>,
}

/// Complete replica application request.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReplicaRequest {
    /// Exact retry identities.
    pub retry: Retry,
    /// Replica the shell reads through its own port.
    pub replica_identity: neural_stream_memory_ir_core::recovery::ReplicaIdentity,
    /// Epoch the active repository reports.
    pub active_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Requested operation.
    pub operation: neural_stream_memory_ir_core::recovery::ReplicaOperation,
    /// Reviewed recovery policy.
    pub policy: neural_stream_memory_ir_core::recovery::BackupPolicy,
    /// Explicit current time. The shell never invents one.
    pub current_time: Option<i64>,
    /// Exact adapter identity retained in the receipt.
    pub adapter_identity: String,
    /// Injected fault label, when this is a bounded drill.
    pub fault: Option<&'static str>,
}

/// Complete retention-propagation application request.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PropagationRequest {
    /// Exact retry identities.
    pub retry: Retry,
    /// Identity of the originating retained payload.
    pub payload_identity: neural_stream_memory_ir_core::recovery::CopyIdentity,
    /// Reviewed policy identity that governs the copies.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Requested operation.
    pub operation: neural_stream_memory_ir_core::recovery::CopyOperation,
    /// Active hold reported by the imposing authority, when one exists.
    pub active_hold: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Maximum enumerated copies admitted by policy.
    pub max_copies: u16,
    /// Explicit current time. The shell never invents one.
    pub current_time: Option<i64>,
    /// Exact adapter identity retained in the receipt.
    pub adapter_identity: String,
    /// Injected fault label, when this is a bounded drill.
    pub fault: Option<&'static str>,
}

/// Evaluate, execute, and record one backup request.
///
/// The request is decided without the creation time and integrity results
/// its manifest may carry, so only a completion the backup port reports is
/// recorded as an observed copy.
pub fn execute_backup<Host>(
    host: &mut Host,
    request: BackupRequest,
) -> Result<Outcome, super::Failure>
where
    Host: super::ports::BackupPort + super::ports::ReceiptPort,
{
    let header = header_of(
        &request.retry,
        HeaderSpec {
            operation: "backup",
            adapter_identity: &request.adapter_identity,
        },
    );
    if let Some(outcome) = prior_outcome(host, &header)? {
        return Ok(outcome);
    }
    let mut receipt = super::evidence::blank(header);
    receipt.fault = request.fault;
    debug_assert!(!receipt.is_observed);
    debug_assert!(!receipt.write_authority_claimed);
    // Only the backup port observes a completion, and `effects::observed_copy`
    // folds in what it reports. A creation time or integrity result in the
    // request was observed by no adapter, so the request is decided without
    // them, and no request records a durable copy that no adapter observed.
    let requested = neural_stream_memory_ir_core::recovery::Manifest {
        created_at: None,
        integrity: None,
        ..request.manifest.clone()
    };
    match neural_stream_memory_ir_core::recovery::decide_backup(&requested, request.policy)? {
        neural_stream_memory_ir_core::recovery::BackupDecision::Refuse(refusal) => {
            receipt.decision = "refuse";
            receipt.refusal = Some(super::labels::backup_refusal_label(refusal));
            super::evidence::binding::bind_manifest(&mut receipt, &requested);
        }
        // Without completion facts the core plans a copy and never decides an
        // observed one, so the adapter is asked either way.
        neural_stream_memory_ir_core::recovery::BackupDecision::Plan(plan)
        | neural_stream_memory_ir_core::recovery::BackupDecision::Observe(plan) => {
            let plan = effects::observed_copy(host, &request, &mut receipt, plan)?;
            super::evidence::binding::bind_backup(&mut receipt, &plan);
        }
    }
    finish(host, request.retry, receipt)
}

/// Evaluate, observe, and record one replica request.
pub fn execute_replica<Host>(
    host: &mut Host,
    request: ReplicaRequest,
) -> Result<Outcome, super::Failure>
where
    Host: super::ports::ReplicaPort + super::ports::ReceiptPort,
{
    let header = header_of(
        &request.retry,
        HeaderSpec {
            operation: "replica",
            adapter_identity: &request.adapter_identity,
        },
    );
    if let Some(outcome) = prior_outcome(host, &header)? {
        return Ok(outcome);
    }
    let mut receipt = super::evidence::blank(header);
    receipt.fault = request.fault;
    debug_assert!(!receipt.write_authority_claimed);
    let replica = host
        .observe_replica(request.replica_identity)
        .map_err(|_failure| super::Failure::PortAdapter)?;
    if replica.replica_identity != request.replica_identity {
        return Err(super::Failure::ObservationMismatch);
    }
    let facts = neural_stream_memory_ir_core::recovery::ReplicaRequest {
        replica,
        active_epoch: request.active_epoch,
        operation: request.operation,
        current_time: request.current_time,
    };
    match neural_stream_memory_ir_core::recovery::decide_replica(&facts, request.policy)? {
        neural_stream_memory_ir_core::recovery::ReplicaDecision::Serve(view) => {
            receipt.status = super::evidence::Status::ReplicaServed;
            receipt.decision = "serve";
            receipt.is_observed = true;
            super::evidence::binding::bind_replica(&mut receipt, view);
            receipt.effects.push(effects::replica_effect(
                view,
                effects::ReplicaStep::served(),
            ));
        }
        neural_stream_memory_ir_core::recovery::ReplicaDecision::DenyWrite(view) => {
            receipt.status = super::evidence::Status::ReplicaWriteDenied;
            receipt.decision = "deny-write";
            receipt.refusal = Some("replica-write-not-authorized");
            super::evidence::binding::bind_replica(&mut receipt, view);
            receipt.effects.push(effects::replica_effect(
                view,
                effects::ReplicaStep::write_denied(),
            ));
        }
        neural_stream_memory_ir_core::recovery::ReplicaDecision::DenyStale(view, reason) => {
            receipt.status = super::evidence::Status::ReplicaStale;
            receipt.decision = "deny-stale";
            receipt.refusal = Some(super::labels::stale_reason_label(reason));
            super::evidence::binding::bind_replica(&mut receipt, view);
            receipt.effects.push(effects::replica_effect(
                view,
                effects::ReplicaStep::not_served(),
            ));
        }
    }
    debug_assert!(!receipt.write_authority_claimed);
    debug_assert!(receipt.effects.len() == 1);
    finish(host, request.retry, receipt)
}

/// Build one receipt header from exact retry identities.
pub(super) fn header_of<'a>(retry: &Retry, spec: HeaderSpec<'a>) -> super::evidence::Header<'a> {
    super::evidence::Header {
        operation: spec.operation,
        request_identity: retry.request_identity,
        idempotency_identity: retry.idempotency_identity,
        adapter_identity: spec.adapter_identity,
    }
}

/// Return the exact prior receipt for this retry identity, when one exists.
pub(super) fn prior_outcome<Host>(
    host: &mut Host,
    header: &super::evidence::Header<'_>,
) -> Result<Option<Outcome>, super::Failure>
where
    Host: super::ports::ReceiptPort,
{
    let prior = host
        .prior_receipt(header.idempotency_identity)
        .map_err(|_failure| super::Failure::ReceiptAdapter)?;
    let Some(receipt) = prior else {
        return Ok(None);
    };
    if receipt.request_blake3 == super::evidence::identity_hex(header.request_identity) {
        return Ok(Some(Outcome::Replay(Box::new(receipt))));
    }
    Err(super::Failure::ConflictingRetry)
}

/// Seal and persist one receipt, returning the observed outcome.
///
/// The operation has already run, so a receipt the adapter fails to record
/// is carried back in [`super::Failure::Unrecorded`] rather than lost.
pub(super) fn finish<Host>(
    host: &mut Host,
    retry: Retry,
    mut receipt: super::evidence::Receipt,
) -> Result<Outcome, super::Failure>
where
    Host: super::ports::ReceiptPort,
{
    super::evidence::seal(&mut receipt)?;
    record(
        host,
        Unrecorded {
            idempotency_identity: retry.idempotency_identity,
            receipt: Box::new(receipt),
        },
    )
}

/// Record the receipt that [`super::Failure::Unrecorded`] carried back,
/// without running its operation or any other adapter effect again.
///
/// When the retry identity already holds exactly this receipt, as after a
/// write that persisted before it failed, the receipt is replayed instead of
/// being recorded twice. When it holds any other receipt, whether another run
/// of the same request recorded it or another request did, nothing is
/// recorded and the receipt comes back in
/// [`super::Failure::ConflictingReceipt`]. When the receipt adapter fails
/// again, the receipt is carried back again.
pub fn record_unrecorded<Host>(
    host: &mut Host,
    unrecorded: Unrecorded,
) -> Result<Outcome, super::Failure>
where
    Host: super::ports::ReceiptPort,
{
    let Ok(prior) = host.prior_receipt(unrecorded.idempotency_identity) else {
        return Err(super::Failure::Unrecorded(unrecorded));
    };
    let Some(prior) = prior else {
        return record(host, unrecorded);
    };
    if prior != *unrecorded.receipt {
        return Err(super::Failure::ConflictingReceipt(unrecorded));
    }
    Ok(Outcome::Replay(unrecorded.receipt))
}

/// Persist one sealed receipt, or carry it back when the adapter fails.
fn record<Host>(host: &mut Host, unrecorded: Unrecorded) -> Result<Outcome, super::Failure>
where
    Host: super::ports::ReceiptPort,
{
    if host.record_receipt(&unrecorded.receipt).is_err() {
        return Err(super::Failure::Unrecorded(unrecorded));
    }
    Ok(Outcome::Observed(unrecorded.receipt))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::materialization::PortFailure;
    use crate::recovery::ports::{
        BackupObservation, BackupPort, CopyEnumeration, CopyPort, ObservationClass, ReceiptPort,
        ReplicaPort,
    };
    use neural_stream_memory_ir_contracts_core::ContentIdentity;
    use neural_stream_memory_ir_core::recovery::{
        BackupIdentity, BackupPolicy, CopyFacts, CopyIdentity, CopyOperation, CopyOutcome,
        CopyRole, EpochBinding, IntegrityFacts, KeyIdentity, LagObservation, Manifest,
        ReplicaFacts, ReplicaIdentity, ReplicaOperation, RetentionClass, WriterIdentity,
    };

    #[derive(Default)]
    struct Host {
        calls: Vec<&'static str>,
        prior: Option<super::super::evidence::Receipt>,
        receipts: Vec<super::super::evidence::Receipt>,
        backup_observation: Option<BackupObservation>,
        replica: Option<ReplicaFacts>,
        copies: Vec<CopyFacts>,
        is_enumeration_complete: bool,
        copy_outcomes: Vec<CopyOutcome>,
        applied: Vec<CopyIdentity>,
        fail_record: bool,
        fail_prior: bool,
        lookups: Vec<ContentIdentity>,
    }

    impl BackupPort for Host {
        fn create_backup(
            &mut self,
            _plan: &neural_stream_memory_ir_core::recovery::BackupPlan,
        ) -> Result<Option<BackupObservation>, PortFailure> {
            self.calls.push("backup");
            Ok(self.backup_observation.clone())
        }
    }

    impl ReplicaPort for Host {
        fn observe_replica(
            &mut self,
            _replica: ReplicaIdentity,
        ) -> Result<ReplicaFacts, PortFailure> {
            self.calls.push("replica");
            self.replica.ok_or(PortFailure::Unavailable)
        }
    }

    impl CopyPort for Host {
        fn enumerate_copies(
            &mut self,
            _payload: CopyIdentity,
        ) -> Result<CopyEnumeration, PortFailure> {
            self.calls.push("enumerate");
            Ok(CopyEnumeration {
                copies: self.copies.clone(),
                is_complete: self.is_enumeration_complete,
            })
        }

        fn apply_copy(
            &mut self,
            _operation: CopyOperation,
            copy: CopyIdentity,
        ) -> Result<CopyOutcome, PortFailure> {
            let index = self.applied.len();
            self.calls.push("apply");
            self.applied.push(copy);
            Ok(self
                .copy_outcomes
                .get(index)
                .copied()
                .unwrap_or(CopyOutcome::Uncertain))
        }
    }

    impl ReceiptPort for Host {
        fn prior_receipt(
            &mut self,
            idempotency: ContentIdentity,
        ) -> Result<Option<super::super::evidence::Receipt>, PortFailure> {
            self.calls.push("prior");
            self.lookups.push(idempotency);
            if self.fail_prior {
                return Err(PortFailure::Unavailable);
            }
            Ok(self.prior.clone())
        }

        fn record_receipt(
            &mut self,
            receipt: &super::super::evidence::Receipt,
        ) -> Result<(), PortFailure> {
            self.calls.push("record");
            if self.fail_record {
                return Err(PortFailure::Unavailable);
            }
            self.receipts.push(receipt.clone());
            Ok(())
        }
    }

    fn identity(byte: u8) -> ContentIdentity {
        ContentIdentity::from_digest([byte; 32])
    }

    fn identity_hex(identity: ContentIdentity) -> String {
        super::super::evidence::identity_hex(identity)
    }

    fn retry(byte: u8) -> Retry {
        Retry {
            idempotency_identity: identity(byte),
            request_identity: identity(byte.wrapping_add(1)),
        }
    }

    fn backup_policy() -> BackupPolicy {
        BackupPolicy {
            policy_identity: identity(7),
            allows_plaintext: false,
            permits_indefinite_retention: true,
            max_copies: 8,
            max_lag_epochs: 2,
        }
    }

    fn binding(epoch: u8) -> EpochBinding {
        EpochBinding {
            epoch: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
                identity(epoch),
            ),
            parent: None,
            content_identity: identity(4),
            graph_identity: identity(5),
            history_identity: identity(6),
        }
    }

    fn manifest() -> Manifest {
        Manifest {
            backup_identity: BackupIdentity::from_content(identity(1)),
            repository_identity: identity(2),
            binding: binding(3),
            policy_identity: identity(7),
            adapter_identity: identity(8),
            key_identity: Some(KeyIdentity::from_content(identity(9))),
            retention: RetentionClass::Scheduled { expires_at: 2_000 },
            created_at: None,
            integrity: None,
        }
    }

    fn backup_request(byte: u8, fault: Option<&'static str>) -> BackupRequest {
        BackupRequest {
            retry: retry(byte),
            manifest: manifest(),
            policy: backup_policy(),
            adapter_identity: "backup-adapter".to_string(),
            fault,
        }
    }

    fn integrity(is_verified: bool) -> IntegrityFacts {
        IntegrityFacts {
            is_content_verified: is_verified,
            is_graph_verified: is_verified,
            is_history_verified: is_verified,
            has_complete_bytes: is_verified,
            artifact_count: 2,
            edge_count: 3,
        }
    }

    fn backup_observation(class: ObservationClass, facts: IntegrityFacts) -> BackupObservation {
        BackupObservation {
            backup_identity: BackupIdentity::from_content(identity(1)),
            adapter_identity: "backup-port".to_string(),
            observation_class: class,
            created_at: 1_000,
            integrity: facts,
            observed_bytes: 8_192,
        }
    }

    fn receipt(outcome: Outcome) -> super::super::evidence::Receipt {
        match outcome {
            Outcome::Observed(receipt) => *receipt,
            other => panic!("expected a new observed outcome, got {other:?}"),
        }
    }

    fn replica_facts(replica_byte: u8, lag: Option<LagObservation>) -> ReplicaFacts {
        ReplicaFacts {
            replica_identity: ReplicaIdentity::from_content(identity(replica_byte)),
            binding: binding(3),
            source_writer: WriterIdentity::from_content(identity(10)),
            lag,
            is_read_only: true,
        }
    }

    fn replica_request(byte: u8, operation: ReplicaOperation) -> ReplicaRequest {
        ReplicaRequest {
            retry: retry(byte),
            replica_identity: ReplicaIdentity::from_content(identity(11)),
            active_epoch: binding(3).epoch,
            operation,
            policy: backup_policy(),
            current_time: Some(1_000),
            adapter_identity: "replica-adapter".to_string(),
            fault: Some("replica-drill"),
        }
    }

    fn copy(byte: u8, role: CopyRole) -> CopyFacts {
        CopyFacts {
            copy_identity: CopyIdentity::from_content(identity(byte)),
            role,
            retention: RetentionClass::Scheduled { expires_at: 8_000 },
            outcome: None,
        }
    }

    fn propagation_request(
        byte: u8,
        current_time: Option<i64>,
        active_hold: Option<ContentIdentity>,
    ) -> PropagationRequest {
        PropagationRequest {
            retry: retry(byte),
            payload_identity: CopyIdentity::from_content(identity(20)),
            policy_identity: identity(7),
            operation: CopyOperation::Purge,
            active_hold,
            max_copies: 8,
            current_time,
            adapter_identity: "copy-adapter".to_string(),
            fault: Some("copy-drill"),
        }
    }

    // A backup policy refusal must retain its exact label and injected fault.
    #[test]
    fn backup_refusal_receipt_records_fault_and_reason() {
        let mut host = Host::default();
        let mut request = backup_request(30, Some("missing-key"));
        request.manifest.key_identity = None;

        let receipt = receipt(execute_backup(&mut host, request).unwrap());

        assert_eq!(receipt.status, super::super::evidence::Status::Refused);
        assert_eq!(receipt.decision, "refuse");
        assert_eq!(receipt.refusal, Some("missing-key-identity"));
        assert_eq!(receipt.fault, Some("missing-key"));
        assert_eq!(host.calls, ["prior", "record"]);
    }

    // An absent adapter observation is only a plan, never a durable copy.
    #[test]
    fn backup_without_observation_records_a_non_effectful_plan() {
        let mut host = Host::default();

        let receipt = receipt(execute_backup(&mut host, backup_request(32, None)).unwrap());

        assert_eq!(receipt.status, super::super::evidence::Status::Planned);
        assert_eq!(receipt.decision, "plan");
        assert!(!receipt.is_observed);
        assert!(!receipt.durable_copy_claimed);
        assert!(receipt.effects.is_empty());
        assert_eq!(host.calls, ["prior", "backup", "record"]);
    }

    // A complete domain observation must bind every observed backup effect.
    #[test]
    fn backup_completion_records_exact_observation_and_effect_before_receipt() {
        let mut host = Host {
            backup_observation: Some(backup_observation(
                ObservationClass::DomainStore,
                integrity(true),
            )),
            ..Host::default()
        };

        let receipt = receipt(execute_backup(&mut host, backup_request(34, None)).unwrap());

        assert_eq!(
            receipt.status,
            super::super::evidence::Status::BackupObserved
        );
        assert_eq!(receipt.decision, "observe");
        assert!(receipt.is_observed);
        assert!(receipt.is_integrity_verified);
        assert_eq!(receipt.observed_bytes, Some(8_192));
        assert!(receipt.durable_copy_claimed);
        let expected_backup = identity_hex(identity(1));
        assert_eq!(
            receipt.backup_blake3.as_deref(),
            Some(expected_backup.as_str())
        );
        assert_eq!(
            receipt.effects,
            [super::super::evidence::Effect {
                class: "backup",
                subject: format!("backup:{}", identity_hex(identity(1))),
                action: "create",
                adapter_identity: Some(identity_hex(identity(8))),
                outcome: "observed",
                is_observed: true,
            }]
        );
        assert_eq!(host.calls, ["prior", "backup", "record"]);
    }

    // Incomplete observed integrity must be refused rather than recorded as a copy.
    #[test]
    fn backup_incomplete_observation_records_unverified_refusal() {
        let mut host = Host {
            backup_observation: Some(backup_observation(
                ObservationClass::DomainObjectStore,
                integrity(false),
            )),
            ..Host::default()
        };

        let receipt = receipt(execute_backup(&mut host, backup_request(36, None)).unwrap());

        assert_eq!(receipt.status, super::super::evidence::Status::Refused);
        assert_eq!(receipt.decision, "refuse");
        assert_eq!(receipt.refusal, Some("unverified-copy"));
        assert!(!receipt.is_observed);
        assert!(!receipt.durable_copy_claimed);
        assert!(receipt.effects.is_empty());
    }

    // An unmapped provider observation must fail at the shell's domain boundary.
    #[test]
    fn backup_provider_observation_returns_infrastructure_type() {
        let mut host = Host {
            backup_observation: Some(backup_observation(
                ObservationClass::ProviderSnapshot,
                integrity(true),
            )),
            ..Host::default()
        };

        assert!(matches!(
            execute_backup(&mut host, backup_request(38, None)),
            Err(super::super::Failure::InfrastructureType)
        ));
        assert!(host.receipts.is_empty());
        assert_eq!(host.calls, ["prior", "backup"]);
    }

    // A backup completion must bind the exact identity admitted by the plan.
    #[test]
    fn backup_identity_mismatch_returns_observation_mismatch() {
        let mut observation = backup_observation(ObservationClass::DomainStore, integrity(true));
        observation.backup_identity = BackupIdentity::from_content(identity(99));
        let mut host = Host {
            backup_observation: Some(observation),
            ..Host::default()
        };

        assert!(matches!(
            execute_backup(&mut host, backup_request(39, None)),
            Err(super::super::Failure::ObservationMismatch)
        ));
        assert!(host.receipts.is_empty());
        assert_eq!(host.calls, ["prior", "backup"]);
    }

    // A creation time or integrity result in the request was observed by no adapter: the
    // adapter is still asked, and without its completion the receipt is a plan that claims no
    // durable copy and binds no creation time, whichever completion fact the request carried.
    #[test]
    fn backup_request_completion_facts_are_not_an_observation() {
        let cases = [
            (Some(1_500), Some(integrity(true))),
            (Some(1_500), None),
            (None, Some(integrity(true))),
        ];
        for (byte, (created_at, facts)) in [64, 66, 68].into_iter().zip(cases) {
            let mut host = Host::default();
            let mut request = backup_request(byte, None);
            request.manifest.created_at = created_at;
            request.manifest.integrity = facts;

            let receipt = receipt(execute_backup(&mut host, request).unwrap());

            let case = format!("{created_at:?} {facts:?}");
            assert_eq!(
                receipt.status,
                super::super::evidence::Status::Planned,
                "{case}"
            );
            assert_eq!(receipt.decision, "plan", "{case}");
            assert!(!receipt.is_observed, "{case}");
            assert!(!receipt.durable_copy_claimed, "{case}");
            assert_eq!(receipt.created_at, None, "{case}");
            assert!(receipt.effects.is_empty(), "{case}");
            assert_eq!(host.calls, ["prior", "backup", "record"], "{case}");
        }
    }

    // An observed completion is decided on the adapter's facts alone: a creation time in the
    // request past the schedule's expiry neither refuses the copy nor replaces the adapter's
    // creation time, and the adapter's byte count is recorded.
    #[test]
    fn backup_completion_is_decided_on_the_adapter_observation_alone() {
        let mut host = Host {
            backup_observation: Some(backup_observation(
                ObservationClass::DomainStore,
                integrity(true),
            )),
            ..Host::default()
        };
        let mut request = backup_request(70, None);
        request.manifest.created_at = Some(2_500);

        let receipt = receipt(execute_backup(&mut host, request).unwrap());

        assert_eq!(
            receipt.status,
            super::super::evidence::Status::BackupObserved
        );
        assert_eq!(receipt.decision, "observe");
        assert!(receipt.durable_copy_claimed);
        assert_eq!(receipt.created_at, Some(1_000));
        assert_eq!(receipt.observed_bytes, Some(8_192));
        assert_eq!(host.calls, ["prior", "backup", "record"]);
    }

    // A refused request binds no creation time it carried, since no adapter observed one.
    #[test]
    fn backup_refusal_binds_no_creation_time_from_the_request() {
        let mut host = Host::default();
        let mut request = backup_request(72, None);
        request.manifest.key_identity = None;
        request.manifest.created_at = Some(1_500);

        let receipt = receipt(execute_backup(&mut host, request).unwrap());

        assert_eq!(receipt.status, super::super::evidence::Status::Refused);
        assert_eq!(receipt.refusal, Some("missing-key-identity"));
        assert_eq!(receipt.created_at, None);
        assert_eq!(host.calls, ["prior", "record"]);
    }

    // A replica read must be bound to its exact epoch and observed effect row.
    #[test]
    fn replica_read_records_served_observation_and_fault() {
        let mut host = Host {
            replica: Some(replica_facts(
                11,
                Some(LagObservation {
                    epochs_behind: 0,
                    observed_at: 900,
                }),
            )),
            ..Host::default()
        };

        let receipt = receipt(
            execute_replica(&mut host, replica_request(40, ReplicaOperation::Read)).unwrap(),
        );

        assert_eq!(
            receipt.status,
            super::super::evidence::Status::ReplicaServed
        );
        assert_eq!(receipt.decision, "serve");
        assert_eq!(receipt.fault, Some("replica-drill"));
        assert!(receipt.is_observed);
        assert_eq!(receipt.refusal, None);
        assert_eq!(
            receipt.effects,
            [super::super::evidence::Effect {
                class: "replica",
                subject: format!("replica:{}", identity_hex(identity(11))),
                action: "read",
                adapter_identity: None,
                outcome: "served",
                is_observed: true,
            }]
        );
        assert_eq!(host.calls, ["prior", "replica", "record"]);
    }

    // A replica transaction is denied and remains explicitly unobserved as a write.
    #[test]
    fn replica_transaction_records_write_denial_without_authority() {
        let mut host = Host {
            replica: Some(replica_facts(
                11,
                Some(LagObservation {
                    epochs_behind: 0,
                    observed_at: 900,
                }),
            )),
            ..Host::default()
        };

        let receipt = receipt(
            execute_replica(
                &mut host,
                replica_request(42, ReplicaOperation::Transaction),
            )
            .unwrap(),
        );

        assert_eq!(
            receipt.status,
            super::super::evidence::Status::ReplicaWriteDenied
        );
        assert_eq!(receipt.decision, "deny-write");
        assert_eq!(receipt.refusal, Some("replica-write-not-authorized"));
        assert!(!receipt.is_observed);
        assert!(!receipt.write_authority_claimed);
        assert_eq!(
            receipt.effects,
            [super::super::evidence::Effect {
                class: "replica",
                subject: format!("replica:{}", identity_hex(identity(11))),
                action: "transaction",
                adapter_identity: None,
                outcome: "denied",
                is_observed: false,
            }]
        );
    }

    // A replica without an observed lag is stale and cannot serve a read.
    #[test]
    fn replica_missing_lag_records_stale_effect_and_reason() {
        let mut host = Host {
            replica: Some(replica_facts(11, None)),
            ..Host::default()
        };

        let receipt = receipt(
            execute_replica(&mut host, replica_request(44, ReplicaOperation::Read)).unwrap(),
        );

        assert_eq!(receipt.status, super::super::evidence::Status::ReplicaStale);
        assert_eq!(receipt.decision, "deny-stale");
        assert_eq!(receipt.refusal, Some("missing-lag-observation"));
        assert!(!receipt.is_observed);
        assert_eq!(
            receipt.effects,
            [super::super::evidence::Effect {
                class: "replica",
                subject: format!("replica:{}", identity_hex(identity(11))),
                action: "read",
                adapter_identity: None,
                outcome: "not-served",
                is_observed: false,
            }]
        );
    }

    // A port result for another replica is an observation mismatch, not a retry conflict.
    #[test]
    fn replica_identity_mismatch_returns_observation_mismatch() {
        let mut host = Host {
            replica: Some(replica_facts(
                99,
                Some(LagObservation {
                    epochs_behind: 0,
                    observed_at: 900,
                }),
            )),
            ..Host::default()
        };

        assert!(matches!(
            execute_replica(&mut host, replica_request(46, ReplicaOperation::Read)),
            Err(super::super::Failure::ObservationMismatch)
        ));
        assert!(host.receipts.is_empty());
        assert_eq!(host.calls, ["prior", "replica"]);
    }

    // Exact retry identities replay the saved receipt without repeating effects.
    #[test]
    fn replica_exact_retry_replays_without_reobserving() {
        let mut host = Host {
            replica: Some(replica_facts(
                11,
                Some(LagObservation {
                    epochs_behind: 0,
                    observed_at: 900,
                }),
            )),
            ..Host::default()
        };
        let request = replica_request(48, ReplicaOperation::Read);
        let prior = receipt(execute_replica(&mut host, request.clone()).unwrap());
        host.prior = Some(prior.clone());
        host.calls.clear();

        let replay = execute_replica(&mut host, request).unwrap();

        assert_eq!(replay, Outcome::Replay(Box::new(prior)));
        assert_eq!(host.calls, ["prior"]);
        assert_eq!(host.receipts.len(), 1);
    }

    // An exact backup retry replays its receipt without recreating or recording.
    #[test]
    fn backup_exact_retry_replays_without_creating_copy() {
        let mut host = Host::default();
        let request = backup_request(47, None);
        let prior = receipt(execute_backup(&mut host, request.clone()).unwrap());
        host.prior = Some(prior.clone());
        host.calls.clear();

        let replay = execute_backup(&mut host, request).unwrap();

        assert_eq!(replay, Outcome::Replay(Box::new(prior)));
        assert_eq!(host.calls, ["prior"]);
        assert_eq!(host.receipts.len(), 1);
    }

    // Reusing an idempotency identity for another request is a closed retry conflict.
    #[test]
    fn changed_request_with_same_retry_identity_is_conflicting_retry() {
        let mut host = Host {
            replica: Some(replica_facts(
                11,
                Some(LagObservation {
                    epochs_behind: 0,
                    observed_at: 900,
                }),
            )),
            ..Host::default()
        };
        let request = replica_request(50, ReplicaOperation::Read);
        let prior = receipt(execute_replica(&mut host, request.clone()).unwrap());
        host.prior = Some(prior);
        let mut conflicting = request;
        conflicting.retry.request_identity = identity(77);
        host.calls.clear();

        assert!(matches!(
            execute_replica(&mut host, conflicting),
            Err(super::super::Failure::ConflictingRetry)
        ));
        assert_eq!(host.calls, ["prior"]);
    }

    /// Run one backup whose receipt write fails, and return the carried receipt with the host's
    /// call log cleared and receipt writes working again.
    fn unrecorded_backup(host: &mut Host, byte: u8) -> Unrecorded {
        host.fail_record = true;
        let Err(super::super::Failure::Unrecorded(unrecorded)) =
            execute_backup(host, backup_request(byte, None))
        else {
            panic!("a failed receipt write must carry the sealed receipt back");
        };
        host.fail_record = false;
        host.calls.clear();
        host.lookups.clear();
        unrecorded
    }

    // A receipt write that fails after the adapter observed a copy carries back the complete
    // sealed receipt a recorded run returns, so the copy keeps its record.
    #[test]
    fn failed_receipt_write_carries_the_sealed_receipt_back() {
        let observed = Some(backup_observation(
            ObservationClass::DomainStore,
            integrity(true),
        ));
        let mut control = Host {
            backup_observation: observed.clone(),
            ..Host::default()
        };
        let expected = receipt(execute_backup(&mut control, backup_request(52, None)).unwrap());
        let mut host = Host {
            backup_observation: observed,
            fail_record: true,
            ..Host::default()
        };

        let Err(super::super::Failure::Unrecorded(unrecorded)) =
            execute_backup(&mut host, backup_request(52, None))
        else {
            panic!("a failed receipt write must carry the sealed receipt back");
        };

        assert_eq!(
            expected.status,
            super::super::evidence::Status::BackupObserved
        );
        assert_eq!(unrecorded.receipt(), &expected);
        assert!(host.receipts.is_empty());
        assert_eq!(host.calls, ["prior", "backup", "record"]);
    }

    // The carried receipt is recorded under its own retry identity with no adapter effect.
    #[test]
    fn record_unrecorded_records_the_carried_receipt_without_an_effect() {
        let mut host = Host {
            backup_observation: Some(backup_observation(
                ObservationClass::DomainStore,
                integrity(true),
            )),
            ..Host::default()
        };
        let unrecorded = unrecorded_backup(&mut host, 53);
        let carried = unrecorded.receipt().clone();

        let outcome = record_unrecorded(&mut host, unrecorded).unwrap();

        assert_eq!(outcome, Outcome::Observed(Box::new(carried.clone())));
        assert_eq!(host.receipts, [carried]);
        assert_eq!(host.lookups, [identity(53)]);
        assert_eq!(host.calls, ["prior", "record"]);
    }

    // A receipt write that fails again carries the same receipt back again.
    #[test]
    fn record_unrecorded_carries_the_receipt_back_when_recording_fails_again() {
        let mut host = Host::default();
        let unrecorded = unrecorded_backup(&mut host, 55);
        let carried = unrecorded.receipt().clone();
        host.fail_record = true;

        let Err(super::super::Failure::Unrecorded(again)) =
            record_unrecorded(&mut host, unrecorded)
        else {
            panic!("a receipt that failed to record again must be carried back again");
        };

        assert_eq!(again.receipt(), &carried);
        assert!(host.receipts.is_empty());
        assert_eq!(host.calls, ["prior", "record"]);
    }

    // A failed prior-receipt lookup carries the receipt back without writing it.
    #[test]
    fn record_unrecorded_carries_the_receipt_back_when_the_lookup_fails() {
        let mut host = Host::default();
        let unrecorded = unrecorded_backup(&mut host, 57);
        let carried = unrecorded.receipt().clone();
        host.fail_prior = true;

        let Err(super::super::Failure::Unrecorded(again)) =
            record_unrecorded(&mut host, unrecorded)
        else {
            panic!("a failed lookup must carry the receipt back");
        };

        assert_eq!(again.receipt(), &carried);
        assert!(host.receipts.is_empty());
        assert_eq!(host.calls, ["prior"]);
    }

    // A receipt that an earlier failing write still persisted is replayed, not written twice.
    #[test]
    fn record_unrecorded_replays_a_receipt_an_earlier_write_persisted() {
        let mut host = Host::default();
        let unrecorded = unrecorded_backup(&mut host, 59);
        let carried = unrecorded.receipt().clone();
        host.prior = Some(carried.clone());

        let outcome = record_unrecorded(&mut host, unrecorded).unwrap();

        assert_eq!(outcome, Outcome::Replay(Box::new(carried)));
        assert!(host.receipts.is_empty());
        assert_eq!(host.calls, ["prior"]);
    }

    // Another receipt of the same request, recorded by a second run before the carried one, is
    // never replayed in its place: the carried receipt comes back unrecorded.
    #[test]
    fn record_unrecorded_refuses_another_receipt_of_the_same_request() {
        let mut host = Host::default();
        let unrecorded = unrecorded_backup(&mut host, 63);
        let carried = unrecorded.receipt().clone();
        let mut other = carried.clone();
        other.status = super::super::evidence::Status::Refused;
        other.decision = "refuse";
        assert_eq!(other.request_blake3, carried.request_blake3);
        host.prior = Some(other);

        let Err(super::super::Failure::ConflictingReceipt(handed)) =
            record_unrecorded(&mut host, unrecorded)
        else {
            panic!("another receipt of the same request must refuse and hand the receipt back");
        };

        assert_eq!(handed.receipt(), &carried);
        assert!(host.receipts.is_empty());
        assert_eq!(host.calls, ["prior"]);
    }

    // A receipt of another request under the same retry identity refuses the carried receipt
    // and hands it back unrecorded.
    #[test]
    fn record_unrecorded_refuses_a_receipt_of_another_request() {
        let mut host = Host::default();
        let unrecorded = unrecorded_backup(&mut host, 61);
        let carried = unrecorded.receipt().clone();
        let mut other = carried.clone();
        other.request_blake3 = identity_hex(identity(77));
        host.prior = Some(other);

        let Err(super::super::Failure::ConflictingReceipt(handed)) =
            record_unrecorded(&mut host, unrecorded)
        else {
            panic!("a receipt of another request must refuse and hand the receipt back");
        };

        assert_eq!(handed.receipt(), &carried);
        assert!(host.receipts.is_empty());
        assert_eq!(host.calls, ["prior"]);
    }

    // A refusal caused by a missing clock must retain its decision and reason.
    #[test]
    fn propagation_missing_clock_records_refusal_without_applying_copies() {
        let mut host = Host {
            copies: vec![copy(21, CopyRole::Backup)],
            is_enumeration_complete: true,
            ..Host::default()
        };

        let receipt = receipt(
            super::erasure::execute_propagation(&mut host, propagation_request(54, None, None))
                .unwrap(),
        );

        assert_eq!(receipt.status, super::super::evidence::Status::Refused);
        assert_eq!(receipt.decision, "refuse");
        assert_eq!(receipt.refusal, Some("missing-clock"));
        assert_eq!(receipt.fault, Some("copy-drill"));
        assert_eq!(receipt.copies_in_scope, 1);
        assert!(host.applied.is_empty());
        assert_eq!(host.calls, ["prior", "enumerate", "record"]);
    }

    // A hold a copy reports while refusing its purge is seen only after the copy operations, yet
    // it withholds the purge as a hold known up front does: same status, decision and refusal,
    // the hold bound, the held copy pending, and every applied operation still recorded.
    #[test]
    fn propagation_hold_reported_by_a_copy_records_withheld_status_and_refusal() {
        let first = copy(24, CopyRole::Backup);
        let second = copy(25, CopyRole::Replica);
        let hold = identity(26);
        let mut host = Host {
            copies: vec![first, second],
            copy_outcomes: vec![
                CopyOutcome::Purged,
                CopyOutcome::Retained {
                    retention: RetentionClass::Held {
                        hold_identity: hold,
                    },
                },
            ],
            ..Host::default()
        };

        let receipt = receipt(
            super::erasure::execute_propagation(
                &mut host,
                propagation_request(62, Some(500), None),
            )
            .unwrap(),
        );

        assert_eq!(
            receipt.status,
            super::super::evidence::Status::CopiesWithheld
        );
        assert_eq!(receipt.decision, "withhold");
        assert_eq!(receipt.refusal, Some("hold-retains-copies"));
        assert!(!receipt.is_observed);
        let expected_hold = identity_hex(hold);
        assert_eq!(receipt.hold_blake3.as_deref(), Some(expected_hold.as_str()));
        assert_eq!(receipt.copies_in_scope, 2);
        assert_eq!(
            receipt.pending_copies,
            [format!("replica:{}", identity_hex(identity(25)))]
        );
        assert_eq!(
            receipt.effects,
            [
                super::super::evidence::Effect {
                    class: "copy",
                    subject: format!("backup:{}", identity_hex(identity(24))),
                    action: "purge",
                    adapter_identity: Some("copy-adapter".to_string()),
                    outcome: "purged",
                    is_observed: true,
                },
                super::super::evidence::Effect {
                    class: "copy",
                    subject: format!("replica:{}", identity_hex(identity(25))),
                    action: "purge",
                    adapter_identity: Some("copy-adapter".to_string()),
                    outcome: "retained",
                    is_observed: true,
                },
            ]
        );
        assert_eq!(host.applied, [first.copy_identity, second.copy_identity]);
        assert_eq!(
            host.calls,
            ["prior", "enumerate", "apply", "apply", "record"]
        );
    }

    // A copy reporting a hold with the all-zero absent identity observed no outcome, so it stays
    // pending as uncertain, and the purge already applied to another copy keeps its receipt.
    #[test]
    fn propagation_absent_hold_outcome_stays_uncertain_and_keeps_the_receipt() {
        let first = copy(24, CopyRole::Backup);
        let second = copy(25, CopyRole::Replica);
        let mut host = Host {
            copies: vec![first, second],
            is_enumeration_complete: true,
            copy_outcomes: vec![
                CopyOutcome::Purged,
                CopyOutcome::Retained {
                    retention: RetentionClass::Held {
                        hold_identity: identity(0),
                    },
                },
            ],
            ..Host::default()
        };

        let receipt = receipt(
            super::erasure::execute_propagation(
                &mut host,
                propagation_request(63, Some(500), None),
            )
            .unwrap(),
        );

        assert_eq!(
            receipt.status,
            super::super::evidence::Status::CopiesIncomplete
        );
        assert_eq!(receipt.decision, "incomplete");
        assert_eq!(receipt.refusal, None);
        assert!(!receipt.is_observed);
        assert_eq!(receipt.hold_blake3, None);
        assert_eq!(receipt.copies_in_scope, 2);
        assert_eq!(
            receipt.pending_copies,
            [format!("replica:{}", identity_hex(identity(25)))]
        );
        assert_eq!(
            receipt.effects,
            [
                super::super::evidence::Effect {
                    class: "copy",
                    subject: format!("backup:{}", identity_hex(identity(24))),
                    action: "purge",
                    adapter_identity: Some("copy-adapter".to_string()),
                    outcome: "purged",
                    is_observed: true,
                },
                super::super::evidence::Effect {
                    class: "copy",
                    subject: format!("replica:{}", identity_hex(identity(25))),
                    action: "purge",
                    adapter_identity: Some("copy-adapter".to_string()),
                    outcome: "uncertain",
                    is_observed: false,
                },
            ]
        );
        assert_eq!(host.applied, [first.copy_identity, second.copy_identity]);
        assert_eq!(
            host.calls,
            ["prior", "enumerate", "apply", "apply", "record"]
        );
        assert_eq!(host.receipts, [receipt]);
    }

    // An active hold withholds a purge and never dispatches a copy operation.
    #[test]
    fn propagation_hold_records_withheld_status_and_pending_copy() {
        let mut host = Host {
            copies: vec![copy(22, CopyRole::Replica)],
            is_enumeration_complete: true,
            ..Host::default()
        };
        let hold = identity(23);

        let receipt = receipt(
            super::erasure::execute_propagation(
                &mut host,
                propagation_request(56, Some(500), Some(hold)),
            )
            .unwrap(),
        );

        assert_eq!(
            receipt.status,
            super::super::evidence::Status::CopiesWithheld
        );
        assert_eq!(receipt.decision, "withhold");
        assert_eq!(receipt.refusal, Some("hold-retains-copies"));
        let expected_hold = identity_hex(hold);
        assert_eq!(receipt.hold_blake3.as_deref(), Some(expected_hold.as_str()));
        assert_eq!(receipt.copies_in_scope, 1);
        assert_eq!(
            receipt.pending_copies,
            [format!("replica:{}", identity_hex(identity(22)))]
        );
        assert!(receipt.effects.is_empty());
        assert!(host.applied.is_empty());
        assert_eq!(host.calls, ["prior", "enumerate", "record"]);
    }

    // Every enumerated copy must be applied and folded in copy-identity order, whatever the
    // port's order, before the receipt completes.
    #[test]
    fn propagation_purges_and_records_each_effect_in_copy_identity_order() {
        let first = copy(24, CopyRole::Backup);
        let second = copy(25, CopyRole::Replica);
        let mut host = Host {
            copies: vec![second, first],
            is_enumeration_complete: true,
            copy_outcomes: vec![CopyOutcome::Purged, CopyOutcome::Purged],
            ..Host::default()
        };

        let receipt = receipt(
            super::erasure::execute_propagation(
                &mut host,
                propagation_request(58, Some(500), None),
            )
            .unwrap(),
        );

        assert_eq!(
            receipt.status,
            super::super::evidence::Status::CopiesComplete
        );
        assert_eq!(receipt.decision, "complete");
        assert!(receipt.is_observed);
        assert_eq!(receipt.copies_in_scope, 2);
        assert!(receipt.pending_copies.is_empty());
        assert_eq!(
            receipt.effects,
            [
                super::super::evidence::Effect {
                    class: "copy",
                    subject: format!("backup:{}", identity_hex(identity(24))),
                    action: "purge",
                    adapter_identity: Some("copy-adapter".to_string()),
                    outcome: "purged",
                    is_observed: true,
                },
                super::super::evidence::Effect {
                    class: "copy",
                    subject: format!("replica:{}", identity_hex(identity(25))),
                    action: "purge",
                    adapter_identity: Some("copy-adapter".to_string()),
                    outcome: "purged",
                    is_observed: true,
                },
            ]
        );
        assert_eq!(host.applied, [first.copy_identity, second.copy_identity]);
        assert_eq!(
            host.calls,
            ["prior", "enumerate", "apply", "apply", "record"]
        );
    }

    // Copies the port listed never prove no other copy exists: without an observed complete
    // enumeration every listed copy is still purged, but the receipt never claims completion.
    #[test]
    fn propagation_without_a_complete_enumeration_stays_incomplete() {
        let only = copy(24, CopyRole::Backup);
        let mut host = Host {
            copies: vec![only],
            copy_outcomes: vec![CopyOutcome::Purged],
            ..Host::default()
        };

        let receipt = receipt(
            super::erasure::execute_propagation(
                &mut host,
                propagation_request(60, Some(500), None),
            )
            .unwrap(),
        );

        assert_eq!(
            receipt.status,
            super::super::evidence::Status::CopiesIncomplete
        );
        assert_eq!(receipt.decision, "incomplete");
        assert!(!receipt.is_observed);
        assert_eq!(receipt.copies_in_scope, 1);
        assert!(receipt.pending_copies.is_empty());
        assert_eq!(
            receipt.effects,
            [super::super::evidence::Effect {
                class: "copy",
                subject: format!("backup:{}", identity_hex(identity(24))),
                action: "purge",
                adapter_identity: Some("copy-adapter".to_string()),
                outcome: "purged",
                is_observed: true,
            }]
        );
        assert_eq!(host.applied, [only.copy_identity]);
        assert_eq!(host.calls, ["prior", "enumerate", "apply", "record"]);
    }

    // An enumeration observes no outcome, so a copy it reports with one is refused before any
    // copy operation, whichever copy carries it and whatever the outcome, and nothing is
    // recorded. The same copies enumerated without an outcome are purged and recorded.
    #[test]
    fn propagation_refuses_an_enumeration_that_reports_an_outcome() {
        let outcomes = [
            CopyOutcome::Purged,
            CopyOutcome::Withdrawn,
            CopyOutcome::Retained {
                retention: RetentionClass::Scheduled { expires_at: 8_000 },
            },
            CopyOutcome::Failed,
            CopyOutcome::Uncertain,
        ];
        for outcome in outcomes {
            for carrier in [0, 1] {
                let mut copies = vec![copy(24, CopyRole::Backup), copy(25, CopyRole::Replica)];
                copies[carrier].outcome = Some(outcome);
                let mut host = Host {
                    copies,
                    is_enumeration_complete: true,
                    copy_outcomes: vec![CopyOutcome::Purged, CopyOutcome::Purged],
                    ..Host::default()
                };

                let result = super::erasure::execute_propagation(
                    &mut host,
                    propagation_request(64, Some(500), None),
                );

                let case = format!("{outcome:?} on copy {carrier}");
                assert!(
                    matches!(result, Err(super::super::Failure::ObservationMismatch)),
                    "{case}: {result:?}"
                );
                assert!(host.applied.is_empty(), "{case}");
                assert!(host.receipts.is_empty(), "{case}");
                assert_eq!(host.calls, ["prior", "enumerate"], "{case}");
            }
        }

        let mut host = Host {
            copies: vec![copy(24, CopyRole::Backup), copy(25, CopyRole::Replica)],
            is_enumeration_complete: true,
            copy_outcomes: vec![CopyOutcome::Purged, CopyOutcome::Purged],
            ..Host::default()
        };
        let receipt = receipt(
            super::erasure::execute_propagation(
                &mut host,
                propagation_request(64, Some(500), None),
            )
            .unwrap(),
        );
        assert_eq!(
            receipt.status,
            super::super::evidence::Status::CopiesComplete
        );
        assert_eq!(host.applied.len(), 2);
        assert_eq!(host.receipts, [receipt]);
    }
}
