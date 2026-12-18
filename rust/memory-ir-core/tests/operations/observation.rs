const BOUNDS: neural_stream_memory_ir_core::operations::Bounds =
    neural_stream_memory_ir_core::operations::Bounds {
        max_field_count: 4,
        max_record_bytes: 96,
    };

fn field(
    sensitivity: neural_stream_memory_ir_core::operations::Sensitivity,
    length_bytes: u32,
) -> neural_stream_memory_ir_core::operations::Field {
    neural_stream_memory_ir_core::operations::Field {
        name: super::support::id(60),
        sensitivity,
        length_bytes,
    }
}

fn trace(
    fields: Vec<neural_stream_memory_ir_core::operations::Field>,
) -> neural_stream_memory_ir_core::operations::Record {
    neural_stream_memory_ir_core::operations::Record {
        signal: neural_stream_memory_ir_core::operations::Signal::Trace,
        service: neural_stream_memory_ir_core::operations::Service::Signer,
        receipt: super::support::id(61),
        fields,
    }
}

// r[verify memory_operations.observability]
#[test]
fn trace_with_signing_token_is_redacted_before_export() -> super::support::TestResult {
    let record = trace(vec![
        field(
            neural_stream_memory_ir_core::operations::Sensitivity::Operational,
            32,
        ),
        field(
            neural_stream_memory_ir_core::operations::Sensitivity::Credential,
            512,
        ),
        field(
            neural_stream_memory_ir_core::operations::Sensitivity::Operational,
            16,
        ),
    ]);
    let export = neural_stream_memory_ir_core::operations::admit_record(&record, BOUNDS)
        .map_err(|_error| "redacted trace must export")?;
    assert_eq!(export.redacted_field_count, 1);
    assert_eq!(export.fields.len(), 2);
    assert_eq!(export.record_bytes, 48);
    assert!(export.fields.iter().all(|row| matches!(
        row.sensitivity,
        neural_stream_memory_ir_core::operations::Sensitivity::Operational
    )));
    Ok(())
}

// r[verify memory_operations.observability]
#[test]
fn payload_unlinked_oversized_and_unbounded_records_are_refused() {
    let payload = trace(vec![field(
        neural_stream_memory_ir_core::operations::Sensitivity::EvidencePayload,
        8,
    )]);
    let mut unlinked = trace(Vec::new());
    unlinked.receipt = super::support::id(0);
    let mut unnamed = trace(vec![field(
        neural_stream_memory_ir_core::operations::Sensitivity::Operational,
        8,
    )]);
    unnamed.fields[0].name = super::support::id(0);
    let large = trace(vec![field(
        neural_stream_memory_ir_core::operations::Sensitivity::Operational,
        97,
    )]);
    let wide = trace(vec![
        field(
            neural_stream_memory_ir_core::operations::Sensitivity::Operational,
            1
        );
        5
    ]);
    assert_eq!(wide.fields.len(), 5);
    // The field-count bound applies before any field is read: an oversized
    // record is refused as too wide, whatever its fields name.
    let mut wide_unnamed = wide.clone();
    wide_unnamed.fields[4].name = super::support::id(0);
    assert!(unlinked.fields.is_empty());
    let outcomes = [payload, unlinked, unnamed, large, wide, wide_unnamed]
        .map(|row| neural_stream_memory_ir_core::operations::admit_record(&row, BOUNDS));
    assert_eq!(
        outcomes.map(Result::err),
        [
            Some(neural_stream_memory_ir_core::operations::ExportRefusal::EvidencePayload),
            Some(neural_stream_memory_ir_core::operations::ExportRefusal::Unlinked),
            Some(neural_stream_memory_ir_core::operations::ExportRefusal::UnnamedField),
            Some(neural_stream_memory_ir_core::operations::ExportRefusal::TooLarge),
            Some(neural_stream_memory_ir_core::operations::ExportRefusal::TooManyFields),
            Some(neural_stream_memory_ir_core::operations::ExportRefusal::TooManyFields),
        ]
    );
}

const THRESHOLDS: neural_stream_memory_ir_core::operations::Thresholds =
    neural_stream_memory_ir_core::operations::Thresholds {
        min_availability_ppm: 990_000,
        max_latency_ms: 250,
        max_queue_age_ms: 1_000,
        max_repository_lag_ms: 500,
        max_backup_age_ms: 3_600_000,
        max_revocation_age_ms: 60_000,
        max_error_count: 0,
        max_recovery_ms: 30_000,
    };

const SAMPLE: neural_stream_memory_ir_core::operations::Sample =
    neural_stream_memory_ir_core::operations::Sample {
        availability_ppm: 990_000,
        latency_ms: 250,
        queue_age_ms: 1_000,
        repository_lag_ms: 500,
        backup_age_ms: 3_600_000,
        revocation_age_ms: 60_000,
        error_count: 0,
        recovery_ms: 30_000,
    };

// r[verify memory_operations.receipt]
#[test]
fn indicators_at_threshold_pass_and_every_breach_is_named() {
    assert!(neural_stream_memory_ir_core::operations::breaches(&SAMPLE, &THRESHOLDS).is_empty());
    let breached = neural_stream_memory_ir_core::operations::Sample {
        availability_ppm: 989_999,
        latency_ms: 251,
        queue_age_ms: 1_001,
        repository_lag_ms: 501,
        backup_age_ms: 3_600_001,
        revocation_age_ms: 60_001,
        error_count: 1,
        recovery_ms: 30_001,
    };
    assert_eq!(
        neural_stream_memory_ir_core::operations::breaches(&breached, &THRESHOLDS),
        vec![
            neural_stream_memory_ir_core::operations::Indicator::Availability,
            neural_stream_memory_ir_core::operations::Indicator::Latency,
            neural_stream_memory_ir_core::operations::Indicator::QueueAge,
            neural_stream_memory_ir_core::operations::Indicator::RepositoryLag,
            neural_stream_memory_ir_core::operations::Indicator::BackupAge,
            neural_stream_memory_ir_core::operations::Indicator::RevocationAge,
            neural_stream_memory_ir_core::operations::Indicator::Errors,
            neural_stream_memory_ir_core::operations::Indicator::Recovery,
        ]
    );
}

// r[verify memory_operations.tests]
#[test]
pub(super) fn suite_without_secret_log_control_stays_incomplete() {
    let every = neural_stream_memory_ir_core::operations::CONTROLS;
    let without_secret_log: Vec<_> = every
        .iter()
        .copied()
        .filter(|control| *control != neural_stream_memory_ir_core::operations::Control::SecretLog)
        .collect();
    assert_eq!(
        neural_stream_memory_ir_core::operations::require_controls(&every),
        Ok(())
    );
    assert_eq!(
        neural_stream_memory_ir_core::operations::require_controls(&without_secret_log),
        Err(neural_stream_memory_ir_core::operations::Control::SecretLog)
    );
    assert_eq!(without_secret_log.len(), 10);
}

// The declared export bounds are inclusive: a record that lands exactly on the
// field count and on the exported byte count is admitted, one more is refused.
#[test]
fn export_bounds_are_inclusive_and_exclusive_by_one() -> super::support::TestResult {
    let at_bounds = trace(vec![
        field(
            neural_stream_memory_ir_core::operations::Sensitivity::Operational,
            48,
        ),
        field(
            neural_stream_memory_ir_core::operations::Sensitivity::Operational,
            48,
        ),
        field(
            neural_stream_memory_ir_core::operations::Sensitivity::Credential,
            512,
        ),
        field(
            neural_stream_memory_ir_core::operations::Sensitivity::Operational,
            0,
        ),
    ]);
    let export = neural_stream_memory_ir_core::operations::admit_record(&at_bounds, BOUNDS)
        .map_err(|_error| "a record at both bounds must export")?;
    assert_eq!(export.record_bytes, 96);
    assert_eq!(export.redacted_field_count, 1);

    let mut too_many = at_bounds.clone();
    too_many.fields.push(field(
        neural_stream_memory_ir_core::operations::Sensitivity::Operational,
        0,
    ));
    assert_eq!(
        neural_stream_memory_ir_core::operations::admit_record(&too_many, BOUNDS),
        Err(neural_stream_memory_ir_core::operations::ExportRefusal::TooManyFields)
    );

    let mut too_large = at_bounds;
    too_large.fields[0].length_bytes = 49;
    assert_eq!(
        neural_stream_memory_ir_core::operations::admit_record(&too_large, BOUNDS),
        Err(neural_stream_memory_ir_core::operations::ExportRefusal::TooLarge)
    );
    Ok(())
}
