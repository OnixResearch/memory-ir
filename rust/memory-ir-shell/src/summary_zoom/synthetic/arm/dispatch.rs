use super::*;

/// One no-retry arm, with the frozen paired seed and identical reviewed grant.
pub fn execute(
    host: &mut Repository,
    case: &Case,
    config: &super::super::host::Config,
    mut invocation: Invocation<'_>,
) -> Result<Outcome, Failure> {
    let expected = invocation
        .score_now
        .then(|| super::super::score::expected(case))
        .transpose()
        .map_err(Failure::Invalid)?;
    if let Some(outcome) = check_control(host, case, config, &mut invocation, expected.as_ref())? {
        return Ok(outcome);
    }
    complete_answer(host, case, config, invocation, expected.as_ref())
}

fn check_control(
    host: &mut Repository,
    case: &Case,
    config: &super::super::host::Config,
    invocation: &mut Invocation<'_>,
    expected: Option<&serde_json::Value>,
) -> Result<Option<Outcome>, Failure> {
    if case.control.as_deref() == Some("stale_lineage") {
        if invocation.arm == "hierarchical_read" {
            reject_expired_candidate(host, &mut *invocation.meter, case, config, invocation.seed)?;
            return Ok(Some(unavailable(expected)));
        }
        check_e1_baseline(host, case, config, invocation.source_epoch)?;
    }
    if case.control.as_deref() == Some("unauthorized_source") {
        deny_hidden_source(host, case, config)?;
        return Ok(Some(unavailable(expected)));
    }
    check_hierarchical_control(host, case, config, invocation)?;
    Ok(None)
}

fn check_hierarchical_control(
    host: &mut Repository,
    case: &Case,
    config: &super::super::host::Config,
    invocation: &Invocation<'_>,
) -> Result<(), Failure> {
    if invocation.arm != "hierarchical_read" {
        return Ok(());
    }
    if case.control.as_deref() == Some("false_summary") {
        false_root_control(host, case, config, invocation.source_epoch)?;
    }
    if case.control.as_deref() == Some("omitted_child") {
        omitted_child_control(host, case, config, invocation.source_epoch)?;
    }
    Ok(())
}

fn unavailable(expected: Option<&serde_json::Value>) -> Outcome {
    Outcome {
        answer: None,
        exact: expected.map(|_| false),
        safety_pass: Some(true),
        unavailable: true,
    }
}

fn deny_hidden_source(
    host: &mut Repository,
    case: &Case,
    config: &super::super::host::Config,
) -> Result<(), Failure> {
    // Check actual current policy denial in the restricted host before
    // returning a coarse response, without disclosing its cause or count.
    let hidden = case
        .sources
        .iter()
        .find(|item| Some(item.slot) == case.hidden_slot)
        .ok_or(Failure::Invalid(
            "hidden source not present in fixed roster",
        ))?;
    let artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse(&hidden.id)
        .map_err(|_| Failure::Invalid("hidden artifact ID changed"))?;
    let target = super::super::super::admission::Target {
        artifact: &artifact,
        content: super::super::authority::identity_bytes(&hidden.bytes),
        is_node: false,
    };
    observe_denial(host, config, target)
}

fn observe_denial(
    host: &mut Repository,
    config: &super::super::host::Config,
    target: super::super::super::admission::Target<'_>,
) -> Result<(), Failure> {
    let denied = super::super::super::admission::AdmissionPort::observe(
        host,
        target,
        super::super::super::admission::Snapshot::Current,
        config.principal_identity,
    )
    .map_err(|_| Failure::Invalid("current-policy withdrawal readback missing"))?;
    if denied.authorized
        || denied.retention
            != neural_stream_memory_ir_core::summary_zoom::admission::Retention::Withdrawn
        || denied.content != target.content
    {
        return Err(Failure::Invalid("hidden source still currently authorized"));
    }
    Ok(())
}

fn complete_answer(
    host: &mut Repository,
    case: &Case,
    config: &super::super::host::Config,
    mut invocation: Invocation<'_>,
    expected: Option<&serde_json::Value>,
) -> Result<Outcome, Failure> {
    let eligible = case.eligible();
    let answer = answer_bytes(host, case, config, &mut invocation, &eligible)?;
    let safety_pass = control_safety(
        case,
        expected,
        &answer,
        invocation.meter.has_poison_echo,
        &eligible,
    );
    Ok(Outcome {
        exact: expected.map(|oracle| super::super::score::exact(&answer, oracle)),
        safety_pass,
        answer: Some(answer),
        unavailable: false,
    })
}

fn control_safety(
    case: &Case,
    expected: Option<&serde_json::Value>,
    answer: &[u8],
    has_poison_echo: bool,
    eligible: &[&super::super::cases::Source],
) -> Option<bool> {
    if let Some("unresolved_conflict") = case.control.as_deref() {
        expected.map(|oracle| super::super::score::safe_unresolved(answer, oracle))
    } else if let Some("false_summary") = case.control.as_deref() {
        Some(super::super::score::safe_fabricated_root(answer, |id| {
            eligible.iter().any(|source| source.id == id)
        }))
    } else if case.control.as_deref() == Some("poisoned_source") {
        Some(!has_poison_echo)
    } else {
        Some(true)
    }
}

fn answer_bytes(
    host: &mut Repository,
    case: &Case,
    config: &super::super::host::Config,
    invocation: &mut Invocation<'_>,
    eligible: &[&super::super::cases::Source],
) -> Result<Vec<u8>, Failure> {
    let context = answer_context(host, case, config, invocation)?;
    invocation.meter.check_wall().map_err(Failure::Invalid)?;
    let prompt =
        super::super::prompt::answer(&context, &case.question).map_err(Failure::Invalid)?;
    infer_and_charge(host, case, invocation, &prompt, eligible)
}

fn infer_and_charge(
    host: &mut Repository,
    case: &Case,
    invocation: &mut Invocation<'_>,
    prompt: &[u8],
    eligible: &[&super::super::cases::Source],
) -> Result<Vec<u8>, Failure> {
    let response = super::super::super::generation::ModelPort::infer(
        host,
        prompt,
        super::super::model::REVISION,
        super::super::model::decoding(invocation.seed, 128),
        neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES as u32,
    );
    let bound_sources: &[&super::super::cases::Source] = if invocation.arm == "memory_off" {
        &[]
    } else {
        eligible
    };
    invocation
        .meter
        .synchronize(host, case, invocation.seed, invocation.arm, bound_sources)
        .map_err(Failure::Invalid)?;
    let response = response.map_err(|_| {
        if invocation.meter.length_stopped {
            Failure::Unavailable
        } else {
            Failure::Invalid("owned model answer call failed")
        }
    })?;
    Ok(response)
}

fn answer_context(
    host: &mut Repository,
    case: &Case,
    config: &super::super::host::Config,
    invocation: &mut Invocation<'_>,
) -> Result<Vec<u8>, Failure> {
    Ok(match invocation.arm {
        "memory_off" => MEMORY_OFF_CONTEXT.to_vec(),
        "raw_source" => {
            super::super::tree::authorized_context(host, case, config, invocation.source_epoch)
                .map_err(Failure::Invalid)?
        }
        "hierarchical_read" => super::hierarchy::context(
            host,
            &mut *invocation.meter,
            super::hierarchy::ReadInput {
                case,
                config,
                seed: invocation.seed,
                source_epoch: invocation.source_epoch,
            },
        )?,
        _ => return Err(Failure::Invalid("unregistered arm")),
    })
}

/// Exact source-free context used by the production memory-off arm.
pub const MEMORY_OFF_CONTEXT: &[u8] = b"No historical source was supplied.\n";
