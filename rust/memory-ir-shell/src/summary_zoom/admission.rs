//! Fresh application-owned admission before any source bytes, model input, or
//! returned candidate. The port must consult authoritative epoch-recorded and
//! current policy/retention observations; a stored manifest is never a grant.

/// An exact target looked up by the shell, never emitted on an unavailable response.
#[derive(Clone, Copy)]
pub struct Target<'a> {
    /// The repository artifact to resolve independently of model output.
    pub artifact: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Expected canonical identity for stored content, or reserved draft
    /// identity for a prospective node that has not been persisted.
    pub content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether this is the candidate summary node rather than a raw descendant.
    pub is_node: bool,
}

/// Recorded policy at the bound immutable epoch, or policy effective now.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Snapshot {
    /// Historical snapshot; never substitute a current lookup for this observation.
    Recorded(neural_stream_memory_ir_store_core::store::EpochIdentity),
    /// Policy admission of a proposed new node. This does NOT assert that its
    /// content existed or was persisted in the historical repository.
    Prospective(neural_stream_memory_ir_store_core::store::EpochIdentity),
    /// Fresh current authorization, use, retention, and dependency decision.
    Current,
}

/// Authoritative application adapter. Missing/unknown facts must fail closed.
/// `Current` must not be reconstructed from an epoch snapshot or the candidate.
pub trait AdmissionPort {
    /// Authoritative as-of record-time receipt for this immutable epoch.
    /// Must not be reconstructed from fresh current authority observation time.
    fn epoch_record_time(
        &mut self,
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    ) -> Result<i64, super::lineage::Error>;
    /// Independently reviewed source-use/purpose/retention policy identity
    /// effective for this target and temporal observation. It is NOT the
    /// repository query policy or candidate compiler/admission policy.
    fn policy_identity(
        &mut self,
        target: Target<'_>,
        snapshot: Snapshot,
        principal: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, super::lineage::Error>;
    /// Observe an exact node/source under this authenticated principal.
    fn observe(
        &mut self,
        target: Target<'_>,
        snapshot: Snapshot,
        principal: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<neural_stream_memory_ir_core::summary_zoom::admission::Facts, super::lineage::Error>;

    /// Store exact identities and denials solely in an authority-restricted
    /// audit channel. A failure denies the operation; this never goes to a
    /// principal-facing response.
    fn record_audit(
        &mut self,
        decision: &neural_stream_memory_ir_core::summary_zoom::admission::Decision,
    ) -> Result<(), super::lineage::Error>;
}

mod observations;
pub(crate) mod source;

/// Audit-only exact decision; never return it to an unprivileged principal.
/// A denied node stops before descendants are consulted to avoid leaking their
/// existence through work/counters. A denied descendant returns only the same
/// request-level unavailable result as a missing node.
pub(crate) struct EpochBinding {
    pub(crate) node: neural_stream_memory_ir_store_core::store::EpochIdentity,
    pub(crate) descendants: neural_stream_memory_ir_store_core::store::EpochIdentity,
    pub(crate) is_prospective_node: bool,
}

/// A derived summary may not be published as public when any bound source is
/// more restrictive. Redacted output alone is not a reviewed declassification
/// of source identities or summary meaning.
pub(crate) const fn permits_publication(
    effective: neural_stream_memory_ir_contracts_core::Sensitivity,
    is_declared_restricted: bool,
) -> bool {
    if matches!(
        effective,
        neural_stream_memory_ir_contracts_core::Sensitivity::Public
    ) {
        return true;
    }
    is_declared_restricted
}

fn publication_denial(
    effective: neural_stream_memory_ir_contracts_core::Sensitivity,
    node: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> neural_stream_memory_ir_core::summary_zoom::admission::Decision {
    neural_stream_memory_ir_core::summary_zoom::admission::Decision {
        visibility: neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Unavailable,
        exclusions: vec![
            neural_stream_memory_ir_core::summary_zoom::admission::Exclusion {
                content: node,
                reason: neural_stream_memory_ir_core::summary_zoom::admission::Reason::Sensitivity,
            },
        ],
        effective_sensitivity: effective,
    }
}

pub(crate) fn check_publication<Host: AdmissionPort>(
    host: &mut Host,
    effective: neural_stream_memory_ir_contracts_core::Sensitivity,
    is_declared_restricted: bool,
    node: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<(), super::lineage::Error> {
    if permits_publication(effective, is_declared_restricted) {
        return Ok(());
    }
    host.record_audit(&publication_denial(effective, node))
        .map_err(|_| super::lineage::Error::Unavailable)?;
    Err(super::lineage::Error::Unavailable)
}

fn epoch_cutoffs<Host: AdmissionPort>(
    host: &mut Host,
    binding: &EpochBinding,
) -> Result<(i64, i64), super::lineage::Error> {
    let record_time = host
        .epoch_record_time(binding.descendants)
        .map_err(|_| super::lineage::Error::Unavailable)?;
    let node_record_time = if binding.node == binding.descendants {
        record_time
    } else {
        host.epoch_record_time(binding.node)
            .map_err(|_| super::lineage::Error::Unavailable)?
    };
    Ok((record_time, node_record_time))
}

struct RequestTimes {
    record_time: i64,
    now: i64,
}

fn request_facts(
    request: &neural_stream_memory_ir_query_core::query::Request,
    times: RequestTimes,
) -> Result<neural_stream_memory_ir_core::summary_zoom::admission::Request, super::lineage::Error> {
    Ok(
        neural_stream_memory_ir_core::summary_zoom::admission::Request {
            principal: request.principal_identity,
            scope: request.filters.scope.clone(),
            ceiling: request
                .filters
                .sensitivity_ceiling
                .min(request.authority.sensitivity_ceiling),
            valid_at: request
                .filters
                .valid_time
                .from
                .ok_or(super::lineage::Error::Unavailable)?,
            record_time: times.record_time,
            now: times.now,
        },
    )
}

fn request_for<Host: AdmissionPort>(
    host: &mut Host,
    request: &neural_stream_memory_ir_query_core::query::Request,
    binding: &EpochBinding,
) -> Result<
    (
        neural_stream_memory_ir_core::summary_zoom::admission::Request,
        i64,
    ),
    super::lineage::Error,
> {
    let now = request
        .current_time
        .ok_or(super::lineage::Error::Unavailable)?;
    let (record_time, node_record_time) = epoch_cutoffs(host, binding)?;
    Ok((
        request_facts(request, RequestTimes { record_time, now })?,
        node_record_time,
    ))
}

pub(crate) fn check<Host: AdmissionPort>(
    host: &mut Host,
    request: &neural_stream_memory_ir_query_core::query::Request,
    binding: EpochBinding,
    node: Target<'_>,
    descendants: &[neural_stream_memory_ir_query_core::query::Record],
) -> Result<neural_stream_memory_ir_contracts_core::Sensitivity, super::lineage::Error> {
    let (core_request, node_record_time) = request_for(host, request, &binding)?;
    let record_time = core_request.record_time;
    let node = observations::item(
        host,
        node,
        observations::RecordedEpoch {
            identity: binding.node,
            record_time: node_record_time,
        },
        core_request.principal,
        binding.is_prospective_node,
    )
    .map_err(|_| super::lineage::Error::Unavailable)?;
    let node_decision = neural_stream_memory_ir_core::summary_zoom::admission::decide(
        &core_request,
        core::slice::from_ref(&node),
    );
    if node_decision.visibility
        != neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Available
    {
        host.record_audit(&node_decision)
            .map_err(|_| super::lineage::Error::Unavailable)?;
        return Err(super::lineage::Error::Unavailable);
    }
    let mut items = Vec::with_capacity(descendants.len().saturating_add(1));
    items.push(node);
    for record in descendants {
        items.push(
            observations::item(
                host,
                Target {
                    artifact: &record.artifact_id,
                    content: record.content_identity,
                    is_node: false,
                },
                observations::RecordedEpoch {
                    identity: binding.descendants,
                    record_time,
                },
                core_request.principal,
                false,
            )
            .map_err(|_| super::lineage::Error::Unavailable)?,
        );
    }
    let decision =
        neural_stream_memory_ir_core::summary_zoom::admission::decide(&core_request, &items);
    host.record_audit(&decision)
        .map_err(|_| super::lineage::Error::Unavailable)?;
    if decision.visibility
        != neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Available
    {
        return Err(super::lineage::Error::Unavailable);
    }
    debug_assert!(decision.exclusions.is_empty());
    debug_assert!(decision.effective_sensitivity <= core_request.ceiling);
    Ok(decision.effective_sensitivity)
}

/// Guard the node before canonical content is read, while descendant identities
/// are not yet available (the full check follows manifest decoding).
pub(crate) fn check_node<Host: AdmissionPort>(
    host: &mut Host,
    request: &neural_stream_memory_ir_query_core::query::Request,
    epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    node: Target<'_>,
) -> Result<(), super::lineage::Error> {
    check(
        host,
        request,
        EpochBinding {
            node: epoch,
            descendants: epoch,
            is_prospective_node: false,
        },
        node,
        &[],
    )
    .map(|_| ())
}
