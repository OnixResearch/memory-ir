//! Bounded, redacted observability export.

/// Result of one observability emission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Emitted {
    /// The redacted record was exported.
    Exported(neural_stream_memory_ir_core::operations::Export),
    /// The core refused the record; nothing was exported.
    Refused(neural_stream_memory_ir_core::operations::ExportRefusal),
    /// The frozen export-byte ceiling would be exceeded; nothing was exported.
    CeilingReached,
}

// r[impl memory_operations.observability]
/// Admit one record in the core and export only the redacted result.
///
/// # Errors
///
/// Returns an observation-port failure.
pub fn emit(
    root: &mut super::super::Root,
    record: &neural_stream_memory_ir_core::operations::Record,
    bounds: neural_stream_memory_ir_core::operations::Bounds,
) -> Result<Emitted, super::super::Error> {
    let export = match neural_stream_memory_ir_core::operations::admit_record(record, bounds) {
        Ok(export) => export,
        Err(refusal) => return Ok(Emitted::Refused(refusal)),
    };
    let exported_bytes = root
        .adapters
        .collector
        .exports
        .iter()
        .fold(0_u64, |total, row| total.saturating_add(row.record_bytes));
    let ceiling_bytes = root.deployment().ceilings().export_bytes;
    if exported_bytes.saturating_add(export.record_bytes) > ceiling_bytes {
        return Ok(Emitted::CeilingReached);
    }
    super::super::interfaces::ObservationPort::export(&mut root.adapters.collector, &export)
        .map_err(super::super::Error::Port)?;
    Ok(Emitted::Exported(export))
}
