const VALID_SOURCE: &[u8] = b"memory-ir-adapter-control-v2\n";
const INVALID_TIME_SOURCE: &[u8] = b"memory-ir-invalid-time-control-v2\n";
/// Textual edits of the control envelope: an extra `<Some>` field and a set
/// where a sequence belongs, which the pinned decoder reads as the control
/// envelope itself, and a changed value.
const TEXT_CORRUPTIONS: [(&str, &str); 3] = [
    ("<Some 10>", "<Some 10 \"x\">"),
    ("30 [] [] [] []", "30 #{} [] [] []"),
    ("<Some 10>", "<Some 11>"),
];
/// An integer whose length prefix is 2^64 - 1, which overflows the pinned
/// packed decoder.
const OVERFLOWING_INTEGER: [u8; 11] = [
    0xb0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01,
];

pub(super) fn evaluate() -> Result<super::model::ControlObservation, super::model::Error> {
    let adapter = evaluate_adapter()?;
    Ok(super::model::ControlObservation {
        bitemporal_rejected: is_bitemporal_rejected()?,
        unknown_identity_rejected: is_unknown_identity_rejected()?,
        duplicate_edge_rejected: is_duplicate_edge_rejected()?,
        cycle_safe: is_cycle_safe()?,
        canonical_corruption_rejected: adapter.is_corruption_rejected,
        nominal_domains_distinct: adapter.has_distinct_domains,
        authority_not_granted: adapter.is_authority_absent,
    })
}

fn is_bitemporal_rejected() -> Result<bool, super::model::Error> {
    let artifact = build_artifact(
        INVALID_TIME_SOURCE,
        neural_stream_memory_ir_contracts_core::ValidTime {
            from: Some(20),
            until: Some(10),
        },
    )?;
    Ok(matches!(
        artifact.validate(),
        Err(
            neural_stream_memory_ir_contracts_core::DomainError::InvalidValidTime {
                from: 20,
                until: 10
            }
        )
    ))
}

fn is_unknown_identity_rejected() -> Result<bool, super::model::Error> {
    let graph = graph_facts()?;
    let missing = neural_stream_memory_ir_contracts_core::ArtifactId::parse("missing")?;
    Ok(matches!(
        neural_stream_memory_ir_planner_core::plan_invalidation(&graph.nodes, &[], &missing),
        Err(neural_stream_memory_ir_planner_core::GraphError::UnknownRetractionRoot { .. })
    ))
}

fn is_duplicate_edge_rejected() -> Result<bool, super::model::Error> {
    let graph = graph_facts()?;
    Ok(matches!(
        neural_stream_memory_ir_planner_core::plan_invalidation(
            &graph.nodes,
            &[graph.forward.clone(), graph.forward.clone()],
            &graph.root
        ),
        Err(neural_stream_memory_ir_planner_core::GraphError::DuplicateEdge { .. })
    ))
}

fn is_cycle_safe() -> Result<bool, super::model::Error> {
    let graph = graph_facts()?;
    let backward = neural_stream_memory_ir_planner_core::DependencyEdge {
        source: graph.child.clone(),
        target: graph.root.clone(),
        relation: neural_stream_memory_ir_planner_core::RelationKind::Supports,
        provenance: neural_stream_memory_ir_planner_core::EdgeProvenance::Declared,
    };
    let plan = neural_stream_memory_ir_planner_core::plan_invalidation(
        &graph.nodes,
        &[graph.forward, backward],
        &graph.root,
    )?;
    Ok(plan.steps.len() == 1
        && plan.steps[0].artifact_id == graph.child
        && plan.steps[0].distance == 1)
}

fn evaluate_adapter() -> Result<AdapterFacts, super::model::Error> {
    let artifact = build_artifact(
        VALID_SOURCE,
        neural_stream_memory_ir_contracts_core::ValidTime {
            from: Some(10),
            until: Some(20),
        },
    )?;
    let projection = crate::kamacite::project::encode_artifact(&artifact, VALID_SOURCE)?;
    Ok(AdapterFacts {
        is_corruption_rejected: is_corruption_rejected(&projection.canonical_preserves, |packed| {
            crate::kamacite::project::verify_projection(packed, &artifact, VALID_SOURCE)
        }),
        has_distinct_domains: has_distinct_domains(&projection),
        is_authority_absent: projection.receipt.canonical_projection_observed
            && !projection.receipt.protected_effect_executed
            && !projection.receipt.publication_authorized,
    })
}

/// True only when `verify` accepts the genuine bytes and refuses, as a
/// Kamacite failure, every corruption of them: a trailing byte, an
/// overflowing length prefix, and each text corruption. A corruption that
/// cannot be built fails the control.
fn is_corruption_rejected(
    genuine: &[u8],
    verify: impl Fn(&[u8]) -> Result<(), crate::kamacite::error::Failure>,
) -> bool {
    verify(genuine).is_ok()
        && corruptions(genuine).is_some_and(|corruptions| {
            corruptions.iter().all(|corrupt| {
                matches!(
                    verify(corrupt),
                    Err(crate::kamacite::error::Failure::Preserves(_))
                )
            })
        })
}

fn corruptions(genuine: &[u8]) -> Option<Vec<Vec<u8>>> {
    let schema = kamacite_core::PreservesSchema {
        schema_version: crate::kamacite::model::PRESERVES_SCHEMA,
        root_label: crate::kamacite::model::PRESERVES_ROOT_LABEL,
    };
    let text = kamacite_core::canonicalize_preserves(
        genuine,
        kamacite_core::PreservesSyntax::Packed,
        schema,
        crate::kamacite::codec::limits(),
    )
    .ok()?
    .text_projection;
    let mut trailing = genuine.to_vec();
    trailing.push(0);
    let mut corruptions = vec![trailing, OVERFLOWING_INTEGER.to_vec()];
    for (from, to) in TEXT_CORRUPTIONS {
        if text.matches(from).count() != 1 {
            return None;
        }
        let edited = kamacite_core::canonicalize_preserves(
            text.replacen(from, to, 1).as_bytes(),
            kamacite_core::PreservesSyntax::Text,
            schema,
            crate::kamacite::codec::limits(),
        )
        .ok()?;
        corruptions.push(edited.packed_bytes);
    }
    Some(corruptions)
}

/// True only when the receipt and the envelope record the identities computed
/// from the control's own source and canonical bytes, each under its own
/// nominal domain: `source` for the source and `canonical-value` for the
/// canonical bytes.
fn has_distinct_domains(
    projection: &crate::kamacite::model::ProjectionArtifacts<ControlPayload>,
) -> bool {
    let source = &projection.receipt.source_identity;
    records(
        source,
        &kamacite_core::SourceIdentity::compute(VALID_SOURCE).to_wire(),
    ) && *source == projection.envelope.source.source_identity
        && records(
            &projection.receipt.canonical_identity,
            &kamacite_core::CanonicalValueIdentity::compute(&projection.canonical_preserves)
                .to_wire(),
        )
}

fn records(
    record: &crate::kamacite::model::NominalIdentity,
    identity: &kamacite_core::WireIdentity,
) -> bool {
    record.domain == identity.domain.to_string()
        && record.algorithm == identity.algorithm
        && record.hex == identity.hex.as_str()
}

fn graph_facts() -> Result<GraphFacts, super::model::Error> {
    let root = neural_stream_memory_ir_contracts_core::ArtifactId::parse("root")?;
    let child = neural_stream_memory_ir_contracts_core::ArtifactId::parse("child")?;
    let forward = neural_stream_memory_ir_planner_core::DependencyEdge {
        source: root.clone(),
        target: child.clone(),
        relation: neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom,
        provenance: neural_stream_memory_ir_planner_core::EdgeProvenance::Declared,
    };
    Ok(GraphFacts {
        nodes: vec![root.clone(), child.clone()],
        root,
        child,
        forward,
    })
}

fn build_artifact(
    source: &[u8],
    valid_time: neural_stream_memory_ir_contracts_core::ValidTime,
) -> Result<
    neural_stream_memory_ir_contracts_core::MemoryArtifact<ControlPayload>,
    super::model::Error,
> {
    Ok(assemble_artifact(ArtifactInputs {
        id: neural_stream_memory_ir_contracts_core::ArtifactId::parse("artifact:control")?,
        valid_time,
        confidence: neural_stream_memory_ir_contracts_core::Confidence::from_confidence_ppm(
            900_000,
        )?,
        salience: neural_stream_memory_ir_contracts_core::Salience::from_salience_ppm(500_000)?,
        content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
            *blake3::hash(source).as_bytes(),
        ),
    }))
}

fn assemble_artifact(
    input: ArtifactInputs,
) -> neural_stream_memory_ir_contracts_core::MemoryArtifact<ControlPayload> {
    neural_stream_memory_ir_contracts_core::MemoryArtifact {
        schema_version: neural_stream_memory_ir_contracts_core::MEMORY_IR_SCHEMA_VERSION,
        id: input.id,
        kind: neural_stream_memory_ir_contracts_core::ArtifactKind::Evidence,
        payload: control_payload(),
        modality: neural_stream_memory_ir_contracts_core::EpistemicModality::Observed,
        authority: control_authority(),
        confidence: input.confidence,
        salience: input.salience,
        time: control_time(input.valid_time),
        relationships: empty_relationships(),
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate,
        compiler_version: "memory-ir-core/2".to_string(),
        policy_version: "memory-ir-policy/2".to_string(),
        content_identity: input.content_identity,
    }
}

fn control_payload() -> ControlPayload {
    ControlPayload {
        label: "control".to_string(),
        sequence: 1,
    }
}

fn control_authority() -> neural_stream_memory_ir_contracts_core::Authority {
    neural_stream_memory_ir_contracts_core::Authority {
        owner: "fixture-owner".to_string(),
        scope: "fixture-only".to_string(),
    }
}

const fn control_time(
    valid_time: neural_stream_memory_ir_contracts_core::ValidTime,
) -> neural_stream_memory_ir_contracts_core::BitemporalFacts {
    neural_stream_memory_ir_contracts_core::BitemporalFacts {
        valid_time,
        recorded_at: 30,
    }
}

fn empty_relationships() -> neural_stream_memory_ir_contracts_core::Relationships {
    neural_stream_memory_ir_contracts_core::Relationships {
        derived_from: Vec::new(),
        supports: Vec::new(),
        contradicts: Vec::new(),
        supersedes: Vec::new(),
    }
}

struct ArtifactInputs {
    id: neural_stream_memory_ir_contracts_core::ArtifactId,
    valid_time: neural_stream_memory_ir_contracts_core::ValidTime,
    confidence: neural_stream_memory_ir_contracts_core::Confidence,
    salience: neural_stream_memory_ir_contracts_core::Salience,
    content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

struct GraphFacts {
    nodes: Vec<neural_stream_memory_ir_contracts_core::ArtifactId>,
    root: neural_stream_memory_ir_contracts_core::ArtifactId,
    child: neural_stream_memory_ir_contracts_core::ArtifactId,
    forward: neural_stream_memory_ir_planner_core::DependencyEdge,
}

struct AdapterFacts {
    is_corruption_rejected: bool,
    has_distinct_domains: bool,
    is_authority_absent: bool,
}

#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
struct ControlPayload {
    label: String,
    sequence: u32,
}

#[cfg(test)]
mod tests;
