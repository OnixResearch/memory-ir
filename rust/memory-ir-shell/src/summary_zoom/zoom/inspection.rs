//! Bounded source inspection before restricted audit and principal rendering.

pub(super) fn inspect_page<Host>(
    host: &mut Host,
    request: &super::Request<'_>,
) -> Option<(
    neural_stream_memory_ir_core::summary_zoom::Candidate,
    Vec<Vec<u8>>,
    neural_stream_memory_ir_core::summary_zoom::zoom::Plan,
)>
where
    Host: super::super::admission::AdmissionPort
        + super::super::ContentPort
        + super::super::SourcePort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
{
    let bounds = request.bounds;
    let is_valid_bounds = bounds.page_items_count > 0
        && bounds.page_bytes > 0
        && bounds.total_work_bytes
            >= neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES
        && bounds.total_work_bytes
            <= 64u64.saturating_mul(
                neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES,
            )
        && bounds.page_bytes <= bounds.total_work_bytes;
    let is_same_principal =
        request.node_request.principal_identity == request.source.request.principal_identity;
    if !is_valid_bounds || !is_same_principal {
        return None;
    }
    debug_assert!(bounds.page_items_count > 0);
    debug_assert!(bounds.page_bytes <= bounds.total_work_bytes);
    super::super::lineage::inspection::inspect_selected(
        host,
        super::super::SourceSelection {
            request: request.node_request.clone(),
            policy: request.node_policy,
        },
        super::super::SourceSelection {
            request: request.source.request.clone(),
            policy: request.source.policy,
        },
        request.artifact,
        |candidate| {
            let is_bound = candidate.epoch == request.source.request.epoch
                && candidate.policy == request.source.request.policy_identity
                && request.node_request.policy_identity == request.node_policy.identity
                && request.source.request.policy_identity == request.source.policy.identity;
            if !is_bound {
                return Err(super::super::lineage::Error::Unavailable);
            }
            let prior = request.continuation.as_ref();
            if prior.is_some_and(|cursor| {
                cursor.identity != super::identity::encode(request, candidate, cursor.next_index)
            }) {
                return Err(super::super::lineage::Error::Unavailable);
            }
            neural_stream_memory_ir_core::summary_zoom::zoom::plan(candidate, bounds, prior)
                .map_err(|_| super::super::lineage::Error::Unavailable)
        },
    )
    .ok()
}
