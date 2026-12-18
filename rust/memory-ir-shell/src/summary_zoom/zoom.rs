//! Snapshot-bound source zoom: inspection supplies all authority and exact bytes.

#[path = "zoom/identity.rs"]
mod identity;
#[path = "zoom/inspection.rs"]
mod inspection;
#[path = "zoom/selection.rs"]
mod selection;
pub use selection::execute_fixed;

/// Request scope; a cursor is a binding, never an authority token.
pub struct Request<'a> {
    /// Fresh query for the published candidate's committed epoch.
    pub node_request: neural_stream_memory_ir_query_core::query::Request,
    /// Reviewed candidate query policy.
    pub node_policy: neural_stream_memory_ir_query_core::query::Policy,
    /// Fresh source query for the candidate's original immutable epoch.
    pub source: super::SourceSelection,
    /// Lookup identity of the stored node, not a grant.
    pub artifact: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Explicit page and complete-verification limits.
    pub bounds: neural_stream_memory_ir_core::summary_zoom::zoom::Bounds,
    /// Previous bound page; absent for page one.
    pub continuation: Option<neural_stream_memory_ir_core::summary_zoom::zoom::Cursor>,
}

/// One fully verified exact immutable span, never generated summary text.
#[derive(Debug, Eq, PartialEq)]
pub struct Span {
    /// Original immutable source and child metadata.
    pub leaf: neural_stream_memory_ir_core::summary_zoom::RawLeaf,
    /// Verified bytes from the exact half-open source span.
    pub bytes: Vec<u8>,
}

/// Principal response; a denied request has no count, position or continuation.
#[derive(Debug, Eq, PartialEq)]
pub enum Response {
    /// Same coarse response for missing, withheld, corrupt or unauthorized sources.
    Unavailable,
    /// Authorized bounded page, after successful restricted audit.
    Page {
        /// Original immutable source epoch.
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
        /// Exact spans in the candidate's leaf order (ascending indices into
        /// `Candidate::leaves`, the authoritative query's order), not sorted by
        /// time; each `leaf.chronology` carries its source's chronology key.
        spans: Vec<Span>,
        /// Next page boundary, if any.
        continuation: Option<neural_stream_memory_ir_core::summary_zoom::zoom::Cursor>,
    },
}

/// Restricted audit facts; never publish this record as a principal response.
pub struct Audit<'a> {
    /// Node lookup identity.
    pub artifact: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Bound principal identity.
    pub principal: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact candidate repository epoch requested, not an active pointer.
    pub node_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Exact immutable source epoch requested.
    pub source_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Reviewed source policy identity.
    pub policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Applied page and complete-inspection limits.
    pub bounds: neural_stream_memory_ir_core::summary_zoom::zoom::Bounds,
    /// Exact observed canonical candidate after full readback, if admitted.
    pub candidate: Option<&'a neural_stream_memory_ir_core::summary_zoom::Candidate>,
    /// Exact observed and verified selected child/source spans, if admitted.
    pub leaves: &'a [neural_stream_memory_ir_core::summary_zoom::RawLeaf],
    /// Whether full node and descendant admission and source verification succeeded.
    pub admitted: bool,
}

/// Application-owned restricted audit channel; failure prevents any page or response.
pub trait AuditPort {
    /// Record the observed authorization outcome before returning to a principal.
    fn record_zoom(&mut self, audit: &Audit<'_>) -> Result<(), super::lineage::Error>;
}

/// Only an audit failure is distinct from a coarse principal-facing denial.
#[derive(Debug)]
pub enum Error {
    /// Restricted audit write was not observed.
    Audit,
}

/// Inspect the entire canonical candidate and each descendant under fresh current
/// and epoch-recorded admission on every page. All full-source reads (including
/// verification of unselected descendants) are charged upfront at the port's
/// 4 MiB ceiling per leaf; selected spans are reused, not read a second time.
pub fn execute<Host>(host: &mut Host, request: Request<'_>) -> Result<Response, Error>
where
    Host: super::admission::AdmissionPort
        + super::ContentPort
        + super::SourcePort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort
        + AuditPort,
{
    let result = inspection::inspect_page(host, &request);
    let admitted = result
        .as_ref()
        .filter(|(_, bytes, plan)| bytes.len() == plan.indices.len());
    let leaves = admitted.and_then(|(candidate, _, plan)| {
        let start = usize::from(*plan.indices.first()?);
        candidate
            .leaves
            .get(start..start.saturating_add(plan.indices.len()))
    });
    let is_admitted = admitted.is_some() && leaves.is_some();
    host.record_zoom(&Audit {
        artifact: request.artifact,
        principal: request.node_request.principal_identity,
        node_epoch: request.node_request.epoch,
        source_epoch: request.source.request.epoch,
        policy: request.source.request.policy_identity,
        bounds: request.bounds,
        candidate: if is_admitted {
            admitted.map(|(candidate, _, _)| candidate)
        } else {
            None
        },
        leaves: leaves.unwrap_or(&[]),
        admitted: is_admitted,
    })
    .map_err(|_| Error::Audit)?;
    let Some((candidate, bytes, plan)) = result else {
        return Ok(Response::Unavailable);
    };
    if !is_admitted {
        return Ok(Response::Unavailable);
    }
    debug_assert_eq!(bytes.len(), plan.indices.len());
    debug_assert!(!plan.indices.is_empty());
    let spans = plan
        .indices
        .iter()
        .zip(bytes)
        .map(|(index, bytes)| Span {
            leaf: candidate.leaves[usize::from(*index)].clone(),
            bytes,
        })
        .collect();
    let continuation = plan.next_index.map(|next_index| {
        neural_stream_memory_ir_core::summary_zoom::zoom::Cursor {
            identity: identity::encode(&request, &candidate, next_index),
            next_index,
            last_leaf: candidate.leaves[usize::from(next_index.saturating_sub(1))].clone(),
        }
    });
    Ok(Response::Page {
        epoch: candidate.epoch,
        spans,
        continuation,
    })
}
