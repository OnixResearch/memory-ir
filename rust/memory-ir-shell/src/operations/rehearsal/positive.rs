//! The observed positive deployment path and its incident drills.

/// One exported observability record.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ExportRow {
    /// Signal label.
    pub signal: String,
    /// Emitting service label.
    pub service: String,
    /// Linked receipt identity.
    pub receipt_blake3: String,
    /// Retained operational fields.
    pub field_count: u32,
    /// Credential fields removed before export.
    pub redacted_field_count: u32,
    /// Exported bytes.
    pub record_bytes: u64,
}

/// The observed positive path.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct PositiveRow {
    /// Services admitted to traffic with exact identities.
    pub joined_count: u32,
    /// Repository operations performed after admission.
    pub writer_operation_count: u32,
    /// Candidate release.
    pub release_blake3: String,
    /// Verified predecessor.
    pub predecessor_blake3: String,
    /// Frozen canary cohort observed.
    pub cohort_blake3: String,
    /// Canary gate results as `gate:passed`.
    pub canary_gates: Vec<String>,
    /// Reported throughput change; never a traffic input.
    pub throughput_delta_ppm: i64,
    /// Traffic decision label.
    pub traffic: String,
    /// Active release after expansion.
    pub active_blake3: String,
    /// Signature returned by the external custodian.
    pub signature_blake3: String,
    /// External key identity used.
    pub signing_key_blake3: String,
    /// Revocation-observation age at admission.
    pub revocation_age_ms: u64,
    /// Exported records.
    pub exports: Vec<ExportRow>,
    /// Whether this process ever held key material. Always false.
    pub is_key_material_held: bool,
    /// Whether every positive step was observed.
    pub is_complete: bool,
}

/// Positive-path observations handed to the campaign.
pub(super) struct Observed {
    pub(super) deployment: neural_stream_memory_ir_core::operations::Deployment,
    pub(super) positive: PositiveRow,
    pub(super) incidents: Vec<super::IncidentRow>,
    pub(super) inputs: super::measured::Inputs,
}

/// The observed signature and its admission freshness.
struct Signed {
    signature: super::super::Signature,
    revocation_age_ms: u64,
}

/// Positive-path parts summarized into the report row.
struct Summary<'run> {
    joined_count: u32,
    writer_operation_count: u32,
    expanded: &'run super::super::Expanded,
    signed: Signed,
    exports: Vec<ExportRow>,
    is_complete: bool,
}

// r[impl memory_operations.composition]
/// Compose, join, expand, sign, observe, and drill on one fresh root.
pub(super) fn run() -> Result<Observed, super::super::Error> {
    let mut root = super::sample::root()?;
    let joined = super::super::drills::join_all(&root, &super::sample::joins());
    let joined_count = u32::try_from(joined.iter().filter(|row| row.is_ok()).count())
        .map_err(|_error| super::super::Error::Fixture("join count"))?;
    let service_count = u32::try_from(neural_stream_memory_ir_core::operations::SERVICES.len())
        .map_err(|_error| super::super::Error::Fixture("service count"))?;
    let release = super::super::id(super::sample::RELEASE_BYTE);
    root.adapters.writer.commit(release);
    let candidate = super::sample::candidate(super::sample::RELEASE_BYTE);
    let expanded = super::super::drills::expand(&mut root, &candidate)?;
    let signed = sign(&mut root)?;
    let exports = exports(&mut root)?;
    let drilled = super::drilling::positive(&mut root)?;
    debug_assert_eq!(expanded.routes.active, release);
    debug_assert_eq!(signed.signature.subject, release);
    let inputs = super::measured::Inputs {
        joined_count,
        service_count,
        revocation_age_ms: signed.revocation_age_ms,
        recovery_time_seconds: drilled.recovery_time_seconds,
        failed_step_count: drilled.failed_count,
    };
    let is_complete =
        joined_count == service_count && expanded.decision.is_ok() && exports.len() == 4;
    let positive = summarize(Summary {
        joined_count,
        writer_operation_count: root.adapters.writer.operation_count,
        expanded: &expanded,
        signed,
        exports,
        is_complete,
    });
    Ok(Observed {
        deployment: root.deployment().clone(),
        positive,
        incidents: drilled.rows,
        inputs,
    })
}

/// Sign the candidate release through external custody.
fn sign(root: &mut super::super::Root) -> Result<Signed, super::super::Error> {
    let signed = super::super::drills::protect(root, &super::sample::protection())?;
    let super::super::drills::Protected::Signed {
        signature,
        revocation_age_ms,
    } = signed
    else {
        return Err(super::super::Error::Fixture("positive signing was denied"));
    };
    Ok(Signed {
        signature,
        revocation_age_ms,
    })
}

/// Report the positive path without any key or payload content.
fn summarize(summary: Summary<'_>) -> PositiveRow {
    let expanded = summary.expanded;
    let canary = &expanded.canary;
    let release = super::super::id(super::sample::RELEASE_BYTE);
    debug_assert_eq!(canary.release, release);
    debug_assert_eq!(summary.signed.signature.subject, release);
    PositiveRow {
        joined_count: summary.joined_count,
        writer_operation_count: summary.writer_operation_count,
        release_blake3: super::super::hex(release),
        predecessor_blake3: super::super::hex(super::super::id(super::sample::PREDECESSOR_BYTE)),
        cohort_blake3: super::super::hex(canary.cohort),
        canary_gates: canary
            .results
            .iter()
            .map(|row| format!("{:?}:{}", row.gate, row.is_passed))
            .collect(),
        throughput_delta_ppm: canary.throughput_delta_ppm,
        traffic: expanded.decision.map_or_else(
            |denial| super::super::label(&denial),
            |_traffic| "Expanded".to_string(),
        ),
        active_blake3: super::super::hex(expanded.routes.active),
        signature_blake3: super::super::hex(summary.signed.signature.signature),
        signing_key_blake3: super::super::hex(summary.signed.signature.key),
        revocation_age_ms: summary.signed.revocation_age_ms,
        exports: summary.exports,
        is_key_material_held: false,
        is_complete: summary.is_complete,
    }
}

/// Emit one log, one metric, one trace carrying a signing token, and one
/// operator alert.
fn exports(root: &mut super::super::Root) -> Result<Vec<ExportRow>, super::super::Error> {
    let operational = neural_stream_memory_ir_core::operations::Sensitivity::Operational;
    let credential = neural_stream_memory_ir_core::operations::Sensitivity::Credential;
    let records = [
        super::sample::reviewed::record(
            neural_stream_memory_ir_core::operations::Signal::Log,
            &[(operational, 48), (operational, 24)],
        ),
        super::sample::reviewed::record(
            neural_stream_memory_ir_core::operations::Signal::Metric,
            &[(operational, 16)],
        ),
        super::sample::reviewed::record(
            neural_stream_memory_ir_core::operations::Signal::Trace,
            &[(operational, 64), (credential, 256), (operational, 32)],
        ),
        super::sample::reviewed::record(
            neural_stream_memory_ir_core::operations::Signal::Alert,
            &[(operational, 40)],
        ),
    ];
    let mut rows = Vec::with_capacity(records.len());
    for record in &records {
        let emitted = super::super::drills::emit(root, record, super::sample::reviewed::BOUNDS)?;
        let super::super::drills::Emitted::Exported(export) = emitted else {
            return Err(super::super::Error::Fixture(
                "positive record was not exported",
            ));
        };
        rows.push(export_row(&export)?);
    }
    debug_assert_eq!(rows.len(), records.len());
    debug_assert_eq!(root.adapters.collector.exports.len(), records.len());
    Ok(rows)
}

/// Report one export without any field content.
pub(super) fn export_row(
    export: &neural_stream_memory_ir_core::operations::Export,
) -> Result<ExportRow, super::super::Error> {
    Ok(ExportRow {
        signal: super::super::label(&export.signal),
        service: super::super::label(&export.service),
        receipt_blake3: super::super::hex(export.receipt),
        field_count: u32::try_from(export.fields.len())
            .map_err(|_error| super::super::Error::Fixture("field count"))?,
        redacted_field_count: export.redacted_field_count,
        record_bytes: export.record_bytes,
    })
}

/// Report the admitted deployment.
pub(super) fn deployment(
    deployment: &neural_stream_memory_ir_core::operations::Deployment,
) -> super::DeploymentRow {
    let ceilings = deployment.ceilings();
    let components = neural_stream_memory_ir_core::operations::COMPONENTS;
    debug_assert_eq!(deployment.bindings().len(), 16);
    debug_assert_eq!(components.len(), 8);
    super::DeploymentRow {
        services: deployment
            .bindings()
            .iter()
            .map(|binding| super::ServiceRow {
                service: super::super::label(&binding.service),
                host_blake3: super::super::hex(binding.host),
                identities_blake3: components
                    .iter()
                    .map(|component| super::super::hex(binding.identities.component(*component)))
                    .collect(),
            })
            .collect(),
        links: deployment
            .links()
            .iter()
            .map(|link| format!("{:?}->{:?}", link.source, link.target))
            .collect(),
        trust: deployment
            .trust()
            .iter()
            .map(|trust| format!("{:?}:{:?}", trust.service, trust.effect))
            .collect(),
        protected_effect_count: ceilings.protected_effect_count,
        signing_request_count: ceilings.signing_request_count,
        export_bytes: ceilings.export_bytes,
        authority_epoch_blake3: super::super::hex(deployment.authority_epoch()),
    }
}
