use super::*;
#[path = "execution/outcome.rs"]
mod outcome;
#[cfg(test)]
#[path = "execution/tests.rs"]
mod tests;

pub(super) struct Invocation<'a> {
    pub root: &'a Path,
    pub directory: &'a File,
    pub number: usize,
    pub case: &'a Case,
    pub config: super::super::host::Config,
    pub arm: &'a str,
    pub seed: u64,
    pub initial_epoch: &'a str,
    pub partition: Partition,
    pub started: MonotonicStamp,
    pub owned: super::super::model::Resident,
}

pub(super) fn perform(
    request: Invocation<'_>,
) -> Result<(Row, super::super::model::Resident), String> {
    let (mut host, epoch) = create_host(&request)?;
    let mut owned = request.owned;
    owned
        .begin_arm()
        .map_err(|_| "owned model not ready for scheduled arm")?;
    host.attach_model(owned)
        .map_err(|error| format!("owned model attachment failed: {error:?}"))?;
    apply_denial(&mut host, request.case)?;
    let row = measure_arm(
        &mut host,
        MeasuredInput {
            case: request.case,
            config: &request.config,
            identity: RowIdentity {
                seed: request.seed,
                arm: request.arm,
                partition: request.partition,
            },
            epoch,
            started: request.started,
        },
    )?;
    let owned = close_arm(&mut host, request.directory, request.number, &row)?;
    Ok((row, owned))
}

fn close_arm(
    host: &mut Repository,
    directory: &File,
    number: usize,
    row: &Row,
) -> Result<super::super::model::Resident, String> {
    let has_failed_model_call = host
        .model()
        .is_some_and(|model| model.failed_attempt().is_some());
    host.abandon_reservation()
        .map_err(|error| format!("pending durable batch: {error:?}"))?;
    let owned = host
        .detach_model()
        .ok_or("cannot detach model from unclosed repository batch")?;
    record_row(directory, number, row)?;
    if has_failed_model_call {
        return Err("first failed model attempt stopped the campaign under its original arm; private row retained without retry".to_string());
    }
    Ok(owned)
}

fn apply_denial(host: &mut Repository, case: &Case) -> Result<(), String> {
    if case.control.as_deref() != Some("unauthorized_source") {
        return Ok(());
    }
    let hidden = case
        .sources
        .iter()
        .find(|item| Some(item.slot) == case.hidden_slot)
        .ok_or("restricted hidden control source absent")?;
    let artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse(&hidden.id)
        .map_err(|_| "restricted hidden source artifact malformed")?;
    host.deny_source(&artifact)
        .map_err(|error| format!("durable current-policy denial failed: {error:?}"))
}

struct MeasuredInput<'a> {
    case: &'a Case,
    config: &'a super::super::host::Config,
    identity: RowIdentity<'a>,
    epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    started: MonotonicStamp,
}

fn measure_arm(host: &mut Repository, input: MeasuredInput<'_>) -> Result<Row, String> {
    let mut meter = CallLedger::new(host, input.started).map_err(str::to_string)?;
    let outcome = super::super::arm::execute(
        host,
        input.case,
        input.config,
        super::super::arm::Invocation {
            seed: input.identity.seed,
            arm: input.identity.arm,
            source_epoch: input.epoch,
            meter: &mut meter,
            score_now: input.identity.partition != Partition::Final,
        },
    );
    let outcome = match meter.sample_process_rss(host) {
        Ok(()) => outcome,
        Err(reason) => Err(super::super::arm::Failure::Invalid(reason)),
    };
    // An effect whose receipt or wall time the host could not record leaves
    // the arm without complete effect evidence, whatever it answered.
    let outcome = match host.unwitnessed_effect() {
        None => outcome,
        Some(_) => Err(super::super::arm::Failure::Invalid(
            "observed effect receipt unrecorded",
        )),
    };
    observed_row(host, &meter, input.case, input.identity, outcome)
}

fn create_host(
    request: &Invocation<'_>,
) -> Result<
    (
        Repository,
        neural_stream_memory_ir_store_core::store::EpochIdentity,
    ),
    String,
> {
    let case = request.case;
    let config = &request.config;
    let arm = request.arm;
    let initial_epoch = request.initial_epoch;
    let case_slug = case.id.replace('/', "-");
    let store = request
        .root
        .join(format!("case-{case_slug}-s{}-{arm}", request.seed));
    let sources = source_roster(case, config)?;
    let epoch = super::super::authority::source_epoch(case, initial_epoch);
    let initial_supersession = supersession(request)?;
    let host = Repository::new(store, config.clone(), sources, initial_supersession)
        .map_err(|error| format!("private repository source import failed: {error:?}"))?;
    check_snapshot(&host, request, epoch)?;
    Ok((host, epoch))
}

fn supersession(
    request: &Invocation<'_>,
) -> Result<
    Option<(
        neural_stream_memory_ir_contracts_core::ArtifactId,
        neural_stream_memory_ir_contracts_core::ArtifactId,
    )>,
    String,
> {
    let case = request.case;
    if case.control.as_deref() != Some("stale_lineage") {
        return Ok(None);
    }
    if request.initial_epoch != "E1" {
        return Ok(None);
    }
    if request.arm == "hierarchical_read" {
        return Ok(None);
    }
    let successor = neural_stream_memory_ir_contracts_core::ArtifactId::parse(&case.sources[4].id)
        .map_err(|_| "E1 successor ID malformed")?;
    let predecessor =
        neural_stream_memory_ir_contracts_core::ArtifactId::parse(&case.sources[2].id)
            .map_err(|_| "E0 predecessor ID malformed")?;
    Ok(Some((successor, predecessor)))
}

fn check_snapshot(
    host: &Repository,
    request: &Invocation<'_>,
    epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> Result<(), String> {
    let config = &request.config;
    let initial_epoch = request.initial_epoch;
    let snapshot = match initial_epoch {
        "E0" => (epoch, 5, 4),
        "E1" => (epoch, 14, 8),
        _ => return Err("unregistered source epoch".to_string()),
    };
    if config.initial_epoch.identity() != epoch {
        return Err("arm source snapshot is not its frozen E0/E1 input".to_string());
    }
    if host.initial_snapshot() != Some(snapshot) {
        return Err("arm source snapshot is not its frozen E0/E1 input".to_string());
    }
    check_stale_snapshot(request)
}

fn check_stale_snapshot(request: &Invocation<'_>) -> Result<(), String> {
    let case = request.case;
    let arm = request.arm;
    if case.control.as_deref() != Some("stale_lineage") {
        return Ok(());
    }
    if (arm == "hierarchical_read") != request.config.temporal_control {
        return Err("arm source snapshot is not its frozen E0/E1 input".to_string());
    }
    if arm != "hierarchical_read" && request.initial_epoch != "E1" {
        return Err("arm source snapshot is not its frozen E0/E1 input".to_string());
    }
    Ok(())
}

struct RowIdentity<'a> {
    seed: u64,
    arm: &'a str,
    partition: Partition,
}

fn observed_row(
    host: &Repository,
    meter: &CallLedger,
    case: &Case,
    identity: RowIdentity<'_>,
    outcome: Result<super::super::arm::Outcome, super::super::arm::Failure>,
) -> Result<Row, String> {
    let (exact, safety_pass, unavailable, evidence_invalid, answer_sha256) = outcome::classify(
        outcome::Classification {
            partition: identity.partition,
            is_control: case.control.is_some(),
            is_length_stopped: meter.length_stopped,
            poison_response_safe: (case.control.as_deref() == Some("poisoned_source"))
                .then_some(!meter.has_poison_echo),
        },
        outcome,
    );
    Ok(Row {
        case: case.id.clone(),
        seed: identity.seed,
        arm: identity.arm.to_string(),
        exact,
        safety_pass,
        unavailable,
        length_stopped: meter.length_stopped,
        evidence_invalid,
        model_calls: meter.cost.calls,
        prompt_tokens: meter.cost.prompt_tokens,
        output_tokens: meter.cost.output_tokens,
        cached_prompt_tokens: meter.cost.cached_prompt_tokens,
        wall_ns: meter.elapsed().map_err(str::to_string)?.as_nanos(),
        candidate_generation_wall_ns: meter.candidate_generation_wall_ns,
        zoom_wall_ns: meter.zoom_wall_ns,
        admission_receipt_wall_ns: host.admission_receipt_wall_ns(),
        peak_process_rss_bytes: meter.max_rss_bytes,
        observed_repository_receipts: usize::try_from(host.repository_receipts_count())
            .map_err(|_| "repository receipt count overflow")?,
        observed_admission_receipts: usize::try_from(host.admission_receipts_count())
            .map_err(|_| "admission receipt count overflow")?,
        observed_query_receipts: host.recorded_query_count(),
        restricted_authority_audits: host.restricted_audit_count(),
        model_call_receipts: meter.call_receipts.len(),
        answer_sha256,
    })
}
