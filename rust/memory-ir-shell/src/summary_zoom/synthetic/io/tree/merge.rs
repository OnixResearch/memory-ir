use super::*;

type GenerationResult =
    Result<crate::summary_zoom::generation::Outcome, crate::summary_zoom::lineage::Error>;

pub(crate) struct PairInput<'a> {
    pub case: &'a super::super::cases::Case,
    pub config: &'a super::super::host::Config,
    pub source: &'a super::super::super::SourceSelection,
    pub page_plan: &'a neural_stream_memory_ir_query_core::query::Plan,
    pub page: &'a neural_stream_memory_ir_query_core::query::Page,
    pub eligible: &'a [&'a super::super::cases::Source],
    pub seed: u64,
    pub index: usize,
    pub left: Node,
    pub right: Node,
}

struct Prepared {
    span: NodeSpan,
    artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    next: neural_stream_memory_ir_store_core::store::EpochIdentity,
    parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    candidate: neural_stream_memory_ir_core::summary_zoom::Candidate,
    source_artifacts: Vec<String>,
}

struct Generated {
    span: NodeSpan,
    artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    next: neural_stream_memory_ir_store_core::store::EpochIdentity,
    outcome: GenerationResult,
}

pub(crate) fn combine(
    host: &mut super::super::host::Repository,
    meter: &mut super::super::meter::CallLedger,
    input: PairInput<'_>,
) -> Result<Node, &'static str> {
    let ready = prepare(host, &input)?;
    let generated = generate_pair(host, meter, &input, ready)?;
    admit_generated(host, meter, &input, generated)
}

fn generate_pair(
    host: &mut super::super::host::Repository,
    meter: &mut super::super::meter::CallLedger,
    input: &PairInput<'_>,
    ready: Prepared,
) -> Result<Generated, &'static str> {
    let inputs = pair_descriptors(input)?;
    let generation = GenerationInput {
        pair: input,
        candidate: ready.candidate,
        source_artifacts: ready.source_artifacts,
        inputs,
        artifact: &ready.artifact,
        parent: ready.parent,
        next: ready.next,
    };
    let outcome = generate_admitted(host, meter, generation)?;
    Ok(Generated {
        span: ready.span,
        artifact: ready.artifact,
        next: ready.next,
        outcome,
    })
}

fn pair_descriptors(
    input: &PairInput<'_>,
) -> Result<[neural_stream_memory_ir_core::summary_zoom::generation::InputChild; 2], &'static str> {
    Ok([
        descriptor(&input.left, input.left.first, input.eligible)?,
        descriptor(&input.right, input.left.first, input.eligible)?,
    ])
}

/// The generated summary cannot be read: it is unavailable or unpublished, or
/// its binding or lineage was refused. The hierarchy reports it unavailable.
const NOT_ADMITTED: &str = "required generated summary was not admitted or read back";

/// A host port or codec failed while the summary was generated: a query, an
/// admission or repository effect, a canonical encoding, a payload projection
/// or a content read. Its evidence is incomplete, so the arm is invalid.
const GENERATION_FAULT: &str = "summary generation failed in a host port or codec";

fn admit_generated(
    host: &super::super::host::Repository,
    meter: &mut super::super::meter::CallLedger,
    input: &PairInput<'_>,
    generated: Generated,
) -> Result<Node, &'static str> {
    synchronize_pair(host, meter, input, generated.span)?;
    let (candidate, receipt) = published(generated.outcome)?;
    if !receipt.persisted || receipt.status != crate::ingestion::AdmissionStatus::Published {
        return Err(NOT_ADMITTED);
    }
    Ok(published_node(
        generated.span,
        generated.artifact,
        generated.next,
        candidate,
    ))
}

/// The published candidate and its admission receipt, or why there is none:
/// `NOT_ADMITTED` for a summary the hierarchy cannot read, and
/// `GENERATION_FAULT` for a host port or codec that failed while making it.
fn published(
    outcome: GenerationResult,
) -> Result<
    (
        Box<neural_stream_memory_ir_core::summary_zoom::Candidate>,
        Box<crate::ingestion::AdmissionReceipt>,
    ),
    &'static str,
> {
    match outcome {
        Ok(super::super::super::generation::Outcome::Published { candidate, receipt }) => {
            Ok((candidate, receipt))
        }
        Ok(
            super::super::super::generation::Outcome::Unavailable
            | super::super::super::generation::Outcome::NotPublished(_),
        )
        | Err(
            crate::summary_zoom::lineage::Error::Unavailable
            | crate::summary_zoom::lineage::Error::Binding
            | crate::summary_zoom::lineage::Error::Lineage(_),
        ) => Err(NOT_ADMITTED),
        Err(
            crate::summary_zoom::lineage::Error::Query(_)
            | crate::summary_zoom::lineage::Error::Admission(_)
            | crate::summary_zoom::lineage::Error::Canonical(_)
            | crate::summary_zoom::lineage::Error::Payload(_)
            | crate::summary_zoom::lineage::Error::Content,
        ) => Err(GENERATION_FAULT),
    }
}

fn synchronize_pair(
    host: &super::super::host::Repository,
    meter: &mut super::super::meter::CallLedger,
    input: &PairInput<'_>,
    span: NodeSpan,
) -> Result<(), &'static str> {
    meter.synchronize(
        host,
        input.case,
        input.seed,
        "hierarchical_read",
        &input.eligible[span.first..=span.last],
    )
}

fn prepare(
    host: &mut super::super::host::Repository,
    input: &PairInput<'_>,
) -> Result<Prepared, &'static str> {
    assert!(input.left.first <= input.left.last);
    assert!(input.right.first <= input.right.last);
    if input.left.last.checked_add(1) != Some(input.right.first) {
        return Err("nonadjacent summary inputs");
    }
    let span = NodeSpan {
        first: input.left.first,
        last: input.right.last,
    };
    let artifact = node_artifact(input.case, input.seed, input.index)?;
    let next = neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
        super::super::authority::label(input.case, &format!("s{}-n{}", input.seed, input.index)),
    );
    let parent = host.active_epoch();
    let parent_recorded =
        super::super::super::admission::AdmissionPort::epoch_record_time(host, parent)
            .map_err(|_| "parent epoch receipt missing")?;
    let draft = super::super::authority::identity(artifact.as_str().as_bytes());
    let (candidate, source_artifacts) = candidate(
        host,
        CandidateInput {
            config: input.config,
            case: input.case,
            source: input.source,
            plan: input.page_plan,
            page: input.page,
            eligible: input.eligible,
            span,
            draft,
        },
    )?;
    reserve_node(
        host,
        input.config,
        artifact.clone(),
        draft,
        super::super::authority::NodeTimeline {
            parent,
            parent_recorded_minute: parent_recorded,
            next,
            next_recorded_minute: input.config.current_minute,
        },
    )?;
    Ok(Prepared {
        span,
        artifact,
        next,
        parent,
        candidate,
        source_artifacts,
    })
}

fn node_artifact(
    case: &super::super::cases::Case,
    seed: u64,
    index: usize,
) -> Result<neural_stream_memory_ir_contracts_core::ArtifactId, &'static str> {
    neural_stream_memory_ir_contracts_core::ArtifactId::parse(format!(
        "{}-r{}-s{}-n{}",
        case.family_id, case.row_index, seed, index
    ))
    .map_err(|_| "summary artifact ID")
}

fn reserve_node(
    host: &mut super::super::host::Repository,
    config: &super::super::host::Config,
    artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    draft: neural_stream_memory_ir_contracts_core::ContentIdentity,
    timeline: super::super::authority::NodeTimeline,
) -> Result<(), &'static str> {
    host.reserve_node(super::super::authority::node_rights(
        config, artifact, draft, timeline,
    ))
    .map_err(|_| "synthetic node reservation denied")
}

const fn published_node(
    span: NodeSpan,
    artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    next: neural_stream_memory_ir_store_core::store::EpochIdentity,
    candidate: Box<neural_stream_memory_ir_core::summary_zoom::Candidate>,
) -> Node {
    Node {
        first: span.first,
        last: span.last,
        kind: Kind::Summary {
            artifact,
            epoch: next,
            candidate,
        },
    }
}

struct GenerationInput<'a, 'b> {
    pair: &'a PairInput<'b>,
    candidate: neural_stream_memory_ir_core::summary_zoom::Candidate,
    source_artifacts: Vec<String>,
    inputs: [neural_stream_memory_ir_core::summary_zoom::generation::InputChild; 2],
    artifact: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
    parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    next: neural_stream_memory_ir_store_core::store::EpochIdentity,
}

fn generate_admitted(
    host: &mut super::super::host::Repository,
    meter: &mut super::super::meter::CallLedger,
    input: GenerationInput<'_, '_>,
) -> Result<GenerationResult, &'static str> {
    let generation_started = super::super::clock::monotonic_now()
        .map_err(|_| "physical generation clock unavailable")?;
    let node = super::super::query::selection(
        input.pair.config,
        input.next,
        input.pair.case.effective_minute,
        true,
    )?;
    let outcome =
        super::super::super::generation::generate_bound(host, bound_generation(input, node));
    meter.record_generation(
        super::super::clock::elapsed_since(generation_started)
            .map_err(|_| "physical generation clock unavailable")?,
    )?;
    Ok(outcome)
}

fn bound_generation(
    input: GenerationInput<'_, '_>,
    node: crate::summary_zoom::SourceSelection,
) -> super::super::super::generation::BoundRequest {
    let intent = generation_intent(&input);
    super::super::super::generation::BoundRequest {
        request: super::super::super::generation::Request {
            source: input.pair.source.clone(),
            node,
            candidate: input.candidate,
            invocation: generation_invocation(input.pair.seed),
            intent,
        },
        inputs: Vec::from(input.inputs),
        source_artifacts: input.source_artifacts,
    }
}

fn generation_intent(
    input: &GenerationInput<'_, '_>,
) -> super::super::super::generation::AdmissionIntent {
    super::super::authority::admission_grant(
        input.pair.config,
        input.artifact,
        super::super::authority::AdmissionEpochs {
            parent: input.parent,
            next: input.next,
            recorded_minute: input.pair.config.current_minute,
        },
    )
}

fn generation_invocation(seed: u64) -> super::super::super::generation::Invocation {
    super::super::super::generation::Invocation {
        template: super::super::super::generation::synthetic_template(),
        model_revision: super::super::model::REVISION,
        decoding: super::super::model::decoding(seed, 96),
    }
}

#[cfg(test)]
#[path = "merge/tests.rs"]
mod tests;
