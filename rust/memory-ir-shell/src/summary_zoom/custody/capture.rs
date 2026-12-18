//! Only the authorized full lineage inspection can precede a candidate copy.
//! An inspection failure produces no new files; every copied byte stream is
//! independently rehashed and read back before returning a custody receipt.

/// Observed local publication locations, not a repository admission receipt.
pub struct Capture {
    /// Exact verified source locations, in canonical lineage order.
    pub sources: Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Exact candidate payload location.
    pub candidate: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact canonical manifest location.
    pub manifest: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Independently bounded recorded admission receipt location.
    pub admission_receipt: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Independently bounded repository receipt location.
    pub repository_receipt: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// The selected node, original sources and exact admitted candidate to copy.
pub struct CaptureRequest<'a> {
    /// Authorized candidate query at the requesting epoch.
    pub node: super::super::SourceSelection,
    /// Authorized complete original-source query.
    pub source: super::super::SourceSelection,
    /// Admitted candidate artifact from the authoritative repository.
    pub artifact: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Freshly observed current policy and trusted clock for this batch.
    pub current: neural_stream_memory_ir_core::summary_zoom::storage::Authority,
}

fn require_item(
    placement: &super::Placement,
    kind: super::Kind,
    bytes: &[u8],
) -> Result<neural_stream_memory_ir_core::summary_zoom::storage::Item, super::Error> {
    placement.item(kind, super::disk::digest(bytes))
}

fn verify_observed_content(
    observed: &super::super::ContentObservation<'_>,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    record: &neural_stream_memory_ir_query_core::query::Record,
    artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
) -> Result<(), super::Error> {
    let is_content_bound = observed.content.len() <= super::MAX_COPY_BYTES
        && observed.manifest.len() <= super::MAX_COPY_BYTES;
    if !is_content_bound {
        return Err(super::Error::Unavailable);
    }
    let is_content_matches = observed.artifact_id == *artifact
        && observed.content_identity == candidate.content
        && observed.manifest_identity == candidate.manifest;
    if !is_content_matches {
        return Err(super::Error::Unavailable);
    }
    let is_bytes_match = super::disk::digest(observed.content) == candidate.content
        && super::disk::digest(observed.manifest) == candidate.manifest;
    if !is_bytes_match {
        return Err(super::Error::Unavailable);
    }
    let inspected = super::super::lineage::inspection::content::verified_read(observed, record)
        .map_err(|_| super::Error::Unavailable)?;
    if inspected != *candidate {
        return Err(super::Error::Unavailable);
    }
    debug_assert_eq!(inspected.content, candidate.content);
    debug_assert_eq!(inspected.manifest, candidate.manifest);
    Ok(())
}

struct Bound {
    candidate: neural_stream_memory_ir_core::summary_zoom::Candidate,
    node_plan: neural_stream_memory_ir_query_core::query::Plan,
    source_plan: neural_stream_memory_ir_query_core::query::Plan,
    node_page: neural_stream_memory_ir_query_core::query::Page,
    source_page: neural_stream_memory_ir_query_core::query::Page,
    parents: Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

fn original_parents(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    placement: &super::Placement,
) -> Result<Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>, super::Error> {
    let mut parents = Vec::with_capacity(candidate.leaves.len());
    for leaf in &candidate.leaves {
        if !parents.contains(&leaf.source) {
            parents.push(leaf.source);
        }
    }
    if placement.sources.len() != parents.len() {
        return Err(super::Error::Unavailable);
    }
    debug_assert_eq!(parents.len(), placement.sources.len());
    Ok(parents)
}

fn inspected_batch<Host>(
    host: &mut Host,
    node: super::super::SourceSelection,
    source: super::super::SourceSelection,
    artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
    placement: &super::Placement,
) -> Result<Bound, super::Error>
where
    Host: super::super::admission::AdmissionPort
        + super::super::ContentPort
        + super::super::SourcePort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
{
    let candidate = super::super::lineage::inspect(
        host,
        node.request.clone(),
        node.policy,
        super::super::SourceSelection {
            request: source.request.clone(),
            policy: source.policy,
        },
        artifact,
    )
    .map_err(|_| super::Error::Unavailable)?;
    let node_plan = neural_stream_memory_ir_query_core::query::plan(node.request, node.policy)
        .map_err(|_| super::Error::Unavailable)?;
    let source_plan =
        neural_stream_memory_ir_query_core::query::plan(source.request, source.policy)
            .map_err(|_| super::Error::Unavailable)?;
    let node_page =
        crate::query::flow::execute_plan(host, &node_plan, crate::query::Source::Authoritative)
            .map_err(|_| super::Error::Unavailable)?
            .page;
    let source_page =
        crate::query::flow::execute_plan(host, &source_plan, crate::query::Source::Authoritative)
            .map_err(|_| super::Error::Unavailable)?
            .page;
    let is_node_complete = node_page.complete && !node_page.truncated;
    let is_sources_complete = source_page.complete
        && !source_page.truncated
        && source_page.records.len() == candidate.leaves.len();
    if !is_node_complete || !is_sources_complete {
        return Err(super::Error::Unavailable);
    }
    if node_page
        .records
        .iter()
        .filter(|row| &row.artifact_id == artifact && row.content_identity == candidate.content)
        .count()
        != 1
    {
        return Err(super::Error::Unavailable);
    }
    let is_sources_match = source_page
        .records
        .iter()
        .map(|row| row.content_identity)
        .eq(candidate.leaves.iter().map(|leaf| leaf.source));
    if !is_sources_match || candidate.epoch != source_plan.epoch {
        return Err(super::Error::Unavailable);
    }
    let parents = original_parents(&candidate, placement)?;
    debug_assert_eq!(parents.len(), placement.sources.len());
    debug_assert_eq!(source_page.records.len(), candidate.leaves.len());
    for record in &source_page.records {
        super::census::verified_source_bytes(host, &source_plan, record, placement)?;
    }
    Ok(Bound {
        candidate,
        node_plan,
        source_plan,
        node_page,
        source_page,
        parents,
    })
}

fn verified_observation<'a, Host: super::super::ContentPort>(
    host: &'a mut Host,
    batch: &Bound,
    artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
    placement: &super::Placement,
) -> Result<(super::super::ContentObservation<'a>, Vec<u8>, Vec<u8>), super::Error> {
    let node_record = batch
        .node_page
        .records
        .iter()
        .find(|row| &row.artifact_id == artifact && row.content_identity == batch.candidate.content)
        .ok_or(super::Error::Unavailable)?;
    let observed = super::super::ContentPort::read_content(host, &batch.node_plan, node_record)
        .map_err(|_| super::Error::Unavailable)?;
    let admission = super::writer::receipt_bytes(observed.admission)?;
    let repository = super::writer::receipt_bytes(observed.repository)?;
    verify_observed_content(&observed, &batch.candidate, node_record, artifact)?;
    for (kind, bytes) in [
        (super::Kind::Candidate, observed.content),
        (super::Kind::Manifest, observed.manifest),
        (super::Kind::AdmissionReceipt, admission.as_slice()),
        (super::Kind::RepositoryReceipt, repository.as_slice()),
    ] {
        require_item(placement, kind, bytes)?;
    }
    debug_assert_eq!(observed.content_identity, batch.candidate.content);
    debug_assert_eq!(observed.manifest_identity, batch.candidate.manifest);
    Ok((observed, admission, repository))
}

/// Inspect Published admission, committed canonical payload and manifest,
/// complete immutable sources, current descendant authority and graph first.
/// This is private custody, NOT a second atomic commit or canonical repository.
pub fn persist_from_authorized_read<Host>(
    store: &mut super::GovernedStore,
    host: &mut Host,
    request: CaptureRequest<'_>,
    placement: &super::Placement,
    authority: &mut impl super::CurrentWriteAuthority,
) -> Result<Capture, super::Error>
where
    Host: super::super::admission::AdmissionPort
        + super::super::ContentPort
        + super::super::SourcePort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
{
    let CaptureRequest {
        node,
        source,
        artifact,
        current,
    } = request;
    if placement.is_current(current).is_none() {
        return Err(super::Error::Unavailable);
    }
    let batch = inspected_batch(host, node, source, artifact, placement)?;
    let (observed, admission, repository) =
        verified_observation(host, &batch, artifact, placement)?;
    let Bound {
        candidate,
        source_plan,
        source_page,
        parents,
        ..
    } = batch;
    debug_assert_eq!(parents.len(), placement.sources.len());
    // The second read is independently validated, not trusted just because
    // the earlier full-source inspection succeeded. No atomic commit is claimed.
    let commit_epoch = observed.epoch.content_identity();
    let source_epoch = candidate.epoch.content_identity();
    let mut publish = |kind, bytes| {
        store.publish_authorized(
            super::writer::CopyToPublish {
                kind,
                artifact,
                epoch: commit_epoch,
                item: require_item(placement, kind, bytes)?,
                parents: &parents,
                bytes,
            },
            placement,
            current,
            authority,
        )
    };
    let candidate_location = publish(super::Kind::Candidate, observed.content)?;
    let manifest_location = publish(super::Kind::Manifest, observed.manifest)?;
    let admission_receipt = publish(super::Kind::AdmissionReceipt, &admission)?;
    let repository_receipt = publish(super::Kind::RepositoryReceipt, &repository)?;
    let sources = super::census::publish_source_streams(
        store,
        host,
        super::census::SourcePublication {
            plan: &source_plan,
            page: &source_page,
            epoch: source_epoch,
            placement,
            current,
        },
        authority,
    )?;
    debug_assert_eq!(sources.len(), source_page.records.len());
    Ok(Capture {
        sources,
        candidate: candidate_location,
        manifest: manifest_location,
        admission_receipt,
        repository_receipt,
    })
}
