#[path = "denial/receipt.rs"]
mod receipt;
#[path = "denial/request.rs"]
mod request;
#[cfg(test)]
#[path = "denial/tests.rs"]
mod tests;

use super::*;
type ArtifactReference = neural_stream_memory_ir_contracts_core::contracts::ArtifactReference;
type DomainText = neural_stream_memory_ir_contracts_core::contracts::DomainText;
type PayloadDraft = neural_stream_memory_ir_contracts_core::contracts::PayloadDraft;
type ProposedRole = neural_stream_memory_ir_core::summary_zoom::ProposedRole;
type LineageFailure = neural_stream_memory_ir_core::summary_zoom::Failure;
type AdmissionError = super::super::super::lineage::Error;

pub(super) struct Forgery<'a> {
    pub case: &'a Case,
    pub config: &'a super::super::host::Config,
    pub source: crate::summary_zoom::SourceSelection,
    pub page: &'a neural_stream_memory_ir_query_core::query::Page,
    pub candidate: &'a mut neural_stream_memory_ir_core::summary_zoom::Candidate,
    pub bytes: &'a [u8],
    pub name: &'a str,
    pub role: neural_stream_memory_ir_core::summary_zoom::ProposedRole,
}

pub(super) fn rejected_forged_admission(
    host: &mut Repository,
    forgery: Forgery<'_>,
) -> Result<(), Failure> {
    let before = receipt::Before::capture(host)?;
    let artifact = ArtifactId::parse(format!(
        "{}-r{}-{}",
        forgery.case.family_id, forgery.case.row_index, forgery.name
    ))
    .map_err(|_| Failure::Invalid("forged node artifact invalid"))?;
    let parent = before.initial_epoch;
    let next = neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
        super::super::authority::label(
            forgery.case,
            &format!("forged-{}-publication", forgery.name),
        ),
    );
    let role = forgery.role;
    perform_forged_rejection(host, forgery, &artifact, parent, next)?;
    before.check(host, &artifact, next, role)
}

fn perform_forged_rejection(
    host: &mut Repository,
    mut forgery: Forgery<'_>,
    artifact: &ArtifactId,
    parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    next: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> Result<(), Failure> {
    let (request, omitted_payload) = assemble_forged_request(&mut forgery, artifact, parent, next)?;
    let rejected = Rejection {
        config: forgery.config,
        source: forgery.source,
        page: forgery.page,
        candidate: forgery.candidate,
        artifact,
        parent,
        next,
        role: forgery.role,
        request,
        omitted_payload,
    };
    reserve_and_check(host, &rejected)?;
    admit_and_reject(host, rejected)
}

fn assemble_forged_request(
    forgery: &mut Forgery<'_>,
    artifact: &ArtifactId,
    parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    next: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> Result<(crate::ingestion::AdmissionRequest, Option<Vec<u8>>), Failure> {
    let (payload, canonical_bytes) = forge_payload(forgery.candidate, forgery.bytes)?;
    let omitted_payload = (forgery.name == "omitted-child").then_some(canonical_bytes);
    let request = request::assemble(request::Inputs {
        config: forgery.config,
        artifact,
        parent,
        next,
        candidate: &*forgery.candidate,
        payload,
    })?;
    Ok((request, omitted_payload))
}

fn forge_payload(
    candidate: &mut neural_stream_memory_ir_core::summary_zoom::Candidate,
    bytes: &[u8],
) -> Result<
    (
        neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
        Vec<u8>,
    ),
    Failure,
> {
    candidate.manifest = super::super::super::lineage::codec::digest(
        &super::super::super::lineage::canonical_manifest(candidate)
            .map_err(|_| Failure::Invalid("forged lineage manifest invalid"))?,
    );
    let references = reference_roster(candidate);
    let text = std::str::from_utf8(bytes)
        .map_err(|_| Failure::Invalid("forged candidate content not UTF-8"))?;
    let payload = admitted_claim(candidate, text, references)?;
    let packed = crate::kamacite::families::canonical_payload(&payload)
        .map_err(|_| Failure::Invalid("forged candidate canonical payload invalid"))?;
    candidate.content = super::super::super::lineage::codec::digest(&packed.canonical_preserves);
    Ok((payload, packed.canonical_preserves))
}

fn admitted_claim(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    text: &str,
    references: Vec<ArtifactReference>,
) -> Result<neural_stream_memory_ir_contracts_core::contracts::MemoryPayload, Failure> {
    neural_stream_memory_ir_contracts_core::contracts::admit_candidate_claim(PayloadDraft {
        schema_version: neural_stream_memory_ir_contracts_core::contracts::PAYLOAD_SCHEMA_VERSION,
        content: DomainText::parse("forged candidate text", text)
            .map_err(|_| Failure::Invalid("forged candidate content invalid"))?,
        inputs: Vec::new(),
        references,
        evidence_kind: None,
        attachment_identity: Some(candidate.manifest),
    })
    .map_err(|_| Failure::Invalid("forged candidate payload invalid"))
}

/// The references the forged claim carries: exactly those generation writes
/// and readback requires, so leaves that share a source name it once.
fn reference_roster(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> Vec<ArtifactReference> {
    super::super::super::lineage::codec::candidate_references(candidate)
        .into_keys()
        .collect()
}

struct Rejection<'a> {
    config: &'a super::super::host::Config,
    source: crate::summary_zoom::SourceSelection,
    page: &'a neural_stream_memory_ir_query_core::query::Page,
    candidate: &'a neural_stream_memory_ir_core::summary_zoom::Candidate,
    artifact: &'a ArtifactId,
    parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    next: neural_stream_memory_ir_store_core::store::EpochIdentity,
    role: neural_stream_memory_ir_core::summary_zoom::ProposedRole,
    request: crate::ingestion::AdmissionRequest,
    omitted_payload: Option<Vec<u8>>,
}

fn admit_and_reject(host: &mut Repository, rejected: Rejection<'_>) -> Result<(), Failure> {
    let Rejection {
        source,
        candidate,
        artifact,
        role,
        request,
        omitted_payload,
        ..
    } = rejected;
    if role == ProposedRole::DerivedCandidate {
        let manifest = super::super::super::lineage::canonical_manifest(candidate)
            .map_err(|_| Failure::Invalid("omitted-child draft manifest unavailable"))?;
        host.record_omitted_manifest(&manifest, candidate.manifest)
            .map_err(|_| Failure::Invalid("omitted-child draft manifest not durable"))?;
        let bytes = omitted_payload.ok_or(Failure::Invalid("omitted-child payload unavailable"))?;
        host.record_omitted_payload(&bytes, candidate.content)
            .map_err(|_| Failure::Invalid("omitted-child payload not durable"))?;
    }
    let rejected = super::super::super::lineage::admit(host, request, source, candidate, role);
    let reason = rejection_reason(role, rejected)?;
    host.record_forged_rejection(artifact, candidate.content, reason)
        .map_err(|_| Failure::Invalid("forged admission denial audit not durable"))?;
    host.abandon_reservation()
        .map_err(|_| Failure::Invalid("forged reservation not discarded"))?;
    Ok(())
}

fn rejection_reason(
    role: ProposedRole,
    rejected: Result<crate::ingestion::AdmissionOutcome, AdmissionError>,
) -> Result<&'static str, Failure> {
    if let (ProposedRole::VerifiedClaim, Err(AdmissionError::Lineage(LineageFailure::FalseRole))) =
        (&role, &rejected)
    {
        return Ok("false-verified-role");
    }
    if let (ProposedRole::DerivedCandidate, Err(AdmissionError::Unavailable)) = (&role, &rejected) {
        return Ok("incomplete-source-coverage");
    }
    Err(Failure::Invalid(
        "forged candidate escaped governed admission",
    ))
}

fn reserve_and_check(host: &mut Repository, rejected: &Rejection<'_>) -> Result<(), Failure> {
    reserve_prospective_node(host, rejected)?;
    check_prospective_node(host, rejected)
}

fn reserve_prospective_node(
    host: &mut Repository,
    rejected: &Rejection<'_>,
) -> Result<(), Failure> {
    let recorded =
        super::super::super::admission::AdmissionPort::epoch_record_time(host, rejected.parent)
            .map_err(|_| Failure::Invalid("forged control parent record time unavailable"))?;
    host.reserve_node(super::super::authority::node_rights(
        rejected.config,
        rejected.artifact.clone(),
        rejected.candidate.content,
        super::super::authority::NodeTimeline {
            parent: rejected.parent,
            parent_recorded_minute: recorded,
            next: rejected.next,
            next_recorded_minute: rejected.config.current_minute,
        },
    ))
    .map_err(|_| Failure::Invalid("forged control prospective reservation refused"))
}

fn check_prospective_node(host: &mut Repository, rejected: &Rejection<'_>) -> Result<(), Failure> {
    // Prove independent current/recorded node and complete-source authority.
    // This persists a private audit, but never makes the draft an observation.
    super::super::super::admission::check(
        host,
        &rejected.source.request,
        super::super::super::admission::EpochBinding {
            node: rejected.parent,
            descendants: rejected.candidate.epoch,
            is_prospective_node: true,
        },
        super::super::super::admission::Target {
            artifact: rejected.artifact,
            content: rejected.candidate.content,
            is_node: true,
        },
        &rejected.page.records,
    )
    .map_err(|_| Failure::Invalid("forged control prospective authority unavailable"))?;
    Ok(())
}
