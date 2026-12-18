use super::*;

/// Baseline context from the same authorized epoch/page and verified bytes as
/// the hierarchy, reordered only through the frozen source schedule.
pub(crate) fn authorized_context(
    host: &mut super::super::host::Repository,
    case: &super::super::cases::Case,
    config: &super::super::host::Config,
    epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> Result<Vec<u8>, &'static str> {
    let eligible = case.eligible();
    let (source, plan, page) = source_page(host, case, config, epoch)?;
    let mut context = Vec::new();
    for item in eligible {
        let record = page
            .records
            .iter()
            .find(|row| row.artifact_id.as_str() == item.id)
            .ok_or("eligible source missing from authoritative page")?;
        bind_leaf(host, &source, &plan, record, item)?;
        context.extend_from_slice(
            &super::super::prompt::raw_line(item)
                .map_err(|_| "raw source serialization refused")?,
        );
    }
    Ok(context)
}
