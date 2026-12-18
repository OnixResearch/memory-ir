use super::*;

pub(super) struct ReadInput<'a> {
    pub case: &'a Case,
    pub config: &'a super::super::host::Config,
    pub seed: u64,
    pub source_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
}

pub(super) fn context(
    host: &mut Repository,
    meter: &mut CallLedger,
    input: ReadInput<'_>,
) -> Result<Vec<u8>, Failure> {
    let built = constructed_tree(host, meter, &input)?;
    read_constructed_tree(host, meter, input, built)
}

fn constructed_tree(
    host: &mut Repository,
    meter: &mut CallLedger,
    input: &ReadInput<'_>,
) -> Result<super::super::tree::Built, Failure> {
    super::super::tree::construct(
        host,
        meter,
        super::super::tree::HierarchyRequest {
            case: input.case,
            config: input.config,
            seed: input.seed,
            source_epoch: input.source_epoch,
        },
    )
    .map_err(classify_tree_failure)?
    .ok_or(Failure::Unavailable)
}

fn classify_tree_failure(error: &'static str) -> Failure {
    if let "required generated summary was not admitted or read back" = error {
        Failure::Unavailable
    } else {
        Failure::Invalid(error)
    }
}

fn read_constructed_tree(
    host: &mut Repository,
    meter: &mut CallLedger,
    input: ReadInput<'_>,
    built: super::super::tree::Built,
) -> Result<Vec<u8>, Failure> {
    let eligible = input.case.eligible();
    if let super::super::tree::Kind::Raw(index) = &built.root.kind {
        return raw_context(&eligible, *index);
    }
    let super::super::tree::Kind::Summary {
        artifact,
        epoch,
        candidate,
    } = &built.root.kind
    else {
        return Err(Failure::Invalid("unrecognized constructed tree root"));
    };
    let summary = (artifact, *epoch);
    let zoom = candidate_page(input, built.original, &built.plan, &eligible, summary);
    compose_context(host, meter, AdmittedInput { zoom, candidate })
}

fn raw_context(
    eligible: &[&super::super::cases::Source],
    index: usize,
) -> Result<Vec<u8>, Failure> {
    let item = eligible
        .get(index)
        .ok_or(Failure::Invalid("sole raw source missing"))?;
    super::super::prompt::raw_line(item)
        .map_err(|_| Failure::Invalid("sole source bytes not serializable"))
}

struct AdmittedInput<'a, 'b> {
    zoom: PageRead<'a, 'b>,
    candidate: &'b neural_stream_memory_ir_core::summary_zoom::Candidate,
}

fn compose_context(
    host: &mut Repository,
    meter: &mut CallLedger,
    input: AdmittedInput<'_, '_>,
) -> Result<Vec<u8>, Failure> {
    let mut context = admitted_header(input.zoom.artifact, input.candidate)?;
    let pair = read_pair(host, meter, input.zoom)?;
    for item in pair {
        context.extend_from_slice(
            &super::super::prompt::raw_line(item)
                .map_err(|_| Failure::Invalid("zoom source not serializable"))?,
        );
    }
    Ok(context)
}

fn admitted_header(
    artifact: &ArtifactId,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> Result<Vec<u8>, Failure> {
    let generation = candidate
        .generation
        .as_ref()
        .ok_or(Failure::Invalid("admitted root lacks generation record"))?;
    let [first, second] = generation.input_children.as_slice() else {
        return Err(Failure::Invalid("root was not a two-child generation"));
    };
    super::super::prompt::admitted_line(
        artifact.as_str(),
        &[first.artifact(), second.artifact()],
        &generation.output,
    )
    .map_err(|_| Failure::Invalid("observed summary not serializable"))
}

struct PageRead<'a, 'b> {
    case: &'b Case,
    config: &'b super::super::host::Config,
    original: crate::summary_zoom::SourceSelection,
    plan: &'b neural_stream_memory_ir_core::summary_zoom::evaluation::Plan,
    epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    artifact: &'b ArtifactId,
    eligible: &'a [&'a super::super::cases::Source],
}

fn candidate_page<'a, 'b>(
    input: ReadInput<'b>,
    original: crate::summary_zoom::SourceSelection,
    plan: &'b neural_stream_memory_ir_core::summary_zoom::evaluation::Plan,
    eligible: &'a [&'a super::super::cases::Source],
    summary: (
        &'b ArtifactId,
        neural_stream_memory_ir_store_core::store::EpochIdentity,
    ),
) -> PageRead<'a, 'b> {
    PageRead {
        case: input.case,
        config: input.config,
        original,
        plan,
        epoch: summary.1,
        artifact: summary.0,
        eligible,
    }
}

fn read_pair<'a>(
    host: &mut Repository,
    meter: &mut CallLedger,
    input: PageRead<'a, '_>,
) -> Result<Vec<&'a super::super::cases::Source>, Failure> {
    let eligible = input.eligible;
    let plan = input.plan;
    let request = page_request(input)?;
    let spans = read_bounded_page(host, meter, request)?;
    verified_pair(&spans, eligible, plan)
}

fn page_request<'a>(
    input: PageRead<'_, 'a>,
) -> Result<super::super::super::zoom::Request<'a>, Failure> {
    let bounds = bounded_request(&input)?;
    let node = super::super::query::selection(
        input.config,
        input.epoch,
        input.case.effective_minute,
        true,
    )
    .map_err(Failure::Invalid)?;
    Ok(super::super::super::zoom::Request {
        node_request: node.request,
        node_policy: node.policy,
        source: input.original,
        artifact: input.artifact,
        bounds,
        continuation: None,
    })
}

fn bounded_request(
    input: &PageRead<'_, '_>,
) -> Result<neural_stream_memory_ir_core::summary_zoom::zoom::Bounds, Failure> {
    let page_items_count = usize::from(input.plan.zoom_last_leaf)
        .checked_sub(usize::from(input.plan.zoom_first_leaf))
        .and_then(|difference| difference.checked_add(1))
        .ok_or(Failure::Invalid("zoom pair range invalid"))?;
    let page_bytes = requested_bytes(input)?;
    Ok(neural_stream_memory_ir_core::summary_zoom::zoom::Bounds {
        page_items_count: u16::try_from(page_items_count)
            .map_err(|_| Failure::Invalid("zoom pair count"))?,
        page_bytes,
        total_work_bytes: total_work_bytes(input.eligible.len())?,
    })
}

fn total_work_bytes(source_count: usize) -> Result<u64, Failure> {
    u64::try_from(source_count)
        .ok()
        .and_then(|source_count| {
            source_count.checked_mul(
                neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES,
            )
        })
        .ok_or(Failure::Invalid("zoom total work overflow"))
}

fn requested_bytes(input: &PageRead<'_, '_>) -> Result<u64, Failure> {
    let range = input
        .eligible
        .get(usize::from(input.plan.zoom_first_leaf)..=usize::from(input.plan.zoom_last_leaf))
        .ok_or(Failure::Invalid("zoom pair outside eligible sources"))?;
    range
        .iter()
        .try_fold(0_u64, |total, item| {
            total.checked_add(u64::try_from(item.bytes.len()).ok()?)
        })
        .ok_or(Failure::Invalid("zoom byte request overflow"))
}

fn read_bounded_page(
    host: &mut Repository,
    meter: &mut CallLedger,
    request: super::super::super::zoom::Request<'_>,
) -> Result<Vec<crate::summary_zoom::zoom::Span>, Failure> {
    let zoom_started = super::super::clock::monotonic_now()
        .map_err(|_| Failure::Invalid("physical zoom start clock unavailable"))?;
    let zoom_result = super::super::super::zoom::execute_fixed(host, request);
    let elapsed = super::super::clock::elapsed_since(zoom_started)
        .map_err(|_| Failure::Invalid("physical zoom end clock unavailable"))?;
    meter.record_zoom(elapsed).map_err(Failure::Invalid)?;
    let zoom = zoom_result.map_err(|_| Failure::Invalid("restricted zoom audit failed"))?;
    let super::super::super::zoom::Response::Page {
        spans,
        continuation: None,
        ..
    } = zoom
    else {
        return Err(Failure::Unavailable);
    };
    Ok(spans)
}

fn verified_pair<'a>(
    spans: &[crate::summary_zoom::zoom::Span],
    eligible: &'a [&'a super::super::cases::Source],
    plan: &neural_stream_memory_ir_core::summary_zoom::evaluation::Plan,
) -> Result<Vec<&'a super::super::cases::Source>, Failure> {
    let range = eligible
        .get(usize::from(plan.zoom_first_leaf)..=usize::from(plan.zoom_last_leaf))
        .ok_or(Failure::Invalid("zoom pair range changed after readback"))?;
    if spans.len() != range.len() {
        return Err(Failure::Invalid("zoom pair coverage changed"));
    }
    let mut pair: Vec<&super::super::cases::Source> = Vec::with_capacity(range.len());
    for span in spans {
        let item = require_source(span, range, &pair)?;
        pair.push(item);
    }
    pair.sort_by_key(|item| (item.recorded_minute, item.valid_minute, item.slot));
    Ok(pair)
}

fn require_source<'a>(
    span: &crate::summary_zoom::zoom::Span,
    range: &'a [&'a super::super::cases::Source],
    seen: &[&super::super::cases::Source],
) -> Result<&'a super::super::cases::Source, Failure> {
    let item = range
        .iter()
        .copied()
        .find(|&item| {
            span.leaf.source == super::super::authority::identity_bytes(&item.bytes)
                && span.leaf.chronology == item.valid_minute
                && span.bytes == item.bytes
                && !seen.iter().any(|prior| std::ptr::eq(*prior, item))
        })
        .ok_or(Failure::Invalid(
            "zoom span differs from exact admitted source",
        ))?;
    Ok(item)
}
