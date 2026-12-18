//! Accepted evidence admission, atomic canonical storage and authorized readback.

mod canonical;
mod verification;

use super::model::SourcePort;

pub(super) fn require_authorized_content(
    plan: &neural_stream_memory_ir_query_core::query::Plan,
) -> Result<(), super::model::Error> {
    if !plan
        .filters
        .fields
        .contains(&neural_stream_memory_ir_query_core::query::Field::Content)
        || !plan
            .filters
            .fields
            .contains(&neural_stream_memory_ir_query_core::query::Field::Provenance)
    {
        return Err(super::model::Error::Binding);
    }
    Ok(())
}

fn check_derivation<Host: super::super::admission::AdmissionPort>(
    host: &mut Host,
    request: &crate::ingestion::AdmissionRequest,
    source: &SourceSelection,
    records: &[neural_stream_memory_ir_query_core::query::Record],
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> Result<(), super::model::Error> {
    let effective_sensitivity = super::super::admission::check(
        host,
        &source.request,
        super::super::admission::EpochBinding {
            node: request.command.repository_parent,
            descendants: candidate.epoch,
            is_prospective_node: true,
        },
        super::super::admission::Target {
            artifact: &request.command.artifact_id,
            content: candidate.content,
            is_node: true,
        },
        records,
    )?;
    super::super::admission::check_publication(
        host,
        effective_sensitivity,
        matches!(
            request.command.sensitivity,
            neural_stream_memory_ir_core::admission::SensitivityFacts::Restricted
                | neural_stream_memory_ir_core::admission::SensitivityFacts::SecretDetected { .. }
        ),
        candidate.content,
    )?;
    debug_assert_eq!(records.len(), candidate.leaves.len());
    debug_assert!(effective_sensitivity <= source.request.filters.sensitivity_ceiling);
    Ok(())
}

/// Authorized source query used independently of candidate admission or readback.
#[derive(Clone)]
pub struct SourceSelection {
    /// Epoch-bound source query with content and provenance fields.
    pub request: neural_stream_memory_ir_query_core::query::Request,
    /// Reviewed source query policy.
    pub policy: neural_stream_memory_ir_query_core::query::Policy,
}

/// Validate a model-derived candidate, admit it, and atomically commit canonical
/// bytes; no generated role grants source or effect authority.
pub fn admit<Host>(
    host: &mut Host,
    request: crate::ingestion::AdmissionRequest,
    source: SourceSelection,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    proposed: neural_stream_memory_ir_core::summary_zoom::ProposedRole,
) -> Result<crate::ingestion::AdmissionOutcome, super::model::Error>
where
    Host: super::super::admission::AdmissionPort
        + SourcePort
        + super::model::ContentPort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort
        + crate::ingestion::QuarantinePort
        + crate::ingestion::RedactionPort
        + crate::ingestion::AdmissionReceiptPort
        + crate::commit::StatePort
        + crate::commit::AtomicCommitPort
        + crate::commit::AuthorityPort
        + crate::commit::ActivePointerPort
        + crate::commit::ReceiptPort,
{
    admit_checked(
        host,
        request,
        source,
        candidate,
        AdmissionIntent {
            node: None,
            proposed,
        },
    )
    .map_err(|error| match error {
        super::model::Error::Query(_)
        | super::model::Error::Content
        | super::model::Error::Lineage(
            neural_stream_memory_ir_core::summary_zoom::Failure::Children
            | neural_stream_memory_ir_core::summary_zoom::Failure::Source
            | neural_stream_memory_ir_core::summary_zoom::Failure::Coverage,
        ) => super::model::Error::Unavailable,
        other => other,
    })
}

/// The prospective node query supplies current, independent child-node
/// authority. Its future epoch never authorizes a child by itself.
pub(crate) fn admit_bound<Host>(
    host: &mut Host,
    request: crate::ingestion::AdmissionRequest,
    source: SourceSelection,
    node: &SourceSelection,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> Result<crate::ingestion::AdmissionOutcome, super::model::Error>
where
    Host: super::super::admission::AdmissionPort
        + SourcePort
        + super::model::ContentPort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort
        + crate::ingestion::QuarantinePort
        + crate::ingestion::RedactionPort
        + crate::ingestion::AdmissionReceiptPort
        + crate::commit::StatePort
        + crate::commit::AtomicCommitPort
        + crate::commit::AuthorityPort
        + crate::commit::ActivePointerPort
        + crate::commit::ReceiptPort,
{
    admit_checked(
        host,
        request,
        source,
        candidate,
        AdmissionIntent {
            node: Some(node),
            proposed: neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
        },
    )
}

struct AdmissionIntent<'a> {
    node: Option<&'a SourceSelection>,
    proposed: neural_stream_memory_ir_core::summary_zoom::ProposedRole,
}

fn verified_plan(
    request: &crate::ingestion::AdmissionRequest,
    source: &SourceSelection,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    proposed: neural_stream_memory_ir_core::summary_zoom::ProposedRole,
) -> Result<neural_stream_memory_ir_query_core::query::Plan, super::model::Error> {
    if proposed != neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate
        || request.command.role
            != neural_stream_memory_ir_core::admission::EvidenceInputRole::DerivedSummary
    {
        return Err(super::model::Error::Lineage(
            neural_stream_memory_ir_core::summary_zoom::Failure::FalseRole,
        ));
    }
    if request.command.source.role != neural_stream_memory_ir_core::admission::SourceRole::Model
        || request.command.payload.family()
            != neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim
    {
        return Err(super::model::Error::Lineage(
            neural_stream_memory_ir_core::summary_zoom::Failure::FalseRole,
        ));
    }
    let plan =
        neural_stream_memory_ir_query_core::query::plan(source.request.clone(), source.policy)
            .map_err(|error| super::model::Error::Query(error.into()))?;
    require_authorized_content(&plan)?;
    if plan.epoch != candidate.epoch
        || candidate.policy != request.command.policy_identity
        || candidate
            .generation
            .as_ref()
            .map_or(candidate.epoch, |record| record.repository_parent)
            != request.command.repository_parent
    {
        return Err(super::model::Error::Binding);
    }
    if candidate.authority != request.command.authority.decision_identity
        || candidate.authority != plan.authority_decision_identity
    {
        return Err(super::model::Error::Binding);
    }
    debug_assert_eq!(candidate.policy, request.command.policy_identity);
    debug_assert_eq!(candidate.authority, plan.authority_decision_identity);
    Ok(plan)
}

fn admit_checked<Host>(
    host: &mut Host,
    request: crate::ingestion::AdmissionRequest,
    source: SourceSelection,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    intent: AdmissionIntent<'_>,
) -> Result<crate::ingestion::AdmissionOutcome, super::model::Error>
where
    Host: super::super::admission::AdmissionPort
        + SourcePort
        + super::model::ContentPort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort
        + crate::ingestion::QuarantinePort
        + crate::ingestion::RedactionPort
        + crate::ingestion::AdmissionReceiptPort
        + crate::commit::StatePort
        + crate::commit::AtomicCommitPort
        + crate::commit::AuthorityPort
        + crate::commit::ActivePointerPort
        + crate::commit::ReceiptPort,
{
    let plan = verified_plan(&request, &source, candidate, intent.proposed)?;
    let response =
        crate::query::flow::execute_plan(host, &plan, crate::query::Source::Authoritative)
            .map_err(super::model::Error::Query)?;
    let selected = verification::selected_records(candidate, &response.page)?;
    let admission = verification::ObservedAdmission {
        source: &source,
        candidate,
        plan: &plan,
        records: verification::ObservedRecords::from_selection(&response.page, selected.as_deref()),
    };
    verification::verify_observed(host, &request, intent, admission)?;
    publish_checked(host, request, admission)
}

fn publish_checked<Host>(
    host: &mut Host,
    request: crate::ingestion::AdmissionRequest,
    admission: verification::ObservedAdmission<'_>,
) -> Result<crate::ingestion::AdmissionOutcome, super::model::Error>
where
    Host: super::super::admission::AdmissionPort
        + super::super::invalidation::GraphPort
        + crate::ingestion::QuarantinePort
        + crate::ingestion::RedactionPort
        + crate::ingestion::AdmissionReceiptPort
        + crate::commit::StatePort
        + crate::commit::AtomicCommitPort
        + crate::commit::AuthorityPort
        + crate::commit::ActivePointerPort
        + crate::commit::ReceiptPort,
{
    let verification::ObservedAdmission {
        source,
        candidate,
        plan,
        records,
    } = admission;
    let write = canonical::write(&request, candidate)?;
    check_derivation(host, &request, source, records.records, candidate)?;
    super::super::invalidation::check(host, plan, &records.page.records)?;
    crate::ingestion::execute(host, request.with_canonical(write))
        .map_err(super::model::Error::Admission)
}
