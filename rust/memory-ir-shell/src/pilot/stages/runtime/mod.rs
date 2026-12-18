//! Runtime coordination over the image; the typed skill and adapter path live in `tooling`.

pub(super) mod tooling;

fn views(
    plan: &neural_stream_memory_ir_image_core::image::Plan,
    verified_source: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
) -> Result<neural_stream_memory_ir_core::coordinator::PolicyViews, super::super::Error> {
    let confidence =
        neural_stream_memory_ir_contracts_core::Confidence::from_confidence_ppm(800_000)
            .map_err(|_error| super::super::Error::Fixture("confidence"))?;
    let claims = plan
        .views
        .belief
        .iter()
        .map(
            |item| neural_stream_memory_ir_core::coordinator::BeliefClaim {
                content_identity: item.content_identity,
                modality: neural_stream_memory_ir_contracts_core::EpistemicModality::Observed,
                confidence,
                verified_source,
            },
        )
        .collect();
    debug_assert!(!plan.views.canonical);
    debug_assert!(!plan.views.authority_source);
    let source = neural_stream_memory_ir_core::coordinator::ViewSource {
        state_identity: plan.state_identity,
        image: plan.views.clone(),
        claims,
    };
    neural_stream_memory_ir_core::coordinator::project_views(
        &source,
        crate::coordinator::fixture::sample::bounds(None),
    )
    .map_err(|_error| super::super::Error::Fixture("policy views"))
}

fn episode(
    plan: &neural_stream_memory_ir_image_core::image::Plan,
    fence: neural_stream_memory_ir_core::coordinator::EpochFence,
    verified_source: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
) -> Result<crate::coordinator::Episode, super::super::Error> {
    let admission = neural_stream_memory_ir_core::coordinator::AdmissionRequest {
        task: neural_stream_memory_ir_core::coordinator::TaskFacts {
            task_identity: plan.task_identity,
            state_identity: plan.state_identity,
            is_open: true,
        },
        views: views(plan, verified_source)?,
        history: Vec::new(),
        protocol: crate::coordinator::fixture::sample::protocol()
            .map_err(|_error| super::super::Error::Fixture("coordination protocol"))?,
        current_time: crate::coordinator::fixture::sample::START_TIME,
        policy: neural_stream_memory_ir_core::coordinator::AdmissionPolicy {
            identity: super::super::id(0x74),
            max_history_items: 32,
            max_repeat_count: 2,
            costs: neural_stream_memory_ir_core::coordinator::AccessCosts {
                inspect_belief_count: 1,
                progress_update_count: 1,
                recall_experience_count: 3,
                memory_note_count: 2,
            },
        },
        authority: neural_stream_memory_ir_core::coordinator::AuthorityFacts {
            decision_identity: super::super::id(0x75),
            allowed: neural_stream_memory_ir_core::coordinator::ACTION_KINDS.to_vec(),
            observed_at: 0,
            valid_until: crate::coordinator::fixture::sample::BOUNDARY_TIME,
        },
        remaining_access_count: crate::coordinator::fixture::sample::TASK_BUDGET_COUNT,
    };
    let buffer = neural_stream_memory_ir_core::coordinator::open_batch(fence)
        .map_err(|_error| super::super::Error::Fixture("rollout fence"))?;
    debug_assert_eq!(admission.task.task_identity, plan.task_identity);
    debug_assert!(admission.history.is_empty());
    crate::coordinator::Episode::new(
        admission,
        buffer,
        crate::coordinator::fixture::sample::RENDER_LIMIT_BYTES,
    )
    .map_err(|_error| super::super::Error::Fixture("episode"))
}

/// Run the deterministic coordinator over the image against the shared host.
pub(super) fn coordinate(
    run: &mut super::Run,
    host: &mut super::super::simulator::Host,
) -> Result<super::Step, super::super::Error> {
    if let Some(denial) = super::admit(run, host, "memory-read") {
        return Ok(super::Step::Denied(denial));
    }
    let plan = run
        .context
        .image
        .as_ref()
        .ok_or(super::super::Error::Fixture("image plan"))?;
    let fence = fence(run, host)?;
    let verified = run.context.evidence.first().map(|entry| entry.0);
    debug_assert!(verified.is_some());
    debug_assert!(fence.opened_at < fence.closes_at);
    let start = episode(plan, fence, verified)?;
    let mut policy = crate::coordinator::DeterministicPolicy::new(
        neural_stream_memory_ir_core::coordinator::ACTION_KINDS.to_vec(),
        super::super::id(crate::coordinator::fixture::sample::NOTE),
    );
    let finished = match crate::coordinator::run(
        &mut policy,
        host,
        start,
        crate::coordinator::fixture::sample::MAX_STEPS,
    ) {
        Ok(finished) => finished,
        Err(error) => return Ok(super::Step::Denied(format!("runtime:{error:?}"))),
    };
    Ok(claim_reads(run, plan, fence.repository_epoch, &finished))
}

/// Fence the rollout to the committed epoch, or to the stale parent under its control.
fn fence(
    run: &super::Run,
    host: &super::super::simulator::Host,
) -> Result<neural_stream_memory_ir_core::coordinator::EpochFence, super::super::Error> {
    let committed = run
        .context
        .committed_epoch
        .ok_or(super::super::Error::Fixture("committed epoch"))?;
    debug_assert_ne!(run.context.parent_epoch, Some(committed));
    debug_assert!(!super::super::is_zero(host.policy_epoch));
    let repository_epoch = if run.control == super::Control::StaleCoordinator {
        run.context
            .parent_epoch
            .ok_or(super::super::Error::Fixture("parent epoch"))?
    } else {
        committed
    };
    Ok(neural_stream_memory_ir_core::coordinator::EpochFence {
        batch_identity: super::super::id(0x76),
        repository_epoch,
        policy_epoch: host.policy_epoch,
        opened_at: 0,
        closes_at: crate::coordinator::fixture::sample::BOUNDARY_TIME,
    })
}

/// Bind the finished episode's reads of the resolved claim; an unused claim denies.
fn claim_reads(
    run: &super::Run,
    plan: &neural_stream_memory_ir_image_core::image::Plan,
    repository_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    finished: &crate::coordinator::Episode,
) -> super::Step {
    let claim = run
        .context
        .resolution
        .as_ref()
        .and_then(|resolution| resolution.effect.selected_claim);
    debug_assert!(claim.is_some());
    debug_assert!(
        finished
            .reads
            .iter()
            .all(|read| read.epoch == repository_epoch)
    );
    let used = finished
        .reads
        .iter()
        .filter(|read| Some(read.content) == claim)
        .map(|read| read.content)
        .collect::<Vec<_>>();
    if used.is_empty() {
        return super::Step::Denied(format!("runtime:unused:{:?}", finished.outcomes.first()));
    }
    let input = super::super::bind(
        "neural-stream.pilot-runtime-input.v1",
        &[repository_epoch.content_identity(), plan.task_identity],
    );
    let output = super::super::bind("neural-stream.pilot-runtime.v1", &used);
    super::observed(
        [
            input,
            output,
            super::super::id(0x74),
            super::super::id(0x75),
        ],
        format!(
            "reads={} outcomes={}",
            finished.reads.len(),
            finished.outcomes.len()
        ),
    )
}
