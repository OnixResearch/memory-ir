//! Observed query, image, fresh source admission, and bounded read-time plan.
//! No node here is generated, admitted, persisted, or presented as a summary.

/// Privileged audit channel. A failure prevents return of even a coarse view.
pub trait AuditPort {
    /// Store the exact source IDs and bounded-plan exclusions outside the principal view.
    fn record_coverage(
        &mut self,
        plan: &neural_stream_memory_ir_core::summary_zoom::coverage::Plan,
    ) -> Result<(), super::lineage::Error>;
}

/// Authorized structural projection, never a generated candidate summary.
#[derive(Debug, Eq, PartialEq)]
pub enum View {
    /// Identical result for no source and denied/hidden sources.
    Unavailable,
    /// Only independently admitted source spans and structural grouping slots.
    /// A group has no content identity until separately generated and admitted.
    Hierarchy {
        /// Exact immutable source snapshot.
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
        /// Postorder tree containing only authorized raw spans.
        nodes: Vec<neural_stream_memory_ir_core::summary_zoom::coverage::Node>,
        /// Chronological roots into the postorder tree.
        roots: Vec<u32>,
    },
}

/// Public view only; full audit plan remains with the privileged port.
#[derive(Debug)]
pub struct Response {
    /// No hidden identity, count, span, ordering, or continuation.
    pub view: View,
}

/// Caller-supplied lookup intent, never accepted as a coverage plan or authority.
pub struct Binding<'a> {
    /// Accepted authoritative query/image request rerun for this binding.
    pub request: neural_stream_memory_ir_core::summary_zoom::Request,
    /// Read-time limits applied before any source bytes.
    pub bounds: neural_stream_memory_ir_core::summary_zoom::coverage::Bounds,
    /// Structural group index within the freshly rebuilt plan.
    pub group_index: u32,
    /// Query used to inspect the actual published candidate.
    pub node_request: neural_stream_memory_ir_query_core::query::Request,
    /// Policy for the candidate readback.
    pub node_policy: neural_stream_memory_ir_query_core::query::Policy,
    /// Original raw-source admission selector.
    pub source: super::lineage::SourceSelection,
    /// Lookup identifier, not an authorization grant.
    pub artifact: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
}

/// Shell failure, before any summary-generation model call.
#[derive(Debug)]
pub enum Error {
    /// Accepted query or image operation rejected the request.
    Boundary(super::Error),
    /// Bounds or exact source facts were invalid, or the query request has no
    /// valid-time start at which a source could be admitted.
    Plan(neural_stream_memory_ir_core::summary_zoom::coverage::Error),
    /// Privileged audit write was not observed.
    Audit,
}

const fn valid_bounds(
    bounds: neural_stream_memory_ir_core::summary_zoom::coverage::Bounds,
    page_items_count: u16,
) -> bool {
    let is_shape_valid =
        bounds.fanout_count >= 2 && bounds.fanout_count <= 64 && bounds.depth_count <= 16;
    let is_capacity_valid = bounds.leaf_count > 0 && bounds.context_tokens > 0;
    let is_work_valid = bounds.total_work_count >= page_items_count as u32;
    is_shape_valid && is_capacity_valid && is_work_valid
}

fn read_leaf<Host>(
    host: &mut Host,
    base: &neural_stream_memory_ir_core::summary_zoom::Plan,
    request: &neural_stream_memory_ir_query_core::query::Request,
    record: &neural_stream_memory_ir_query_core::query::Record,
) -> Result<Option<neural_stream_memory_ir_core::summary_zoom::RawLeaf>, super::lineage::Error>
where
    Host: super::admission::AdmissionPort + super::lineage::SourcePort,
{
    let Some(chronology) = record.valid_time.from else {
        return Ok(None);
    };
    if !super::admission::source::check(host, request, record)? {
        return Ok(None);
    }
    if super::invalidation::check(host, &base.query, core::slice::from_ref(record)).is_err() {
        return Ok(None);
    }
    let Ok(source) = host.read_source(&base.query, record, 1_048_576) else {
        return Ok(None);
    };
    let is_snapshot =
        source.epoch == base.epoch && source.content_identity == record.content_identity;
    let is_bounded = !source.bytes.is_empty() && source.bytes.len() <= 1_048_576;
    if !is_snapshot
        || !is_bounded
        || super::lineage::codec::digest(source.bytes) != record.content_identity
    {
        return Ok(None);
    }
    debug_assert_eq!(source.epoch, base.epoch);
    debug_assert_eq!(source.content_identity, record.content_identity);
    let end_bytes =
        u64::try_from(source.bytes.len()).map_err(|_| super::lineage::Error::Unavailable)?;
    Ok(Some(neural_stream_memory_ir_core::summary_zoom::RawLeaf {
        child: super::leaf_identity(
            record.content_identity,
            super::ByteRange {
                start_bytes: 0,
                end_bytes,
            },
            source.bytes,
        ),
        source: record.content_identity,
        start_bytes: 0,
        end_bytes,
        chronology,
    }))
}

fn read_inputs<Host>(
    host: &mut Host,
    base: &neural_stream_memory_ir_core::summary_zoom::Plan,
    request: &neural_stream_memory_ir_query_core::query::Request,
    selected_indices: &[u32],
) -> Result<Vec<neural_stream_memory_ir_core::summary_zoom::coverage::Input>, super::lineage::Error>
where
    Host: super::admission::AdmissionPort + super::lineage::SourcePort,
{
    let mut inputs = Vec::with_capacity(base.query_records.len());
    for record in &base.query_records {
        inputs.push(
            neural_stream_memory_ir_core::summary_zoom::coverage::Input {
                artifact: record.artifact_id.clone(),
                leaf: None,
            },
        );
    }
    if base.query_complete && !base.query_truncated {
        for selected_index in selected_indices {
            let index =
                usize::try_from(*selected_index).map_err(|_| super::lineage::Error::Unavailable)?;
            let record = base
                .query_records
                .get(index)
                .ok_or(super::lineage::Error::Unavailable)?;
            let dependencies = base
                .selected_dependencies
                .iter()
                .find(|(artifact, _)| artifact == &record.artifact_id)
                .ok_or(super::lineage::Error::Unavailable)?;
            let has_admitted_dependencies = dependencies.1.iter().all(|dependency| {
                inputs
                    .iter()
                    .any(|input| &input.artifact == dependency && input.leaf.is_some())
            });
            if has_admitted_dependencies {
                inputs[index].leaf = read_leaf(host, base, request, record)?;
            }
        }
    }
    for (record, input) in base.query_records.iter().zip(&mut inputs) {
        if input.leaf.is_some()
            && (!super::admission::source::check(host, request, record)?
                || super::invalidation::check(host, &base.query, core::slice::from_ref(record))
                    .is_err())
        {
            input.leaf = None;
        }
    }
    debug_assert_eq!(inputs.len(), base.query_records.len());
    Ok(inputs)
}

/// Run the accepted authoritative query and image, then inspect exact source
/// bytes only after fresh epoch-recorded and current admission. Restricted
/// audit captures the complete plan, while the returned view is coarse.
fn execute_plan<Host>(
    host: &mut Host,
    request: neural_stream_memory_ir_core::summary_zoom::Request,
    bounds: neural_stream_memory_ir_core::summary_zoom::coverage::Bounds,
) -> Result<neural_stream_memory_ir_core::summary_zoom::coverage::Plan, Error>
where
    Host: crate::query::RepositoryPort
        + crate::query::ReceiptPort
        + super::admission::AdmissionPort
        + super::lineage::SourcePort
        + AuditPort,
{
    // Reject integer limits before any scan, content read, or model call.
    if !valid_bounds(bounds, request.query.bounds.page_items) {
        return Err(Error::Plan(
            neural_stream_memory_ir_core::summary_zoom::coverage::Error::Bounds,
        ));
    }
    // Source admission is decided at the request's valid-time start; without
    // one no source can be admitted, so refuse before the query runs instead
    // of failing later as though an audit write had failed.
    if request.query.filters.valid_time.from.is_none() {
        return Err(Error::Plan(
            neural_stream_memory_ir_core::summary_zoom::coverage::Error::Input,
        ));
    }
    let query_request = request.query.clone();
    let response = super::execute(host, request).map_err(Error::Boundary)?;
    let base = &response.plan;
    let prepared = neural_stream_memory_ir_core::summary_zoom::coverage::prepare(base, bounds)
        .map_err(Error::Plan)?;
    let inputs = read_inputs(host, base, &query_request, prepared.selected_indices())
        .map_err(|_| Error::Audit)?;
    let plan = neural_stream_memory_ir_core::summary_zoom::coverage::complete(prepared, &inputs)
        .map_err(Error::Plan)?;
    host.record_coverage(&plan).map_err(|_| Error::Audit)?;
    Ok(plan)
}

/// Return only independently admitted leaves and grouping structure, never audit exclusions.
pub fn execute<Host>(
    host: &mut Host,
    request: neural_stream_memory_ir_core::summary_zoom::Request,
    bounds: neural_stream_memory_ir_core::summary_zoom::coverage::Bounds,
) -> Result<Response, Error>
where
    Host: crate::query::RepositoryPort
        + crate::query::ReceiptPort
        + super::admission::AdmissionPort
        + super::lineage::SourcePort
        + AuditPort,
{
    let mut plan = execute_plan(host, request, bounds)?;
    let view = if neural_stream_memory_ir_core::summary_zoom::coverage::visibility(&plan)
        == neural_stream_memory_ir_core::summary_zoom::coverage::Visibility::Available
    {
        View::Hierarchy {
            epoch: plan.epoch,
            nodes: core::mem::take(&mut plan.nodes),
            roots: core::mem::take(&mut plan.roots),
        }
    } else {
        View::Unavailable
    };
    Ok(Response { view })
}

/// Resolve one structural group to an actual published derived candidate.
/// The lookup artifact is not authority: only accepted inspect's freshly
/// admitted canonical candidate and receipts may occupy the group.
pub fn bind_published<Host>(
    host: &mut Host,
    binding: Binding<'_>,
) -> Result<neural_stream_memory_ir_core::summary_zoom::Candidate, super::lineage::Error>
where
    Host: super::admission::AdmissionPort
        + super::lineage::ContentPort
        + super::lineage::SourcePort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort
        + AuditPort,
{
    let plan = execute_plan(host, binding.request, binding.bounds)
        .map_err(|_| super::lineage::Error::Unavailable)?;
    // An unlocated exclusion might occupy this very interval; no filtered
    // principal may turn the group into a complete candidate.
    if plan
        .exclusions
        .iter()
        .any(|excluded| excluded.chronology.is_none())
    {
        return Err(super::lineage::Error::Unavailable);
    }
    let is_partial = plan.query_truncated || plan.truncated;
    let is_wrong_principal = binding.node_request.principal_identity != plan.principal
        || binding.source.request.principal_identity != plan.principal;
    let is_wrong_source = binding.source.policy.identity != plan.policy;
    if is_partial || is_wrong_principal || is_wrong_source {
        return Err(super::lineage::Error::Unavailable);
    }
    let candidate = super::lineage::inspect(
        host,
        binding.node_request,
        binding.node_policy,
        binding.source,
        binding.artifact,
    )?;
    neural_stream_memory_ir_core::summary_zoom::coverage::bind_candidate(
        &plan,
        binding.group_index,
        &candidate,
    )
    .map_err(|_| super::lineage::Error::Unavailable)?;
    debug_assert_eq!(candidate.policy, plan.policy);
    Ok(candidate)
}
