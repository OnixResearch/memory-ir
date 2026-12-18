//! Frozen operator capabilities, incident requests, records, and thresholds.

/// Reviewed operator identity and role for one action.
const fn operator(
    action: neural_stream_memory_ir_core::operations::Action,
) -> (u8, neural_stream_memory_ir_core::operations::Role) {
    if matches!(
        action,
        neural_stream_memory_ir_core::operations::Action::Rollback
    ) {
        (
            0x41,
            neural_stream_memory_ir_core::operations::Role::ReleaseManager,
        )
    } else if matches!(
        action,
        neural_stream_memory_ir_core::operations::Action::RevokeKey
    ) {
        (
            0x42,
            neural_stream_memory_ir_core::operations::Role::KeyCustodian,
        )
    } else if matches!(
        action,
        neural_stream_memory_ir_core::operations::Action::FenceWriter
            | neural_stream_memory_ir_core::operations::Action::Restore
    ) {
        (
            0x43,
            neural_stream_memory_ir_core::operations::Role::RecoveryOperator,
        )
    } else {
        (
            0x40,
            neural_stream_memory_ir_core::operations::Role::Responder,
        )
    }
}

/// Responder operator byte, reviewed only for first-response actions.
pub(in crate::operations::rehearsal) const RESPONDER_BYTE: u8 = 0x40;

/// Reviewed capabilities: exactly one operator and role per action.
pub(in crate::operations::rehearsal) fn desk() -> super::super::super::drills::Desk {
    let actions = neural_stream_memory_ir_core::operations::ACTIONS;
    debug_assert_eq!(actions.len(), 7);
    super::super::super::drills::Desk {
        capabilities: actions
            .iter()
            .map(|action| {
                let (byte, role) = operator(*action);
                neural_stream_memory_ir_core::operations::Capability {
                    operator: super::super::super::id(byte),
                    role,
                    action: *action,
                }
            })
            .collect(),
        authority_epoch: super::super::super::id(super::EPOCH_BYTE),
    }
}

/// One incident request by the reviewed operator for its action.
pub(in crate::operations::rehearsal) fn request(
    action: neural_stream_memory_ir_core::operations::Action,
    subject: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> neural_stream_memory_ir_core::operations::ActionRequest {
    let (byte, role) = operator(action);
    let label = super::super::super::label(&action);
    let subject_hex = super::super::super::hex(subject);
    neural_stream_memory_ir_core::operations::ActionRequest {
        action,
        subject,
        operator: super::super::super::id(byte),
        role,
        reason: super::Domain("reason").named(&label),
        idempotency: super::Domain("idempotency").named(&format!("{label}/{subject_hex}")),
        authority_epoch: super::super::super::id(super::EPOCH_BYTE),
    }
}

/// The repository writer fenced by the drills.
pub(in crate::operations::rehearsal) const fn writer()
-> neural_stream_memory_ir_core::recovery::WriterIdentity {
    neural_stream_memory_ir_core::recovery::WriterIdentity::from_content(super::super::super::id(
        0x63,
    ))
}

/// Isolated-restore request through the archived recovery contract.
pub(in crate::operations::rehearsal) fn restore_request() -> crate::recovery::RestoreRequest {
    let id = super::super::super::id;
    let request = crate::recovery::RestoreRequest {
        retry: crate::recovery::Retry {
            idempotency_identity: id(0xa5),
            request_identity: id(0xa6),
        },
        restore_identity: neural_stream_memory_ir_core::recovery::RestoreIdentity::from_content(
            id(0x81),
        ),
        backup_identity: neural_stream_memory_ir_core::recovery::BackupIdentity::from_content(id(
            0x21,
        )),
        binding: neural_stream_memory_ir_core::recovery::EpochBinding {
            epoch: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(id(0x31)),
            parent: None,
            content_identity: id(0x11),
            graph_identity: id(0x12),
            history_identity: id(0x13),
        },
        policy_identity: id(0x41),
        authority: Some(neural_stream_memory_ir_core::recovery::AuthorityFacts {
            decision_identity: id(0x51),
            can_transition_role: false,
            can_publish_restore: true,
            observed_at: 2_000,
            valid_until: 9_000,
        }),
        current_time: Some(4_000),
        observation: neural_stream_memory_ir_core::recovery::RestoreObservation {
            point: neural_stream_memory_ir_core::recovery::PointObservation {
                lost_from: neural_stream_memory_ir_core::recovery::EpochPosition {
                    epoch: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
                        id(0x31),
                    ),
                    sequence: 7,
                },
                restored_to: neural_stream_memory_ir_core::recovery::EpochPosition {
                    epoch: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
                        id(0x31),
                    ),
                    sequence: 5,
                },
            },
            clock: Some(neural_stream_memory_ir_core::recovery::ClockWindow {
                started_at: 3_900,
                finished_at: 4_004,
            }),
        },
        adapter_identity: "fake.operations.restore".to_string(),
        fault: None,
    };
    let point = &request.observation.point;
    debug_assert!(point.restored_to.sequence.lt(&point.lost_from.sequence));
    debug_assert!(request.fault.is_none());
    request
}

/// Reviewed export bounds.
pub(in crate::operations::rehearsal) const BOUNDS:
    neural_stream_memory_ir_core::operations::Bounds =
    neural_stream_memory_ir_core::operations::Bounds {
        max_field_count: 8,
        max_record_bytes: 512,
    };

/// One candidate record whose fields have the given sensitivities and sizes.
pub(in crate::operations::rehearsal) fn record(
    signal: neural_stream_memory_ir_core::operations::Signal,
    fields: &[(neural_stream_memory_ir_core::operations::Sensitivity, u32)],
) -> neural_stream_memory_ir_core::operations::Record {
    let label = super::super::super::label(&signal);
    let mut rows = Vec::with_capacity(fields.len());
    for (sensitivity, length_bytes) in fields {
        rows.push(neural_stream_memory_ir_core::operations::Field {
            name: super::Domain("field").named(&format!("{label}/{sensitivity:?}/{length_bytes}")),
            sensitivity: *sensitivity,
            length_bytes: *length_bytes,
        });
    }
    neural_stream_memory_ir_core::operations::Record {
        signal,
        service: neural_stream_memory_ir_core::operations::Service::Signer,
        receipt: super::Domain("receipt").named(&label),
        fields: rows,
    }
}

/// Explicit reviewed indicator thresholds.
pub(in crate::operations::rehearsal) const THRESHOLDS:
    neural_stream_memory_ir_core::operations::Thresholds =
    neural_stream_memory_ir_core::operations::Thresholds {
        min_availability_ppm: 990_000,
        max_latency_ms: 250,
        max_queue_age_ms: 5_000,
        max_repository_lag_ms: 1_000,
        max_backup_age_ms: 3_600_000,
        max_revocation_age_ms: 60_000,
        max_error_count: 0,
        max_recovery_ms: 300_000,
    };
