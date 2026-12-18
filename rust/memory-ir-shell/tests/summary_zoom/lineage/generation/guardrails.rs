// Pins provenance as a required source-query field before any source read.
#[test]
fn generation_refuses_source_query_without_provenance() -> Result<(), &'static str> {
    let (mut host, _, mut source, policy, candidate) = super::super::fixture::sample()?;
    let provenance = neural_stream_memory_ir_query_core::query::Field::Provenance;
    source.filters.fields.retain(|field| *field != provenance);
    source
        .authority
        .allowed_fields
        .retain(|field| *field != provenance);
    let result = neural_stream_memory_ir_shell::summary_zoom::generation::generate(
        &mut host,
        neural_stream_memory_ir_shell::summary_zoom::generation::Request {
            source: neural_stream_memory_ir_shell::summary_zoom::lineage::SourceSelection {
                request: source.clone(),
                policy,
            },
            node: super::super::helpers::node_selection(&source, policy, 22),
            candidate,
            invocation: super::super::helpers::invocation(super::super::helpers::template()),
            intent: super::super::helpers::intent_for(
                "generated-a",
                super::super::super::support::epoch(2),
                22,
            )?,
        },
    );
    assert!(matches!(
        result,
        Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Binding)
    ));
    assert_eq!(
        (
            host.source_reads,
            host.model_inputs.len(),
            host.atomic_calls
        ),
        (0, 0, 0)
    );
    Ok(())
}

// Pins the complete source graph check before inference or persisted effects.
#[test]
fn missing_source_graph_blocks_generation_before_reads_and_publication() -> Result<(), &'static str>
{
    let (mut host, _, source, policy, candidate) = super::super::fixture::sample()?;
    host.graph_missing = true;
    let result = neural_stream_memory_ir_shell::summary_zoom::generation::generate(
        &mut host,
        neural_stream_memory_ir_shell::summary_zoom::generation::Request {
            source: neural_stream_memory_ir_shell::summary_zoom::lineage::SourceSelection {
                request: source.clone(),
                policy,
            },
            node: super::super::helpers::node_selection(&source, policy, 22),
            candidate,
            invocation: super::super::helpers::invocation(super::super::helpers::template()),
            intent: super::super::helpers::intent_for(
                "generated-a",
                super::super::super::support::epoch(2),
                22,
            )?,
        },
    );
    assert!(matches!(
        result,
        Ok(neural_stream_memory_ir_shell::summary_zoom::generation::Outcome::Unavailable)
    ));
    assert_eq!(host.graph_reads, 1);
    assert_eq!(
        (
            host.source_reads,
            host.model_inputs.len(),
            host.atomic_calls
        ),
        (0, 0, 0)
    );
    Ok(())
}

// Pins the publication refusal for a candidate observed at internal sensitivity.
#[test]
fn internal_node_cannot_be_published_as_public() -> Result<(), &'static str> {
    let (mut host, _, mut source, policy, candidate) = super::super::fixture::sample()?;
    let internal = neural_stream_memory_ir_contracts_core::Sensitivity::Internal;
    source.authority.sensitivity_ceiling = internal;
    source.filters.sensitivity_ceiling = internal;
    let artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse("generated-a")
        .map_err(|_| "candidate artifact identity")?;
    let snapshot = neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Prospective(
        super::super::super::support::epoch(2),
    );
    let current_facts =
        neural_stream_memory_ir_shell::summary_zoom::admission::AdmissionPort::observe(
            &mut host,
            neural_stream_memory_ir_shell::summary_zoom::admission::Target {
                artifact: &artifact,
                content: candidate.content,
                is_node: true,
            },
            neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current,
            source.principal_identity,
        )
        .map_err(|_| "current candidate admission facts")?;
    let mut current_facts = current_facts;
    current_facts.sensitivity = internal;
    host.admission_overrides.push((
        artifact.as_str().to_owned(),
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current,
        current_facts,
    ));
    let mut facts = neural_stream_memory_ir_shell::summary_zoom::admission::AdmissionPort::observe(
        &mut host,
        neural_stream_memory_ir_shell::summary_zoom::admission::Target {
            artifact: &artifact,
            content: candidate.content,
            is_node: true,
        },
        snapshot,
        source.principal_identity,
    )
    .map_err(|_| "candidate admission facts")?;
    facts.sensitivity = internal;
    host.admission_overrides
        .push((artifact.as_str().to_owned(), snapshot, facts));
    let artifacts = super::bound_source_ids(&host, &candidate)?;
    let request = super::bound_raw_request(source, policy, candidate, artifacts)?;
    let result =
        neural_stream_memory_ir_shell::summary_zoom::generation::generate_bound(&mut host, request);
    assert!(host.graph_reads > 0);
    assert!(matches!(
        result,
        Ok(neural_stream_memory_ir_shell::summary_zoom::generation::Outcome::Unavailable)
    ));
    assert_eq!(
        (
            host.source_reads,
            host.model_inputs.len(),
            host.atomic_calls
        ),
        (0, 0, 0)
    );
    assert_eq!(
        host.admission_audit
            .last()
            .map(|decision| decision.effective_sensitivity),
        Some(internal)
    );
    Ok(())
}

type TestRoster = fn(
    &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>;

fn generate_with_tests(tests: TestRoster) -> Result<(String, u32, usize, u32), &'static str> {
    let (mut host, _, source, policy, mut candidate) = super::super::fixture::sample()?;
    candidate.tests = tests(&candidate);
    host.model_output = b"untrusted note".to_vec();
    let result = neural_stream_memory_ir_shell::summary_zoom::generation::generate(
        &mut host,
        neural_stream_memory_ir_shell::summary_zoom::generation::Request {
            source: neural_stream_memory_ir_shell::summary_zoom::lineage::SourceSelection {
                request: source.clone(),
                policy,
            },
            node: super::super::helpers::node_selection(&source, policy, 22),
            candidate,
            invocation: super::super::helpers::invocation(super::super::helpers::template()),
            intent: super::super::helpers::intent_for(
                "generated-a",
                super::super::super::support::epoch(2),
                22,
            )?,
        },
    );
    Ok((
        format!("{:?}", result.err()),
        host.source_reads,
        host.model_inputs.len(),
        host.atomic_calls,
    ))
}

// Pins that a candidate whose references the published payload cannot carry
// is refused before any source read, model call or write: 65 references (61
// tests beside the two leaf sources, the compiler and the policy), or a test
// identity that is also a leaf source or the compiler, which names one
// identity under two families. With 60 tests, 64 references, the candidate
// is still published after one model call.
#[test]
fn unadmittable_payload_references_are_refused_before_inference() -> Result<(), &'static str> {
    let (error, _, model_calls, atomic_calls) =
        generate_with_tests(|_| (100..160).map(super::super::super::support::id).collect())?;
    assert_eq!((error.as_str(), model_calls, atomic_calls), ("None", 1, 1));
    let refused: [TestRoster; 3] = [
        |_| (100..161).map(super::super::super::support::id).collect(),
        |candidate| vec![candidate.leaves[0].source],
        |candidate| vec![candidate.compiler_version],
    ];
    for (index, tests) in refused.into_iter().enumerate() {
        assert_eq!(
            generate_with_tests(tests)?,
            ("Some(Binding)".to_string(), 0, 0, 0),
            "case {index}"
        );
    }
    Ok(())
}
