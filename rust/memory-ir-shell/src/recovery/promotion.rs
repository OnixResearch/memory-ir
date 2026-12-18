//! Fenced failover role-promotion application flow.
//!
//! Failover stops unless the prior writer was observed fenced, the selected
//! replica is admitted, and the transition identity is idempotent. No
//! observation grants write authority to a new writer.

/// Complete fenced-failover application request.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FailoverRequest {
    /// Exact retry identities.
    pub retry: super::flow::Retry,
    /// Writer that must be fenced before another writer becomes active.
    pub prior_writer: neural_stream_memory_ir_core::recovery::WriterIdentity,
    /// Replica selected for promotion.
    pub replica_identity: neural_stream_memory_ir_core::recovery::ReplicaIdentity,
    /// Epoch the active repository reports.
    pub active_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Reviewed policy identity.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reviewed recovery policy.
    pub policy: neural_stream_memory_ir_core::recovery::BackupPolicy,
    /// Current external authority observation, when one was obtained.
    pub authority: Option<neural_stream_memory_ir_core::recovery::AuthorityFacts>,
    /// Prior observed transition retained for replay, when one exists.
    pub prior: Option<neural_stream_memory_ir_core::recovery::PriorTransition>,
    /// Explicit current time. The shell never invents one.
    pub current_time: Option<i64>,
    /// Exact adapter identity retained in the receipt.
    pub adapter_identity: String,
    /// Injected fault label, when this is a bounded drill.
    pub fault: Option<&'static str>,
}

/// Fence, transition, and record one authorized failover.
///
/// A request the core rejects as structurally invalid is rejected before the
/// prior writer is fenced, so a rejection leaves no fence that no receipt
/// records. A replica observation that names another replica than the one the
/// request selected fails with [`super::Failure::ObservationMismatch`], also
/// before the prior writer is fenced. A retained prior transition with the
/// request's own retry identities is replayed without fencing the prior
/// writer again.
pub fn execute_failover<Host>(
    host: &mut Host,
    request: FailoverRequest,
) -> Result<super::flow::Outcome, super::Failure>
where
    Host: super::ports::FailoverPort
        + super::ports::FencingPort
        + super::ports::ReceiptPort
        + super::ports::ReplicaPort,
{
    let header = super::flow::header_of(
        &request.retry,
        super::flow::HeaderSpec {
            operation: "failover",
            adapter_identity: &request.adapter_identity,
        },
    );
    if let Some(outcome) = super::flow::prior_outcome(host, &header)? {
        return Ok(outcome);
    }
    let mut receipt = super::evidence::blank(header);
    receipt.fault = request.fault;
    debug_assert!(!receipt.write_authority_claimed);
    debug_assert!(!receipt.availability_claimed);
    let replica = host
        .observe_replica(request.replica_identity)
        .map_err(|_failure| super::Failure::PortAdapter)?;
    // The core admits and promotes the replica the observation names, so an
    // observation of another replica would promote one the request never
    // selected.
    if replica.replica_identity != request.replica_identity {
        return Err(super::Failure::ObservationMismatch);
    }
    let unfenced = neural_stream_memory_ir_core::recovery::FailoverRequest {
        prior_writer: request.prior_writer,
        replica,
        active_epoch: request.active_epoch,
        idempotency_identity:
            neural_stream_memory_ir_store_core::store::IdempotencyIdentity::from_content(
                request.retry.idempotency_identity,
            ),
        request_identity: request.retry.request_identity,
        policy_identity: request.policy_identity,
        fencing: None,
        authority: request.authority,
        prior: request.prior,
        current_time: request.current_time,
    };
    let (decision, fencing) = decide_fenced(host, unfenced, request.policy)?;
    // A stop or a transition names the authority the request supplied and the
    // window it was observed valid for. A replay names none: the core replays
    // a retained prior transition before any authority gate, so that authority
    // was never checked.
    match decision {
        neural_stream_memory_ir_core::recovery::FailoverDecision::Replay(prior) => {
            receipt.status = super::evidence::Status::FailedOver;
            receipt.decision = "replay";
            receipt.active_writer_blake3 = Some(super::evidence::identity_hex(
                prior.active_writer.content_identity(),
            ));
        }
        neural_stream_memory_ir_core::recovery::FailoverDecision::Stop(stop) => {
            receipt.status = super::evidence::Status::FailoverStopped;
            receipt.decision = "stop";
            receipt.refusal = Some(super::labels::failover_stop_label(stop));
            super::evidence::binding::bind_authority(&mut receipt, request.authority);
            super::evidence::binding::bind_replica_identity(&mut receipt, request.replica_identity);
            super::evidence::binding::bind_fencing(&mut receipt, request.prior_writer, fencing);
        }
        neural_stream_memory_ir_core::recovery::FailoverDecision::Transition(plan) => {
            super::evidence::binding::bind_authority(&mut receipt, request.authority);
            record_transition(host, &mut receipt, &plan)?;
        }
    }
    debug_assert!(!receipt.write_authority_claimed);
    super::flow::finish(host, request.retry, receipt)
}

/// Decide one failover, fencing the prior writer only when the decision needs
/// the fencing result, and return the decision with that result.
///
/// Every check that rejects a request reads only the request and the replica
/// observation, never the fencing result, so the same rejection comes before
/// the fence instead of after it. A replay is decided the same way, from the
/// retained prior transition alone, and repeats no effect, so it fences
/// nothing.
fn decide_fenced<Host>(
    host: &mut Host,
    unfenced: neural_stream_memory_ir_core::recovery::FailoverRequest,
    policy: neural_stream_memory_ir_core::recovery::BackupPolicy,
) -> Result<
    (
        neural_stream_memory_ir_core::recovery::FailoverDecision,
        Option<neural_stream_memory_ir_core::recovery::FencingObservation>,
    ),
    super::Failure,
>
where
    Host: super::ports::FencingPort,
{
    match neural_stream_memory_ir_core::recovery::decide_failover(&unfenced, policy)? {
        replay @ neural_stream_memory_ir_core::recovery::FailoverDecision::Replay(_) => {
            Ok((replay, None))
        }
        neural_stream_memory_ir_core::recovery::FailoverDecision::Stop(_)
        | neural_stream_memory_ir_core::recovery::FailoverDecision::Transition(_) => {
            let fencing = observed_fencing(host, unfenced.prior_writer)?;
            let facts = neural_stream_memory_ir_core::recovery::FailoverRequest {
                fencing,
                ..unfenced
            };
            Ok((
                neural_stream_memory_ir_core::recovery::decide_failover(&facts, policy)?,
                fencing,
            ))
        }
    }
}

/// Observe the prior-writer fencing result, treating failure as unknown.
fn observed_fencing<Host>(
    host: &mut Host,
    writer: neural_stream_memory_ir_core::recovery::WriterIdentity,
) -> Result<Option<neural_stream_memory_ir_core::recovery::FencingObservation>, super::Failure>
where
    Host: super::ports::FencingPort,
{
    let Ok(observed) = host.fence_writer(writer) else {
        return Ok(None);
    };
    if observed.writer.ne(&writer) {
        return Err(super::Failure::ObservationMismatch);
    }
    Ok(Some(
        neural_stream_memory_ir_core::recovery::FencingObservation {
            fencing_identity: observed.fencing_identity,
            writer: observed.writer,
            is_fenced: observed.is_fenced,
            observed_at: observed.observed_at,
        },
    ))
}

/// Execute one admitted role transition and record only observed outcomes.
///
/// The active writer and its epoch are bound only from a confirmed
/// observation, so a stopped transition names no writer as active.
fn record_transition<Host>(
    host: &mut Host,
    receipt: &mut super::evidence::Receipt,
    plan: &neural_stream_memory_ir_core::recovery::FailoverPlan,
) -> Result<(), super::Failure>
where
    Host: super::ports::FailoverPort,
{
    super::evidence::binding::bind_failover(receipt, plan);
    let Ok(observed) = host.transition_role(plan) else {
        receipt.status = super::evidence::Status::FailoverStopped;
        receipt.decision = "stop";
        receipt.refusal = Some("transition-unobserved");
        return Ok(());
    };
    let is_confirmed = observed.is_transitioned
        && observed.active_writer.eq(&plan.active_writer)
        && observed.epoch.eq(&plan.epoch);
    if !is_confirmed {
        receipt.status = super::evidence::Status::FailoverStopped;
        receipt.decision = "stop";
        receipt.refusal = Some("transition-unobserved");
        return Ok(());
    }
    receipt.status = super::evidence::Status::FailedOver;
    receipt.decision = "transition";
    receipt.is_observed = true;
    receipt.active_writer_blake3 = Some(super::evidence::identity_hex(
        observed.active_writer.content_identity(),
    ));
    receipt.epoch_blake3 = Some(super::evidence::identity_hex(
        observed.epoch.content_identity(),
    ));
    debug_assert!(observed.is_transitioned);
    debug_assert_eq!(observed.active_writer, plan.active_writer);
    Ok(())
}
