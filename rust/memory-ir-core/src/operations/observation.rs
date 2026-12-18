//! Bounded, sensitivity-aware admission of logs, metrics, traces, and alerts.

/// Observability signal kind.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Signal {
    /// Structured log line.
    Log,
    /// Metric sample.
    Metric,
    /// Trace span set.
    Trace,
    /// Operator alert.
    Alert,
}

/// Sensitivity class an adapter assigns to one field or span.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Sensitivity {
    /// Bounded operational fact safe to export.
    Operational,
    /// Credential material such as a token, secret, or key handle.
    Credential,
    /// Unrestricted evidence payload bytes.
    EvidencePayload,
}

/// One field or span of a record, described without its content.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Field {
    /// Field-name identity.
    pub name: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Assigned sensitivity.
    pub sensitivity: Sensitivity,
    /// Encoded field length.
    pub length_bytes: u32,
}

/// One candidate observability record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    /// Signal kind.
    pub signal: Signal,
    /// Emitting service.
    pub service: super::startup::Service,
    /// Receipt identity the record links to.
    pub receipt: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Fields or spans in emission order.
    pub fields: alloc::vec::Vec<Field>,
}

/// Reviewed export bounds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Bounds {
    /// Maximum fields or spans in one record.
    pub max_field_count: u32,
    /// Maximum exported bytes in one record.
    pub max_record_bytes: u64,
}

/// A record admitted for export after redaction.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Export {
    /// Signal kind.
    pub signal: Signal,
    /// Emitting service.
    pub service: super::startup::Service,
    /// Linked receipt identity.
    pub receipt: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Retained operational fields.
    pub fields: alloc::vec::Vec<Field>,
    /// Credential fields or spans removed before export.
    pub redacted_field_count: u32,
    /// Exported bytes after redaction.
    pub record_bytes: u64,
}

/// Export refusal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExportRefusal {
    /// The record links no receipt identity.
    Unlinked,
    /// The record carries more fields than the bound.
    TooManyFields,
    /// The redacted record exceeds the byte bound.
    TooLarge,
    /// The record carries unrestricted evidence payload bytes.
    EvidencePayload,
    /// A field name is the all-zero absent identity.
    UnnamedField,
}

// r[impl memory_operations.observability]
/// Admit one record: credentials are redacted, evidence payloads rejected,
/// and every export is bounded and receipt-linked.
///
/// # Errors
///
/// Returns the first link, field-count, field-name, payload, or size refusal.
pub fn admit_record(record: &Record, bounds: Bounds) -> Result<Export, ExportRefusal> {
    if super::is_unbound(record.receipt) {
        return Err(ExportRefusal::Unlinked);
    }
    let field_count =
        u32::try_from(record.fields.len()).map_err(|_error| ExportRefusal::TooManyFields)?;
    if field_count > bounds.max_field_count {
        return Err(ExportRefusal::TooManyFields);
    }
    if record
        .fields
        .iter()
        .any(|field| super::is_unbound(field.name))
    {
        return Err(ExportRefusal::UnnamedField);
    }
    if record
        .fields
        .iter()
        .any(|field| matches!(field.sensitivity, Sensitivity::EvidencePayload))
    {
        return Err(ExportRefusal::EvidencePayload);
    }
    let mut fields = alloc::vec::Vec::with_capacity(record.fields.len());
    let mut redacted_field_count = 0_u32;
    let mut record_bytes = 0_u64;
    for field in &record.fields {
        if matches!(field.sensitivity, Sensitivity::Credential) {
            redacted_field_count = redacted_field_count.saturating_add(1);
            continue;
        }
        record_bytes = record_bytes.saturating_add(u64::from(field.length_bytes));
        fields.push(*field);
    }
    if record_bytes > bounds.max_record_bytes {
        return Err(ExportRefusal::TooLarge);
    }
    debug_assert!(fields
        .iter()
        .all(|field| matches!(field.sensitivity, Sensitivity::Operational)));
    debug_assert!(redacted_field_count <= field_count);
    Ok(Export {
        signal: record.signal,
        service: record.service,
        receipt: record.receipt,
        fields,
        redacted_field_count,
        record_bytes,
    })
}
