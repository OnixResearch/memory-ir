pub(super) type TestResult<T> = Result<T, &'static str>;

fn identity(bytes: &[u8]) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *blake3::hash(bytes).as_bytes(),
    )
}

fn query_input() -> TestResult<(
    neural_stream_memory_ir_query_core::query::Request,
    neural_stream_memory_ir_query_core::query::Policy,
)> {
    let mut request = super::super::support::request()?.query;
    request.authority.decision_identity = super::super::support::id(8);
    request.authority.observed_at = 100;
    request.authority.valid_until = 200;
    request.current_time = Some(110);
    request.filters.fields = vec![
        neural_stream_memory_ir_query_core::query::Field::Identity,
        neural_stream_memory_ir_query_core::query::Field::Metadata,
        neural_stream_memory_ir_query_core::query::Field::Content,
        neural_stream_memory_ir_query_core::query::Field::Provenance,
    ];
    request.authority.allowed_fields = request.filters.fields.clone();
    request.policy_identity = super::super::support::id(40);
    let mut policy = super::super::support::query_policy();
    policy.max_fields = 4;
    Ok((request, policy))
}

pub(super) fn payload(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> TestResult<neural_stream_memory_ir_contracts_core::contracts::MemoryPayload> {
    payload_with_attachment(candidate, candidate.manifest)
}

pub(super) fn payload_with_attachment(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    attachment: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> TestResult<neural_stream_memory_ir_contracts_core::contracts::MemoryPayload> {
    let output = candidate
        .generation
        .as_ref()
        .map(|generation| core::str::from_utf8(&generation.output).map_err(|_| "model output utf8"))
        .transpose()?
        .unwrap_or("untrusted derived note");
    let mut references = Vec::with_capacity(
        candidate
            .leaves
            .len()
            .saturating_add(candidate.tests.len())
            .saturating_add(2),
    );
    for (index, leaf) in candidate.leaves.iter().enumerate() {
        if candidate.leaves[..index]
            .iter()
            .any(|prior| prior.source == leaf.source)
        {
            continue;
        }
        references.push(
            neural_stream_memory_ir_contracts_core::contracts::ArtifactReference::bind(
                neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Evidence,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
                leaf.source,
            ),
        );
    }
    references.push(
        neural_stream_memory_ir_contracts_core::contracts::ArtifactReference::bind(
            neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Compiler,
            neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::SymbolicRule,
            candidate.compiler_version,
        ),
    );
    references.push(
        neural_stream_memory_ir_contracts_core::contracts::ArtifactReference::bind(
            neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Policy,
            neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::SymbolicRule,
            candidate.policy,
        ),
    );
    for test in &candidate.tests {
        references.push(
            neural_stream_memory_ir_contracts_core::contracts::ArtifactReference::bind(
                neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Test,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
                *test,
            ),
        );
    }
    debug_assert!(!references.is_empty());
    neural_stream_memory_ir_contracts_core::contracts::admit_candidate_claim(
        neural_stream_memory_ir_contracts_core::contracts::PayloadDraft {
            schema_version: 1,
            content: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
                "fixture", output,
            )
            .map_err(|_| "content")?,
            inputs: Vec::new(),
            references,
            evidence_kind: None,
            attachment_identity: Some(attachment),
        },
    )
    .map_err(|_| "candidate payload")
}

pub(super) fn rebind_payload_with_attachment(
    candidate: &mut neural_stream_memory_ir_core::summary_zoom::Candidate,
    request: &mut neural_stream_memory_ir_shell::ingestion::AdmissionRequest,
    attachment: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> TestResult<()> {
    let payload = payload_with_attachment(candidate, attachment)?;
    candidate.content = identity(
        &neural_stream_memory_ir_shell::kamacite::families::project_payload(
            &payload,
            candidate.policy,
        )
        .map_err(|_| "candidate encode")?
        .canonical_preserves,
    );
    request.command.payload = payload;
    request.command.content_identity = candidate.content;
    request.command.provenance = candidate.children.clone();
    request.command.provenance_identity = candidate.manifest;
    request.repository.content_identity = candidate.content;
    Ok(())
}

fn bound_sources(
    host: &mut super::super::ingestion_support::TestHost,
    source_request: &neural_stream_memory_ir_query_core::query::Request,
    source_policy: neural_stream_memory_ir_query_core::query::Policy,
    only: Option<&str>,
    source_a_bytes: &[u8],
) -> TestResult<Vec<neural_stream_memory_ir_core::summary_zoom::RawLeaf>> {
    for (name, bytes) in [
        ("source-a", source_a_bytes),
        ("source-b", b"beta".as_slice()),
    ]
    .into_iter()
    .filter(|(name, _)| only.is_none_or(|selected| selected == *name))
    {
        let mut record = super::super::support::record(name, 1)?;
        record.content_identity = identity(bytes);
        record.available_fields = source_request.filters.fields.clone();
        host.state
            .artifacts
            .push(neural_stream_memory_ir_store_core::store::ArtifactRecord {
                artifact_id: record.artifact_id.clone(),
                content_identity: record.content_identity,
                is_evidence: true,
            });
        host.source_records.push(record);
        host.source_bytes.push(bytes.to_vec());
    }
    let page = neural_stream_memory_ir_query_core::query::scan(
        &neural_stream_memory_ir_query_core::query::plan(source_request.clone(), source_policy)
            .map_err(|_| "query plan")?,
        host.source_records.clone(),
    )
    .map_err(|_| "query page")?;
    debug_assert_eq!(host.source_records.len(), host.source_bytes.len());
    debug_assert!(page.complete);
    let leaves: Vec<_> = page
        .records
        .iter()
        .map(|row| {
            let index = host
                .source_records
                .iter()
                .position(|record| record.artifact_id == row.artifact_id)
                .ok_or("source index")?;
            let bytes = &host.source_bytes[index];
            Ok(neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                child: neural_stream_memory_ir_shell::summary_zoom::leaf_identity(
                    row.content_identity,
                    neural_stream_memory_ir_shell::summary_zoom::ByteRange {
                        start_bytes: 0,
                        end_bytes: bytes.len() as u64,
                    },
                    bytes,
                ),
                source: row.content_identity,
                start_bytes: 0,
                end_bytes: bytes.len() as u64,
                chronology: 10,
            })
        })
        .collect::<TestResult<_>>()?;
    Ok(leaves)
}

pub(super) fn sample() -> TestResult<(
    super::super::ingestion_support::TestHost,
    neural_stream_memory_ir_shell::ingestion::AdmissionRequest,
    neural_stream_memory_ir_query_core::query::Request,
    neural_stream_memory_ir_query_core::query::Policy,
    neural_stream_memory_ir_core::summary_zoom::Candidate,
)> {
    sample_source(None)
}

pub(super) fn sample_source(
    only: Option<&str>,
) -> TestResult<(
    super::super::ingestion_support::TestHost,
    neural_stream_memory_ir_shell::ingestion::AdmissionRequest,
    neural_stream_memory_ir_query_core::query::Request,
    neural_stream_memory_ir_query_core::query::Policy,
    neural_stream_memory_ir_core::summary_zoom::Candidate,
)> {
    sample_source_bytes(only, b"alpha")
}

pub(super) fn sample_source_bytes(
    only: Option<&str>,
    source_a_bytes: &[u8],
) -> TestResult<(
    super::super::ingestion_support::TestHost,
    neural_stream_memory_ir_shell::ingestion::AdmissionRequest,
    neural_stream_memory_ir_query_core::query::Request,
    neural_stream_memory_ir_query_core::query::Policy,
    neural_stream_memory_ir_core::summary_zoom::Candidate,
)> {
    let (source, source_policy) = query_input()?;
    let mut host = super::super::ingestion_support::TestHost::new()?;
    let leaves = bound_sources(&mut host, &source, source_policy, only, source_a_bytes)?;
    let (candidate, payload) = bound_candidate(leaves)?;
    let mut envelope = super::super::ingestion_support::envelope()?;
    envelope.role = "derived-summary".to_string();
    envelope.source_role = "model".to_string();
    envelope.artifact_id = "derived-note".to_string();
    envelope.payload = payload;
    envelope.content_digest = candidate.content.digest_bytes();
    envelope.provenance_digests = candidate
        .children
        .iter()
        .map(|id| id.digest_bytes())
        .collect();
    envelope.provenance_digest = candidate.manifest.digest_bytes();
    let command = neural_stream_memory_ir_shell::ingestion::map_inbound(
        envelope,
        super::super::ingestion_support::admission_context(),
    )
    .map_err(|_| "mapped candidate")?;
    let repository = super::super::ingestion_support::write_context(
        command.admission_identity,
        command.content_identity,
    );
    Ok((
        host,
        neural_stream_memory_ir_shell::ingestion::AdmissionRequest::new(
            command,
            super::super::ingestion_support::admission_policy(),
            repository,
            "fixture-inbound".to_string(),
        ),
        source,
        source_policy,
        candidate,
    ))
}

pub(super) fn bound_candidate(
    leaves: Vec<neural_stream_memory_ir_core::summary_zoom::RawLeaf>,
) -> TestResult<(
    neural_stream_memory_ir_core::summary_zoom::Candidate,
    neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
)> {
    let mut candidate = neural_stream_memory_ir_core::summary_zoom::Candidate {
        generation: None,
        epoch: super::super::support::epoch(2),
        content: super::super::support::id(77),
        manifest: super::super::support::id(78),
        children: leaves.iter().map(|leaf| leaf.child).collect(),
        leaves,
        from: 10,
        until: 10,
        compiler_version: super::super::support::id(60),
        compiler_config: super::super::support::id(61),
        policy: super::super::support::id(40),
        authority: super::super::support::id(8),
        tests: vec![super::super::support::id(62)],
        known_loss: "word order and detail compressed".to_string(),
        uncertainty: "source truth is unverified".to_string(),
    };
    candidate.manifest = identity(
        &neural_stream_memory_ir_shell::summary_zoom::canonical_manifest(&candidate)
            .map_err(|_| "manifest encode")?,
    );
    debug_assert_eq!(candidate.children.len(), candidate.leaves.len());
    debug_assert_eq!(candidate.from, candidate.until);
    let payload = payload(&candidate)?;
    candidate.content = identity(
        &neural_stream_memory_ir_shell::kamacite::families::project_payload(
            &payload,
            candidate.policy,
        )
        .map_err(|_| "candidate encode")?
        .canonical_preserves,
    );
    Ok((candidate, payload))
}
