pub(super) enum Classification<'a> {
    New,
    Exact(&'a super::model::PriorFacts),
    Conflicting,
    Duplicate,
    DistinctDuplicate(neural_stream_memory_ir_contracts_core::ArtifactId),
}

pub(super) fn classify(command: &super::model::AdmitEvidenceCommand) -> Classification<'_> {
    debug_assert!(command.prior_admissions.len() <= usize::from(u16::MAX));
    debug_assert!(!command.artifact_id.as_str().is_empty());
    if let Some(prior) = command
        .prior_admissions
        .iter()
        .find(|prior| prior.idempotency_identity == command.idempotency_identity)
    {
        if exact_request(command, prior) {
            return Classification::Exact(prior);
        }
        return Classification::Conflicting;
    }
    let mut has_duplicate = false;
    let mut distinct: Option<neural_stream_memory_ir_contracts_core::ArtifactId> = None;
    for prior in command
        .prior_admissions
        .iter()
        .filter(|prior| prior.content_identity == command.content_identity)
    {
        if same_context(command, prior) {
            has_duplicate = true;
        } else if prior.outcome == super::model::PriorOutcome::Accepted
            && prior.artifact_id != command.artifact_id
            && distinct
                .as_ref()
                .is_none_or(|artifact| prior.artifact_id < *artifact)
        {
            distinct = Some(prior.artifact_id.clone());
        }
    }
    if has_duplicate {
        Classification::Duplicate
    } else if let Some(artifact_id) = distinct {
        Classification::DistinctDuplicate(artifact_id)
    } else {
        Classification::New
    }
}

pub(super) fn exact_request(
    command: &super::model::AdmitEvidenceCommand,
    prior: &super::model::PriorFacts,
) -> bool {
    command.admission_identity == prior.admission_identity
        && command.artifact_id == prior.artifact_id
        && same_context(command, prior)
}

pub(super) fn same_context(
    command: &super::model::AdmitEvidenceCommand,
    prior: &super::model::PriorFacts,
) -> bool {
    command.role == prior.role
        && command.content_identity == prior.content_identity
        && command.source.source_identity == prior.source_identity
        && command.provenance_identity == prior.provenance_identity
        && command.time.temporal_identity == prior.temporal_identity
}
