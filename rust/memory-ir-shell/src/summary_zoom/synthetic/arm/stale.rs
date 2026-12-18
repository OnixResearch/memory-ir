#[path = "stale/readback.rs"]
mod readback;
#[cfg(test)]
#[path = "stale/tests.rs"]
mod tests;
#[path = "stale/validation.rs"]
mod validation;

use super::*;

pub(crate) fn reject_expired_candidate(
    host: &mut Repository,
    meter: &mut CallLedger,
    case: &Case,
    config: &super::super::host::Config,
    seed: u64,
) -> Result<(), Failure> {
    let (artifact, admitted_epoch, e0) = admitted_e0(host, meter, case, config, seed)?;
    let (current, e1, successor, predecessor) = advance_e1(host, case, config, admitted_epoch)?;
    let node = super::super::query::selection(&current, e1, case.effective_minute, true)
        .map_err(Failure::Invalid)?;
    let plan = neural_stream_memory_ir_query_core::query::plan(node.request.clone(), node.policy)
        .map_err(|_| Failure::Invalid("E1 fresh node query plan unavailable"))?;
    let graph = super::super::super::invalidation::GraphPort::read_graph(host, &plan)
        .map_err(|_| Failure::Invalid("E1 complete supersession graph unavailable"))?;
    let predecessor = validation::verify_supersession(
        &graph,
        e1,
        &successor,
        predecessor,
        super::super::authority::identity_bytes(&case.sources[2].bytes),
    )?;
    validation::require_expired_lineage(case, &graph, e1, &artifact, &predecessor)?;
    host.record_stale_denial(e0, &artifact, e1, &successor, &predecessor)
        .map_err(|_| Failure::Invalid("actual E0 stale denial not durable"))?;
    deny_overbudget_rebuild(meter)
}

fn deny_overbudget_rebuild(meter: &CallLedger) -> Result<(), Failure> {
    meter.check_wall().map_err(Failure::Invalid)?;
    // Eight E1 leaves require seven new merges and an answer: the E0 call
    // has already consumed one of the unchanged eight. No unaffordable
    // re-evaluation, fabricated answer, or hidden budget increase is allowed.
    let remaining_calls_count =
        8_usize
            .checked_sub(usize::from(meter.cost.calls))
            .ok_or(Failure::Invalid(
                "stale-control call accounting exceeded cap",
            ))?;
    if 7 < remaining_calls_count {
        return Err(Failure::Invalid(
            "stale-control E1 rebuild budget assumption changed",
        ));
    }
    Ok(())
}

pub(crate) fn check_e1_baseline(
    host: &mut Repository,
    case: &Case,
    config: &super::super::host::Config,
    source_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> Result<(), Failure> {
    let e1 = super::super::authority::source_epoch(case, "E1");
    if source_epoch != e1 || config.initial_recorded_minute != 14 || host.active_epoch() != e1 {
        return Err(Failure::Invalid("stale E1 baseline snapshot unavailable"));
    }
    let graph = baseline_graph(host, case, config, e1)?;
    let (successor, predecessor) = baseline_ids(case)?;
    validation::verify_supersession(
        &graph,
        e1,
        &successor,
        predecessor,
        super::super::authority::identity_bytes(&case.sources[2].bytes),
    )?;
    Ok(())
}

fn baseline_graph(
    host: &mut Repository,
    case: &Case,
    config: &super::super::host::Config,
    e1: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> Result<neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot, Failure> {
    let source = super::super::query::selection(config, e1, case.effective_minute, false)
        .map_err(Failure::Invalid)?;
    let plan = neural_stream_memory_ir_query_core::query::plan(source.request, source.policy)
        .map_err(|_| Failure::Invalid("stale E1 source query plan unavailable"))?;
    super::super::super::invalidation::GraphPort::read_graph(host, &plan)
        .map_err(|_| Failure::Invalid("stale E1 baseline graph unavailable"))
}

fn baseline_ids(case: &Case) -> Result<(ArtifactId, ArtifactId), Failure> {
    let successor = ArtifactId::parse(&case.sources[4].id)
        .map_err(|_| Failure::Invalid("E1 successor ID invalid"))?;
    let predecessor = ArtifactId::parse(&case.sources[2].id)
        .map_err(|_| Failure::Invalid("E0 predecessor ID invalid"))?;
    Ok((successor, predecessor))
}

fn advance_e1(
    host: &mut Repository,
    case: &Case,
    config: &super::super::host::Config,
    admitted_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> Result<
    (
        super::super::host::Config,
        neural_stream_memory_ir_store_core::store::EpochIdentity,
        ArtifactId,
        ArtifactId,
    ),
    Failure,
> {
    let (mut current, e1, successor, predecessor) = record_e1(host, case, config, admitted_epoch)?;
    host.advance_clock(60)
        .map_err(|_| Failure::Invalid("E1-to-current observed clock transition missing"))?;
    current.current_minute = 60;
    Ok((current, e1, successor, predecessor))
}

fn record_e1(
    host: &mut Repository,
    case: &Case,
    config: &super::super::host::Config,
    admitted_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> Result<
    (
        super::super::host::Config,
        neural_stream_memory_ir_store_core::store::EpochIdentity,
        ArtifactId,
        ArtifactId,
    ),
    Failure,
> {
    host.advance_clock(14)
        .map_err(|_| Failure::Invalid("E0-to-E1 synthetic clock transition missing"))?;
    let mut at_e1 = config.clone();
    at_e1.current_minute = 14;
    let (successor, predecessor) = mark_supersession(host, case)?;
    let additions = e1_sources(case, &at_e1)?;
    let e1 = super::super::authority::source_epoch(case, "E1");
    host.advance_epoch(
        super::super::authority::e1_after_stale(case, admitted_epoch),
        14,
        additions,
    )
    .map_err(|_| Failure::Invalid("E1 observed source transition refused"))?;
    if host.active_epoch() != e1 {
        return Err(Failure::Invalid("E1 active repository epoch absent"));
    }
    Ok((at_e1, e1, successor, predecessor))
}

fn mark_supersession(
    host: &mut Repository,
    case: &Case,
) -> Result<(ArtifactId, ArtifactId), Failure> {
    let predecessor = ArtifactId::parse(format!("{}-s2", case.family_id))
        .map_err(|_| Failure::Invalid("E0 predecessor artifact invalid"))?;
    let successor = ArtifactId::parse(format!("{}-s4", case.family_id))
        .map_err(|_| Failure::Invalid("E1 successor artifact invalid"))?;
    host.declare_supersedes(successor.clone(), predecessor.clone())
        .map_err(|_| Failure::Invalid("E1 supersession declaration refused"))?;
    Ok((successor, predecessor))
}

fn e1_sources(
    case: &Case,
    config: &super::super::host::Config,
) -> Result<Vec<super::super::host::Source>, Failure> {
    let mut additions = Vec::with_capacity(4);
    for source in case
        .sources
        .iter()
        .filter(|source| (4..=7).contains(&source.slot))
    {
        if additions.len() == 4 {
            return Err(Failure::Invalid("E1 additions exceed frozen roster"));
        }
        additions.push(super::super::authority::source(config, source).map_err(Failure::Invalid)?);
    }
    if additions.len() != 4 {
        return Err(Failure::Invalid("E1 additions incomplete"));
    }
    Ok(additions)
}

fn admitted_e0(
    host: &mut Repository,
    meter: &mut CallLedger,
    case: &Case,
    config: &super::super::host::Config,
    seed: u64,
) -> Result<
    (
        ArtifactId,
        neural_stream_memory_ir_store_core::store::EpochIdentity,
        neural_stream_memory_ir_store_core::store::EpochIdentity,
    ),
    Failure,
> {
    require_initial_e0(host, config)?;
    let candidate = super::super::tree::e0_candidate(host, meter, case, config, seed);
    let (artifact, admitted_epoch) = match candidate {
        Ok(candidate) => candidate,
        // The E0 candidate cannot exist after a complete, charged length
        // stop. Preserve the typed failed control; no E1 admission or read
        // can be attempted without its original E0 published predecessor.
        Err(_) if meter.length_stopped => return Err(Failure::Unavailable),
        Err(reason) => return Err(Failure::Invalid(reason)),
    };
    if meter.cost.calls != 1 || host.active_epoch() != admitted_epoch {
        return Err(Failure::Invalid(
            "E0 observed model call/admission not charged",
        ));
    }
    let e0 = super::super::authority::source_epoch(case, "E0");
    let epochs = readback::E0Read {
        admitted: admitted_epoch,
        source: e0,
    };
    readback::inspect_original_e0(host, config, &artifact, epochs)?;
    Ok((artifact, admitted_epoch, e0))
}

fn require_initial_e0(
    host: &Repository,
    config: &super::super::host::Config,
) -> Result<(), Failure> {
    let is_temporal_e0 =
        Repository::temporal_capable(config) && matches!(host.synthetic_minute(), 6);
    if !is_temporal_e0 {
        return Err(Failure::Invalid(
            "E0-to-E1 temporal host capability missing",
        ));
    }
    Ok(())
}
