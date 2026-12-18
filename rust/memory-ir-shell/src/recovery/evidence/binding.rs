//! Receipt bindings for observed and refused recovery facts.
//!
//! Each binding copies exact identities, bounded measurements, and observed
//! observations into an already opened receipt. A binding never invents a
//! fact, never claims a durable copy, and never grants authority.

pub(in crate::recovery) fn bind_backup(
    receipt: &mut super::Receipt,
    plan: &neural_stream_memory_ir_core::recovery::BackupPlan,
) {
    receipt.backup_blake3 = Some(super::identity_hex(plan.backup_identity.content_identity()));
    receipt.repository_blake3 = Some(super::identity_hex(plan.repository_identity));
    receipt.epoch_blake3 = Some(super::identity_hex(plan.binding.epoch.content_identity()));
    receipt.content_blake3 = Some(super::identity_hex(plan.binding.content_identity));
    receipt.graph_blake3 = Some(super::identity_hex(plan.binding.graph_identity));
    receipt.history_blake3 = Some(super::identity_hex(plan.binding.history_identity));
    receipt.policy_blake3 = Some(super::identity_hex(plan.policy_identity));
    receipt.key_blake3 = Some(super::identity_hex(plan.key_identity.content_identity()));
    bind_retention(receipt, plan.retention);
    receipt.created_at = plan.created_at;
}

/// Bind one manifest that policy refused, so the receipt still names its epoch.
pub(in crate::recovery) fn bind_manifest(
    receipt: &mut super::Receipt,
    manifest: &neural_stream_memory_ir_core::recovery::Manifest,
) {
    receipt.backup_blake3 = Some(super::identity_hex(
        manifest.backup_identity.content_identity(),
    ));
    receipt.repository_blake3 = Some(super::identity_hex(manifest.repository_identity));
    receipt.epoch_blake3 = Some(super::identity_hex(
        manifest.binding.epoch.content_identity(),
    ));
    receipt.content_blake3 = Some(super::identity_hex(manifest.binding.content_identity));
    receipt.graph_blake3 = Some(super::identity_hex(manifest.binding.graph_identity));
    receipt.history_blake3 = Some(super::identity_hex(manifest.binding.history_identity));
    receipt.policy_blake3 = Some(super::identity_hex(manifest.policy_identity));
    receipt.key_blake3 = manifest
        .key_identity
        .map(|key| super::identity_hex(key.content_identity()));
    bind_retention(receipt, manifest.retention);
    receipt.created_at = manifest.created_at;
    debug_assert!(receipt.refusal.is_some());
}

/// Bind one reviewed retention class: its label, the hold identity of a held
/// class, and the exclusive expiry of a scheduled one.
fn bind_retention(
    receipt: &mut super::Receipt,
    retention: neural_stream_memory_ir_core::recovery::RetentionClass,
) {
    receipt.retention = Some(super::super::labels::retention_label(retention));
    match retention {
        neural_stream_memory_ir_core::recovery::RetentionClass::Scheduled { expires_at } => {
            receipt.retention_expires_at = Some(expires_at);
        }
        neural_stream_memory_ir_core::recovery::RetentionClass::Held { hold_identity } => {
            receipt.hold_blake3 = Some(super::identity_hex(hold_identity));
        }
        neural_stream_memory_ir_core::recovery::RetentionClass::Indefinite => {}
    }
}

/// Bind the retention hold that withheld a propagation.
pub(in crate::recovery) fn bind_hold(
    receipt: &mut super::Receipt,
    hold: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
) {
    receipt.hold_blake3 = hold.map(super::identity_hex);
}

/// Bind the authority observation a request supplied: its decision identity
/// and the window it was observed valid for. A request without one binds
/// nothing.
pub(in crate::recovery) fn bind_authority(
    receipt: &mut super::Receipt,
    authority: Option<neural_stream_memory_ir_core::recovery::AuthorityFacts>,
) {
    let Some(authority) = authority else {
        return;
    };
    receipt.authority_blake3 = Some(super::identity_hex(authority.decision_identity));
    receipt.authority_observed_at = Some(authority.observed_at);
    receipt.authority_valid_until = Some(authority.valid_until);
}

/// Bind the facts of one restore request that policy refused.
pub(in crate::recovery) fn bind_restore_request(
    receipt: &mut super::Receipt,
    request: &super::super::staging::RestoreRequest,
    staged: &neural_stream_memory_ir_core::recovery::StagedRestore,
) -> Result<(), super::super::Failure> {
    receipt.restore_blake3 = Some(super::identity_hex(
        request.restore_identity.content_identity(),
    ));
    receipt.backup_blake3 = Some(super::identity_hex(
        request.backup_identity.content_identity(),
    ));
    receipt.epoch_blake3 = Some(super::identity_hex(
        request.binding.epoch.content_identity(),
    ));
    receipt.content_blake3 = Some(super::identity_hex(request.binding.content_identity));
    receipt.graph_blake3 = Some(super::identity_hex(request.binding.graph_identity));
    receipt.history_blake3 = Some(super::identity_hex(request.binding.history_identity));
    receipt.policy_blake3 = Some(super::identity_hex(request.policy_identity));
    receipt.is_staging_isolated = Some(staged.is_isolated);
    bind_retention(receipt, staged.retention);
    bind_metrics(
        receipt,
        neural_stream_memory_ir_core::recovery::measure(
            request.observation.point,
            request.observation.clock,
        )?,
    );
    debug_assert!(receipt.restore_blake3.is_some());
    Ok(())
}

/// Bind one replica identity before its observation is decided.
pub(in crate::recovery) fn bind_replica_identity(
    receipt: &mut super::Receipt,
    replica: neural_stream_memory_ir_core::recovery::ReplicaIdentity,
) {
    receipt.replica_blake3 = Some(super::identity_hex(replica.content_identity()));
}

/// Bind one observed fencing result, when the adapter reported one.
pub(in crate::recovery) fn bind_fencing(
    receipt: &mut super::Receipt,
    writer: neural_stream_memory_ir_core::recovery::WriterIdentity,
    fencing: Option<neural_stream_memory_ir_core::recovery::FencingObservation>,
) {
    receipt.fenced_writer_blake3 = Some(super::identity_hex(writer.content_identity()));
    receipt.fencing_blake3 =
        fencing.map(|observed| super::identity_hex(observed.fencing_identity.content_identity()));
    debug_assert!(receipt.fenced_writer_blake3.is_some());
}

/// Bind one admitted restore plan into an opened receipt.
pub(in crate::recovery) fn bind_restore(
    receipt: &mut super::Receipt,
    plan: &neural_stream_memory_ir_core::recovery::RestorePlan,
    staged: &neural_stream_memory_ir_core::recovery::StagedRestore,
) {
    receipt.restore_blake3 = Some(super::identity_hex(
        plan.restore_identity.content_identity(),
    ));
    receipt.backup_blake3 = Some(super::identity_hex(plan.backup_identity.content_identity()));
    receipt.epoch_blake3 = Some(super::identity_hex(plan.epoch.content_identity()));
    receipt.policy_blake3 = Some(super::identity_hex(plan.policy_identity));
    receipt.is_staging_isolated = Some(staged.is_isolated);
    bind_retention(receipt, staged.retention);
    bind_metrics(receipt, plan.metrics);
}

/// Bind one bounded measurement into an opened receipt.
pub(in crate::recovery) fn bind_metrics(
    receipt: &mut super::Receipt,
    metrics: neural_stream_memory_ir_core::recovery::Metrics,
) {
    receipt.recovery_point_transactions = Some(metrics.recovery_point_transactions);
    receipt.recovery_time_seconds = metrics.recovery_time_seconds;
}

/// Bind one observed replica view into an opened receipt.
pub(in crate::recovery) fn bind_replica(
    receipt: &mut super::Receipt,
    view: neural_stream_memory_ir_core::recovery::ReplicaView,
) {
    receipt.replica_blake3 = Some(super::identity_hex(
        view.replica_identity.content_identity(),
    ));
    receipt.source_writer_blake3 = Some(super::identity_hex(view.source_writer.content_identity()));
    receipt.epoch_blake3 = Some(super::identity_hex(view.epoch.content_identity()));
    receipt.lag_epochs = view.lag_epochs;
}

/// Bind one admitted role transition into an opened receipt.
///
/// The writer the plan would make active and its epoch are not bound here:
/// a receipt names them only once the transition is observed.
pub(in crate::recovery) fn bind_failover(
    receipt: &mut super::Receipt,
    plan: &neural_stream_memory_ir_core::recovery::FailoverPlan,
) {
    receipt.failover_blake3 = Some(super::identity_hex(
        plan.idempotency_identity.content_identity(),
    ));
    receipt.fenced_writer_blake3 = Some(super::identity_hex(plan.fenced_writer.content_identity()));
    receipt.fencing_blake3 = Some(super::identity_hex(
        plan.fencing_identity.content_identity(),
    ));
    receipt.authority_blake3 = Some(super::identity_hex(plan.authority_decision));
    receipt.policy_blake3 = Some(super::identity_hex(plan.policy_identity));
}

/// Bind enumerated copies and unresolved copy names into an opened receipt.
pub(in crate::recovery) fn bind_copies(
    receipt: &mut super::Receipt,
    in_scope: u32,
    pending: &[neural_stream_memory_ir_core::recovery::CopyRef],
) {
    receipt.copies_in_scope = in_scope;
    receipt.pending_copies = pending
        .iter()
        .map(|copy| super::super::labels::copy_label(*copy))
        .collect();
}

#[cfg(test)]
mod tests {
    use neural_stream_memory_ir_contracts_core::ContentIdentity;
    use neural_stream_memory_ir_core::recovery as domain;
    use neural_stream_memory_ir_store_core::store::EpochIdentity;

    fn identity(byte: u8) -> ContentIdentity {
        ContentIdentity::from_digest([byte; 32])
    }

    fn epoch(byte: u8) -> EpochIdentity {
        EpochIdentity::from_content(identity(byte))
    }

    fn binding(epoch_byte: u8) -> domain::EpochBinding {
        domain::EpochBinding {
            epoch: epoch(epoch_byte),
            parent: Some(epoch(epoch_byte.wrapping_sub(1))),
            content_identity: identity(epoch_byte.wrapping_add(1)),
            graph_identity: identity(epoch_byte.wrapping_add(2)),
            history_identity: identity(epoch_byte.wrapping_add(3)),
        }
    }

    fn retention() -> domain::RetentionClass {
        domain::RetentionClass::Held {
            hold_identity: identity(90),
        }
    }

    fn blank() -> super::super::Receipt {
        super::super::blank(super::super::Header {
            operation: "recovery-test",
            request_identity: identity(250),
            idempotency_identity: identity(251),
            adapter_identity: "fixture.recovery-test",
        })
    }

    fn hex(byte: u8) -> String {
        super::super::identity_hex(identity(byte))
    }

    fn staged() -> domain::StagedRestore {
        domain::StagedRestore {
            content_identity: identity(81),
            graph_identity: identity(82),
            history_identity: identity(83),
            policy_identity: identity(84),
            is_isolated: true,
            targets_active_repository: false,
            retention: retention(),
            corruption: domain::CorruptionControl {
                injected: 1,
                detected: 1,
                missing_edges: 0,
            },
        }
    }

    // Pin every receipt binding copied from an admitted backup plan.
    #[test]
    fn backup_plan_binds_each_identity_label_and_creation_observation() {
        let plan = domain::BackupPlan {
            backup_identity: domain::BackupIdentity::from_content(identity(1)),
            repository_identity: identity(2),
            binding: binding(3),
            policy_identity: identity(7),
            adapter_identity: identity(8),
            key_identity: domain::KeyIdentity::from_content(identity(9)),
            retention: domain::RetentionClass::Scheduled { expires_at: 500 },
            created_at: Some(55),
            integrity: None,
            is_observed: false,
        };
        let mut receipt = blank();

        super::bind_backup(&mut receipt, &plan);

        assert_eq!(receipt.backup_blake3, Some(hex(1)));
        assert_eq!(receipt.repository_blake3, Some(hex(2)));
        assert_eq!(receipt.epoch_blake3, Some(hex(3)));
        assert_eq!(receipt.content_blake3, Some(hex(4)));
        assert_eq!(receipt.graph_blake3, Some(hex(5)));
        assert_eq!(receipt.history_blake3, Some(hex(6)));
        assert_eq!(receipt.policy_blake3, Some(hex(7)));
        assert_eq!(receipt.key_blake3, Some(hex(9)));
        assert_eq!(receipt.retention, Some("scheduled"));
        assert_eq!(receipt.retention_expires_at, Some(500));
        assert_eq!(receipt.hold_blake3, None);
        assert_eq!(receipt.created_at, Some(55));
    }

    // Pin every identity, optional key, retention, and time copied from a refused manifest.
    #[test]
    fn refused_manifest_binds_every_observed_manifest_field() {
        let manifest = domain::Manifest {
            backup_identity: domain::BackupIdentity::from_content(identity(11)),
            repository_identity: identity(12),
            binding: binding(13),
            policy_identity: identity(17),
            adapter_identity: identity(18),
            key_identity: Some(domain::KeyIdentity::from_content(identity(19))),
            retention: retention(),
            created_at: Some(65),
            integrity: None,
        };
        let mut receipt = blank();
        receipt.refusal = Some("retention-not-permitted");

        super::bind_manifest(&mut receipt, &manifest);

        assert_eq!(receipt.backup_blake3, Some(hex(11)));
        assert_eq!(receipt.repository_blake3, Some(hex(12)));
        assert_eq!(receipt.epoch_blake3, Some(hex(13)));
        assert_eq!(receipt.content_blake3, Some(hex(14)));
        assert_eq!(receipt.graph_blake3, Some(hex(15)));
        assert_eq!(receipt.history_blake3, Some(hex(16)));
        assert_eq!(receipt.policy_blake3, Some(hex(17)));
        assert_eq!(receipt.key_blake3, Some(hex(19)));
        assert_eq!(receipt.retention, Some("held"));
        assert_eq!(receipt.hold_blake3, Some(hex(90)));
        assert_eq!(receipt.retention_expires_at, None);
        assert_eq!(receipt.created_at, Some(65));
    }

    // Pin the label, hold identity, and exclusive expiry bound for every retention class: a
    // hold names its identity, a schedule its expiry, and an indefinite class neither.
    #[test]
    fn retention_binding_records_the_class_hold_and_expiry() {
        let cases = [
            (
                domain::RetentionClass::Scheduled { expires_at: 500 },
                "scheduled",
                None,
                Some(500),
            ),
            (retention(), "held", Some(hex(90)), None),
            (domain::RetentionClass::Indefinite, "indefinite", None, None),
        ];
        for (class, label, hold, expires_at) in cases {
            let mut receipt = blank();

            super::bind_retention(&mut receipt, class);

            assert_eq!(receipt.retention, Some(label));
            assert_eq!(receipt.hold_blake3, hold, "{label}");
            assert_eq!(receipt.retention_expires_at, expires_at, "{label}");
        }
    }

    // Pin the observed hold identity retained in a propagation receipt.
    #[test]
    fn hold_binding_records_the_exact_hold_identity() {
        let mut receipt = blank();

        super::bind_hold(&mut receipt, Some(identity(21)));

        assert_eq!(receipt.hold_blake3, Some(hex(21)));
    }

    // Pin the supplied authority decision and both ends of its window, and that a request
    // without authority binds none of them.
    #[test]
    fn authority_binding_records_the_decision_and_its_window() {
        let mut receipt = blank();

        super::bind_authority(
            &mut receipt,
            Some(domain::AuthorityFacts {
                decision_identity: identity(95),
                can_transition_role: true,
                can_publish_restore: false,
                observed_at: 120,
                valid_until: 180,
            }),
        );

        assert_eq!(receipt.authority_blake3, Some(hex(95)));
        assert_eq!(receipt.authority_observed_at, Some(120));
        assert_eq!(receipt.authority_valid_until, Some(180));

        let mut receipt = blank();
        super::bind_authority(&mut receipt, None);
        assert_eq!(
            (
                receipt.authority_blake3,
                receipt.authority_observed_at,
                receipt.authority_valid_until
            ),
            (None, None, None)
        );
    }

    // Pin restore-request identities, isolation, retention, and bounded measurements.
    #[test]
    fn refused_restore_request_binds_request_and_staging_facts() {
        let request = super::super::super::staging::RestoreRequest {
            retry: super::super::super::Retry {
                idempotency_identity: identity(30),
                request_identity: identity(31),
            },
            restore_identity: domain::RestoreIdentity::from_content(identity(32)),
            backup_identity: domain::BackupIdentity::from_content(identity(33)),
            binding: binding(34),
            policy_identity: identity(38),
            authority: None,
            current_time: None,
            observation: domain::RestoreObservation {
                point: domain::PointObservation {
                    lost_from: domain::EpochPosition {
                        epoch: epoch(40),
                        sequence: 17,
                    },
                    restored_to: domain::EpochPosition {
                        epoch: epoch(41),
                        sequence: 11,
                    },
                },
                clock: Some(domain::ClockWindow {
                    started_at: 100,
                    finished_at: 107,
                }),
            },
            adapter_identity: "fixture.restore".to_string(),
            fault: None,
        };
        let staged = staged();
        let mut receipt = blank();

        super::bind_restore_request(&mut receipt, &request, &staged).unwrap();

        assert_eq!(receipt.restore_blake3, Some(hex(32)));
        assert_eq!(receipt.backup_blake3, Some(hex(33)));
        assert_eq!(receipt.epoch_blake3, Some(hex(34)));
        assert_eq!(receipt.content_blake3, Some(hex(35)));
        assert_eq!(receipt.graph_blake3, Some(hex(36)));
        assert_eq!(receipt.history_blake3, Some(hex(37)));
        assert_eq!(receipt.policy_blake3, Some(hex(38)));
        assert_eq!(receipt.is_staging_isolated, Some(true));
        assert_eq!(receipt.retention, Some("held"));
        assert_eq!(receipt.hold_blake3, Some(hex(90)));
        assert_eq!(receipt.recovery_point_transactions, Some(6));
        assert_eq!(receipt.recovery_time_seconds, Some(7));
    }

    // Pin the replica identity bound before its observation is decided.
    #[test]
    fn replica_identity_binding_records_the_exact_identity() {
        let mut receipt = blank();

        super::bind_replica_identity(
            &mut receipt,
            domain::ReplicaIdentity::from_content(identity(50)),
        );

        assert_eq!(receipt.replica_blake3, Some(hex(50)));
    }

    // Pin both the fenced writer and the optionally observed fencing result.
    #[test]
    fn fencing_binding_records_writer_and_result_identities() {
        let mut receipt = blank();
        let writer = domain::WriterIdentity::from_content(identity(51));
        let fencing = domain::FencingObservation {
            fencing_identity: domain::FencingIdentity::from_content(identity(52)),
            writer,
            is_fenced: true,
            observed_at: 75,
        };

        super::bind_fencing(&mut receipt, writer, Some(fencing));

        assert_eq!(receipt.fenced_writer_blake3, Some(hex(51)));
        assert_eq!(receipt.fencing_blake3, Some(hex(52)));
    }

    // Pin all identities and measurements copied from an admitted restore plan.
    #[test]
    fn admitted_restore_binds_plan_and_staging_facts() {
        let plan = domain::RestorePlan {
            restore_identity: domain::RestoreIdentity::from_content(identity(61)),
            backup_identity: domain::BackupIdentity::from_content(identity(62)),
            epoch: epoch(63),
            policy_identity: identity(64),
            metrics: domain::Metrics {
                restored_epoch: epoch(63),
                recovery_point_transactions: 8,
                recovery_time_seconds: Some(13),
            },
            publication: None,
        };
        let staged = staged();
        let mut receipt = blank();

        super::bind_restore(&mut receipt, &plan, &staged);

        assert_eq!(receipt.restore_blake3, Some(hex(61)));
        assert_eq!(receipt.backup_blake3, Some(hex(62)));
        assert_eq!(receipt.epoch_blake3, Some(hex(63)));
        assert_eq!(receipt.policy_blake3, Some(hex(64)));
        assert_eq!(receipt.is_staging_isolated, Some(true));
        assert_eq!(receipt.retention, Some("held"));
        assert_eq!(receipt.hold_blake3, Some(hex(90)));
        assert_eq!(receipt.recovery_point_transactions, Some(8));
        assert_eq!(receipt.recovery_time_seconds, Some(13));
    }

    // Pin both bounded recovery metrics copied into receipts.
    #[test]
    fn metrics_binding_records_recovery_point_and_time() {
        let mut receipt = blank();

        super::bind_metrics(
            &mut receipt,
            domain::Metrics {
                restored_epoch: epoch(70),
                recovery_point_transactions: 12,
                recovery_time_seconds: Some(23),
            },
        );

        assert_eq!(receipt.recovery_point_transactions, Some(12));
        assert_eq!(receipt.recovery_time_seconds, Some(23));
    }

    // Pin all identity and lag observations copied from a replica view.
    #[test]
    fn replica_view_binding_records_identity_source_epoch_and_lag() {
        let mut receipt = blank();

        super::bind_replica(
            &mut receipt,
            domain::ReplicaView {
                replica_identity: domain::ReplicaIdentity::from_content(identity(71)),
                source_writer: domain::WriterIdentity::from_content(identity(72)),
                epoch: epoch(73),
                lag_epochs: Some(4),
                is_write_authorized: false,
            },
        );

        assert_eq!(receipt.replica_blake3, Some(hex(71)));
        assert_eq!(receipt.source_writer_blake3, Some(hex(72)));
        assert_eq!(receipt.epoch_blake3, Some(hex(73)));
        assert_eq!(receipt.lag_epochs, Some(4));
    }

    // Pin every authority, fencing, and retry identity of failover, and that the planned
    // writer and epoch stay unbound until a transition is observed.
    #[test]
    fn failover_binding_records_the_plan_without_an_active_writer() {
        let mut receipt = blank();

        super::bind_failover(
            &mut receipt,
            &domain::FailoverPlan {
                fenced_writer: domain::WriterIdentity::from_content(identity(81)),
                fencing_identity: domain::FencingIdentity::from_content(identity(82)),
                active_writer: domain::ReplicaIdentity::from_content(identity(83)),
                epoch: epoch(84),
                authority_decision: identity(85),
                policy_identity: identity(86),
                idempotency_identity:
                    neural_stream_memory_ir_store_core::store::IdempotencyIdentity::from_content(
                        identity(87),
                    ),
            },
        );

        assert_eq!(receipt.failover_blake3, Some(hex(87)));
        assert_eq!(receipt.fenced_writer_blake3, Some(hex(81)));
        assert_eq!(receipt.fencing_blake3, Some(hex(82)));
        assert_eq!(receipt.active_writer_blake3, None);
        assert_eq!(receipt.epoch_blake3, None);
        assert_eq!(receipt.authority_blake3, Some(hex(85)));
        assert_eq!(receipt.policy_blake3, Some(hex(86)));
    }

    // Pin the enumeration count and ordered unresolved-copy identities.
    #[test]
    fn copy_binding_records_scope_and_named_pending_copies() {
        let mut receipt = blank();
        let pending = [
            domain::CopyRef {
                copy_identity: domain::CopyIdentity::from_content(identity(91)),
                role: domain::CopyRole::Backup,
            },
            domain::CopyRef {
                copy_identity: domain::CopyIdentity::from_content(identity(92)),
                role: domain::CopyRole::Replica,
            },
        ];

        super::bind_copies(&mut receipt, 7, &pending);

        assert_eq!(receipt.copies_in_scope, 7);
        assert_eq!(
            receipt.pending_copies,
            vec![
                format!("backup:{}", hex(91)),
                format!("replica:{}", hex(92))
            ]
        );
    }
}
