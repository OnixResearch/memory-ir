use super::*;

pub(super) struct E0Read {
    pub(super) admitted: neural_stream_memory_ir_store_core::store::EpochIdentity,
    pub(super) source: neural_stream_memory_ir_store_core::store::EpochIdentity,
}

pub(super) fn inspect_original_e0(
    host: &mut Repository,
    config: &super::super::super::host::Config,
    artifact: &ArtifactId,
    epoch: E0Read,
) -> Result<(), Failure> {
    let (original, original_node) = original_selections(config, &epoch)?;
    let original_candidate = super::super::super::super::lineage::inspect(
        host,
        original_node.request,
        original_node.policy,
        original,
        artifact,
    )
    .map_err(|_| Failure::Invalid("E0 candidate was not readable before transition"))?;
    if original_candidate.epoch != epoch.source || original_candidate.leaves.len() != 2 {
        return Err(Failure::Invalid(
            "E0 candidate did not bind the predecessor pair",
        ));
    }
    Ok(())
}

fn original_selections(
    config: &super::super::super::host::Config,
    epoch: &E0Read,
) -> Result<
    (
        crate::summary_zoom::SourceSelection,
        crate::summary_zoom::SourceSelection,
    ),
    Failure,
> {
    let original = super::super::super::query::selection(config, epoch.source, 6, false)
        .map_err(Failure::Invalid)?;
    let original_node = super::super::super::query::selection(config, epoch.admitted, 6, true)
        .map_err(Failure::Invalid)?;
    Ok((original, original_node))
}
