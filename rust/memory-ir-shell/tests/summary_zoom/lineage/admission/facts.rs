use neural_stream_memory_ir_shell::summary_zoom::admission::AdmissionPort;

type Host = super::super::super::ingestion_support::TestHost;
type TestResult = Result<(), &'static str>;

pub(super) fn source_content(
    host: &Host,
    artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    host.source_records
        .iter()
        .find(|row| &row.artifact_id == artifact)
        .map_or(super::super::super::support::id(77), |row| {
            row.content_identity
        })
}

fn observed_fact(
    host: &mut Host,
    name: &str,
    phase: neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot,
) -> Result<neural_stream_memory_ir_core::summary_zoom::admission::Facts, &'static str> {
    let artifact =
        neural_stream_memory_ir_contracts_core::ArtifactId::parse(name).map_err(|_| "artifact")?;
    let content = source_content(host, &artifact);
    host.observe(
        neural_stream_memory_ir_shell::summary_zoom::admission::Target {
            artifact: &artifact,
            content,
            is_node: name == "derived-note" || name == "generated-a",
        },
        phase,
        super::super::super::support::id(3),
    )
    .map_err(|_| "base fact")
}

fn override_fact(
    host: &mut Host,
    name: &str,
    phase: neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot,
    change: impl FnOnce(&mut neural_stream_memory_ir_core::summary_zoom::admission::Facts),
) -> TestResult {
    let mut fact = observed_fact(host, name, phase)?;
    change(&mut fact);
    host.admission_overrides
        .push((name.to_string(), phase, fact));
    Ok(())
}

pub(super) fn denied_creation(
    host: &mut Host,
    request: neural_stream_memory_ir_shell::ingestion::AdmissionRequest,
    source: neural_stream_memory_ir_query_core::query::Request,
    policy: neural_stream_memory_ir_query_core::query::Policy,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> TestResult {
    let before_reads = host.source_reads;
    let result = neural_stream_memory_ir_shell::summary_zoom::admit(
        host,
        request,
        neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
            request: source,
            policy,
        },
        candidate,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    );
    assert!(matches!(
        result,
        Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable)
    ));
    assert_eq!(host.source_reads, before_reads);
    assert_eq!(host.atomic_calls, 0);
    assert!(
        host.admission_audit
            .last()
            .is_some_and(|decision| !decision.exclusions.is_empty())
    );
    let exact = host
        .admission_audit
        .last()
        .and_then(|decision| decision.exclusions.first())
        .ok_or("denied fact missing restricted audit identity")?;
    let is_bound = exact.content == candidate.content
        || candidate
            .leaves
            .iter()
            .any(|leaf| leaf.source == exact.content);
    assert!(is_bound);
    Ok(())
}

mod creation;
mod generation;
mod readback;
