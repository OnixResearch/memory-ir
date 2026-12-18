//! Request builders and manifest facts for the bounded campaign.
//!
//! Each builder states one drill's exact facts. Injected faults and authority
//! observations are supplied by the caller, never discovered or invented here.

/// One backup application request over the supplied manifest.
pub(in crate::recovery::fixture) fn backup_request(
    manifest: neural_stream_memory_ir_core::recovery::Manifest,
    policy: neural_stream_memory_ir_core::recovery::BackupPolicy,
    retry_byte: u8,
) -> crate::recovery::BackupRequest {
    crate::recovery::BackupRequest {
        retry: super::retry(retry_byte),
        manifest,
        policy,
        adapter_identity: "fixture.backup".to_string(),
        fault: None,
    }
}

/// One replica application request for the supplied operation.
pub(in crate::recovery::fixture) fn replica_request(
    operation: neural_stream_memory_ir_core::recovery::ReplicaOperation,
    retry_byte: u8,
) -> crate::recovery::ReplicaRequest {
    crate::recovery::ReplicaRequest {
        retry: super::retry(retry_byte),
        replica_identity: neural_stream_memory_ir_core::recovery::ReplicaIdentity::from_content(
            super::identity(0x61),
        ),
        active_epoch: super::active_epoch(),
        operation,
        policy: super::policy(),
        current_time: Some(super::now()),
        adapter_identity: "fixture.replica".to_string(),
        fault: None,
    }
}

/// One failover application request with the supplied authority observation.
pub(in crate::recovery::fixture) fn failover_request(
    authority: Option<neural_stream_memory_ir_core::recovery::AuthorityFacts>,
    retry_byte: u8,
) -> crate::recovery::FailoverRequest {
    crate::recovery::FailoverRequest {
        retry: super::retry(retry_byte),
        prior_writer: super::prior_writer(),
        replica_identity: neural_stream_memory_ir_core::recovery::ReplicaIdentity::from_content(
            super::identity(0x61),
        ),
        active_epoch: super::active_epoch(),
        policy_identity: super::identity(0x41),
        policy: super::policy(),
        authority,
        prior: None,
        current_time: Some(super::now()),
        adapter_identity: "fixture.failover".to_string(),
        fault: None,
    }
}

/// One propagation application request for the supplied operation.
pub(in crate::recovery::fixture) fn propagation_request(
    operation: neural_stream_memory_ir_core::recovery::CopyOperation,
    active_hold: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    current_time: Option<i64>,
    retry_byte: u8,
) -> crate::recovery::PropagationRequest {
    crate::recovery::PropagationRequest {
        retry: super::retry(retry_byte),
        payload_identity: super::payload(),
        policy_identity: super::identity(0x41),
        operation,
        active_hold,
        max_copies: 8,
        current_time,
        adapter_identity: "fixture.copies".to_string(),
        fault: None,
    }
}

/// One isolated-restore application request.
pub(in crate::recovery::fixture) fn restore_request(
    authority: Option<neural_stream_memory_ir_core::recovery::AuthorityFacts>,
    current_time: Option<i64>,
    clock: Option<neural_stream_memory_ir_core::recovery::ClockWindow>,
) -> crate::recovery::RestoreRequest {
    crate::recovery::RestoreRequest {
        retry: super::retry(0xa1),
        restore_identity: neural_stream_memory_ir_core::recovery::RestoreIdentity::from_content(
            super::identity(0x81),
        ),
        backup_identity: neural_stream_memory_ir_core::recovery::BackupIdentity::from_content(
            super::identity(0x21),
        ),
        binding: super::binding(super::ACTIVE_EPOCH_BYTE),
        policy_identity: super::identity(0x41),
        authority,
        current_time,
        observation: neural_stream_memory_ir_core::recovery::RestoreObservation {
            point: super::point(),
            clock,
        },
        adapter_identity: "fixture.restore".to_string(),
        fault: None,
    }
}
/// One backup manifest with the requested key and retention class.
///
/// It carries no creation time and no integrity result: only the backup
/// adapter observes those.
pub(in crate::recovery::fixture) fn manifest(
    key: Option<neural_stream_memory_ir_core::recovery::KeyIdentity>,
    retention: neural_stream_memory_ir_core::recovery::RetentionClass,
) -> neural_stream_memory_ir_core::recovery::Manifest {
    neural_stream_memory_ir_core::recovery::Manifest {
        backup_identity: neural_stream_memory_ir_core::recovery::BackupIdentity::from_content(
            super::identity(0x21),
        ),
        repository_identity: super::identity(0x22),
        binding: super::binding(super::BACKUP_EPOCH_BYTE),
        policy_identity: super::identity(0x41),
        adapter_identity: super::identity(0x23),
        key_identity: key,
        retention,
        created_at: None,
        integrity: None,
    }
}
