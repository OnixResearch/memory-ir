use super::*;

struct EarlyPage<'a> {
    case: &'a super::super::cases::Case,
    config: &'a super::super::host::Config,
    source: &'a super::super::super::SourceSelection,
    plan: &'a neural_stream_memory_ir_query_core::query::Plan,
    page: &'a neural_stream_memory_ir_query_core::query::Page,
    eligible: &'a [&'a super::super::cases::Source],
    seed: u64,
}

/// Produce one actual admitted E0 candidate whose immutable lineage contains
/// slot 2, the predecessor explicitly superseded at E1. The candidate is
/// generated at synthetic minute 6 by the same source-bound two-child path
/// as every ordinary node; no E0 candidate text or receipt is preloaded.
pub fn e0_candidate(
    host: &mut super::super::host::Repository,
    meter: &mut super::super::meter::CallLedger,
    case: &super::super::cases::Case,
    config: &super::super::host::Config,
    seed: u64,
) -> Result<
    (
        neural_stream_memory_ir_contracts_core::ArtifactId,
        neural_stream_memory_ir_store_core::store::EpochIdentity,
    ),
    &'static str,
> {
    if !super::super::host::Repository::temporal_capable(config) || host.synthetic_minute() != 6 {
        return Err("stale E0 capability unavailable");
    }
    let early = case.stale_at_e0()?;
    let (node, e0, predecessor) = construct_predecessor(host, meter, &early, config, seed)?;
    admitted_predecessor(node, e0, predecessor)
}

fn construct_predecessor<'a>(
    host: &mut super::super::host::Repository,
    meter: &mut super::super::meter::CallLedger,
    early: &'a super::super::cases::Case,
    config: &super::super::host::Config,
    seed: u64,
) -> Result<
    (
        Node,
        neural_stream_memory_ir_store_core::store::EpochIdentity,
        &'a [u8],
    ),
    &'static str,
> {
    let e0 = super::super::authority::source_epoch(early, "E0");
    let (source, plan, page) = source_page(host, early, config, e0)?;
    let eligible = predecessor_sources(early)?;
    let pair = early_pair(EarlyPage {
        case: early,
        config,
        source: &source,
        plan: &plan,
        page: &page,
        eligible: &eligible,
        seed,
    });
    let node = combine(host, meter, pair)?;
    let predecessor_bytes: &'a [u8] = eligible[2].bytes.as_slice();
    Ok((node, e0, predecessor_bytes))
}

fn predecessor_sources(
    early: &super::super::cases::Case,
) -> Result<Vec<&super::super::cases::Source>, &'static str> {
    let eligible = early.eligible();
    let [_, _, predecessor, successor] = eligible.as_slice() else {
        return Err("frozen E0 predecessor pair unavailable");
    };
    let (2, 3) = (predecessor.slot, successor.slot) else {
        return Err("frozen E0 predecessor pair unavailable");
    };
    Ok(eligible)
}

const fn early_pair(input: EarlyPage<'_>) -> PairInput<'_> {
    PairInput {
        case: input.case,
        config: input.config,
        source: input.source,
        page_plan: input.plan,
        page: input.page,
        eligible: input.eligible,
        seed: input.seed,
        index: 0,
        left: raw_node(2),
        right: raw_node(3),
    }
}

const fn raw_node(index: usize) -> Node {
    Node {
        first: index,
        last: index,
        kind: Kind::Raw(index),
    }
}

fn admitted_predecessor(
    node: Node,
    e0: neural_stream_memory_ir_store_core::store::EpochIdentity,
    predecessor_bytes: &[u8],
) -> Result<
    (
        neural_stream_memory_ir_contracts_core::ArtifactId,
        neural_stream_memory_ir_store_core::store::EpochIdentity,
    ),
    &'static str,
> {
    let (artifact, epoch, candidate) = extract_candidate(node)?;
    let Some(generation) = candidate.generation.as_ref() else {
        return Err("E0 predecessor summary not durably admitted");
    };
    if generation.repository_parent != e0 {
        return Err("E0 predecessor summary not durably admitted");
    }
    let [left, right] = candidate.leaves.as_slice() else {
        return Err("E0 predecessor summary not durably admitted");
    };
    let predecessor = super::super::authority::identity_bytes(predecessor_bytes);
    if left.source != predecessor && right.source != predecessor {
        return Err("E0 predecessor summary not durably admitted");
    }
    Ok((artifact, epoch))
}

fn extract_candidate(
    node: Node,
) -> Result<
    (
        neural_stream_memory_ir_contracts_core::ArtifactId,
        neural_stream_memory_ir_store_core::store::EpochIdentity,
        Box<neural_stream_memory_ir_core::summary_zoom::Candidate>,
    ),
    &'static str,
> {
    let Kind::Summary {
        artifact,
        epoch,
        candidate,
    } = node.kind
    else {
        return Err("E0 predecessor summary not durably admitted");
    };
    Ok((artifact, epoch, candidate))
}
