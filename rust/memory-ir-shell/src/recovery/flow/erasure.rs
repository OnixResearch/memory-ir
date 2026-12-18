//! Retention-propagation flow over every enumerated copy.
//!
//! The core decides which copies are in scope. This shell applies one
//! operation to each pending copy, folds only observed outcomes back into
//! domain facts, and never reports an unobserved copy as erased. The copy port
//! also reports whether its enumeration was observed complete; without that
//! observation no propagation is recorded complete.

/// Enumerate, propagate, and record one retention decision over copies.
///
/// An enumeration observes no copy outcome; only an operation on the copy
/// does. An enumeration that reports an outcome for any copy fails with
/// [`super::super::Failure::ObservationMismatch`] before any copy operation.
pub fn execute_propagation<Host>(
    host: &mut Host,
    request: super::PropagationRequest,
) -> Result<super::Outcome, super::super::Failure>
where
    Host: super::super::ports::CopyPort + super::super::ports::ReceiptPort,
{
    let header = super::header_of(
        &request.retry,
        super::HeaderSpec {
            operation: "propagation",
            adapter_identity: &request.adapter_identity,
        },
    );
    if let Some(outcome) = super::prior_outcome(host, &header)? {
        return Ok(outcome);
    }
    let mut receipt = super::super::evidence::blank(header);
    receipt.fault = request.fault;
    debug_assert!(!receipt.write_authority_claimed);
    debug_assert!(!receipt.durable_copy_claimed);
    let enumeration = host
        .enumerate_copies(request.payload_identity)
        .map_err(|_failure| super::super::Failure::PortAdapter)?;
    // An outcome in the enumeration would be folded in as observed, and a
    // copy it resolves never operated on, although no operation observed it.
    if enumeration.copies.iter().any(|copy| copy.outcome.is_some()) {
        return Err(super::super::Failure::ObservationMismatch);
    }
    let in_scope = copy_count(&enumeration.copies)?;
    let decided = neural_stream_memory_ir_core::recovery::decide_propagation(&core_request(
        &request,
        enumeration.copies.clone(),
        enumeration.is_complete,
    ))?;
    match decided {
        neural_stream_memory_ir_core::recovery::PropagationDecision::Refuse(refusal) => {
            receipt.decision = "refuse";
            receipt.refusal = Some(super::super::labels::propagation_refusal_label(refusal));
            super::super::evidence::binding::bind_copies(&mut receipt, in_scope, &[]);
        }
        neural_stream_memory_ir_core::recovery::PropagationDecision::Withhold(plan) => {
            receipt.status = super::super::evidence::Status::CopiesWithheld;
            receipt.decision = "withhold";
            receipt.refusal = Some(HOLD_REFUSAL);
            super::super::evidence::binding::bind_hold(&mut receipt, plan.hold_identity);
            super::super::evidence::binding::bind_copies(&mut receipt, in_scope, &plan.pending);
        }
        neural_stream_memory_ir_core::recovery::PropagationDecision::Complete(plan)
        | neural_stream_memory_ir_core::recovery::PropagationDecision::Incomplete(plan) => {
            apply_plan(host, &request, &mut receipt, &plan, &enumeration)?;
        }
    }
    super::finish(host, request.retry, receipt)
}

/// Apply one admitted plan, then fold the second decision over observed copies.
fn apply_plan<Host>(
    host: &mut Host,
    request: &super::PropagationRequest,
    receipt: &mut super::super::evidence::Receipt,
    plan: &neural_stream_memory_ir_core::recovery::PropagationPlan,
    enumeration: &super::super::ports::CopyEnumeration,
) -> Result<(), super::super::Failure>
where
    Host: super::super::ports::CopyPort,
{
    let in_scope = copy_count(&enumeration.copies)?;
    debug_assert!(!receipt.durable_copy_claimed);
    let observed = apply_copies(host, request, plan, receipt, &enumeration.copies)?;
    debug_assert_eq!(observed.len(), plan.pending.len());
    // The second decision covers the copies the first left pending; with the
    // copies the first already resolved they are the same enumeration, so the
    // port's observation of its completeness still applies.
    let second = neural_stream_memory_ir_core::recovery::decide_propagation(&core_request(
        request,
        observed,
        enumeration.is_complete,
    ))?;
    match second {
        neural_stream_memory_ir_core::recovery::PropagationDecision::Complete(plan) => {
            record_second(
                receipt,
                super::super::evidence::Status::CopiesComplete,
                "complete",
                &plan,
                in_scope,
            );
        }
        neural_stream_memory_ir_core::recovery::PropagationDecision::Incomplete(plan) => {
            record_second(
                receipt,
                super::super::evidence::Status::CopiesIncomplete,
                "incomplete",
                &plan,
                in_scope,
            );
        }
        neural_stream_memory_ir_core::recovery::PropagationDecision::Withhold(plan) => {
            record_second(
                receipt,
                super::super::evidence::Status::CopiesWithheld,
                "withhold",
                &plan,
                in_scope,
            );
            receipt.refusal = Some(HOLD_REFUSAL);
        }
        neural_stream_memory_ir_core::recovery::PropagationDecision::Refuse(refusal) => {
            receipt.decision = "refuse";
            receipt.refusal = Some(super::super::labels::propagation_refusal_label(refusal));
        }
    }
    Ok(())
}

/// Refusal label of a propagation an active hold withholds, whether the first
/// decision saw the hold or a copy reported it after its operation.
const HOLD_REFUSAL: &str = "hold-retains-copies";

/// Record the second propagation decision over observed copy outcomes.
fn record_second(
    receipt: &mut super::super::evidence::Receipt,
    status: super::super::evidence::Status,
    decision_label: &'static str,
    plan: &neural_stream_memory_ir_core::recovery::PropagationPlan,
    in_scope: u32,
) {
    receipt.status = status;
    receipt.decision = decision_label;
    receipt.is_observed = matches!(status, super::super::evidence::Status::CopiesComplete);
    super::super::evidence::binding::bind_hold(receipt, plan.hold_identity);
    super::super::evidence::binding::bind_copies(receipt, in_scope, &plan.pending);
}

/// Build one core propagation request over already enumerated copies.
fn core_request(
    request: &super::PropagationRequest,
    copies: Vec<neural_stream_memory_ir_core::recovery::CopyFacts>,
    is_enumeration_complete: bool,
) -> neural_stream_memory_ir_core::recovery::PropagationRequest {
    neural_stream_memory_ir_core::recovery::PropagationRequest {
        payload_identity: request.payload_identity,
        policy_identity: request.policy_identity,
        operation: request.operation,
        active_hold: request.active_hold,
        copies,
        is_enumeration_complete,
        max_copies: request.max_copies,
        current_time: request.current_time,
    }
}

fn copy_count(
    copies: &[neural_stream_memory_ir_core::recovery::CopyFacts],
) -> Result<u32, super::super::Failure> {
    u32::try_from(copies.len()).map_err(|_error| super::super::Failure::Fixture)
}

/// Apply one operation to every pending copy and collect observed outcomes.
fn apply_copies<Host>(
    host: &mut Host,
    request: &super::PropagationRequest,
    plan: &neural_stream_memory_ir_core::recovery::PropagationPlan,
    receipt: &mut super::super::evidence::Receipt,
    enumerated: &[neural_stream_memory_ir_core::recovery::CopyFacts],
) -> Result<Vec<neural_stream_memory_ir_core::recovery::CopyFacts>, super::super::Failure>
where
    Host: super::super::ports::CopyPort,
{
    let mut observed = Vec::with_capacity(plan.pending.len());
    for copy in &plan.pending {
        let outcome = host
            .apply_copy(request.operation, copy.copy_identity)
            .map_or(
                neural_stream_memory_ir_core::recovery::CopyOutcome::Uncertain,
                observed_outcome,
            );
        receipt.effects.push(super::super::evidence::Effect {
            class: "copy",
            subject: super::super::labels::copy_label(*copy),
            action: super::super::labels::copy_operation_label(request.operation),
            adapter_identity: Some(request.adapter_identity.clone()),
            outcome: super::super::labels::copy_outcome_label(outcome),
            is_observed: !matches!(
                outcome,
                neural_stream_memory_ir_core::recovery::CopyOutcome::Uncertain
            ),
        });
        observed.push(neural_stream_memory_ir_core::recovery::CopyFacts {
            copy_identity: copy.copy_identity,
            role: copy.role,
            retention: retention_of(enumerated, *copy)?,
            outcome: Some(outcome),
        });
    }
    debug_assert_eq!(observed.len(), plan.pending.len());
    debug_assert!(observed.len() <= usize::from(request.max_copies));
    Ok(observed)
}

/// Return one reported copy outcome, or `Uncertain` when it reports the copy
/// retained under a hold with the all-zero absent identity.
///
/// Such a hold names nothing, so the report observes no outcome, just as a
/// failed adapter call observes none. Folded as uncertain it leaves the copy
/// pending; kept as reported, the second decision would reject it after other
/// copies were already purged, and no receipt would record those purges.
fn observed_outcome(
    outcome: neural_stream_memory_ir_core::recovery::CopyOutcome,
) -> neural_stream_memory_ir_core::recovery::CopyOutcome {
    let is_absent_hold = matches!(
        outcome,
        neural_stream_memory_ir_core::recovery::CopyOutcome::Retained {
            retention: neural_stream_memory_ir_core::recovery::RetentionClass::Held {
                hold_identity
            }
        } if hold_identity.digest_bytes() == [0; 32]
    );
    if is_absent_hold {
        return neural_stream_memory_ir_core::recovery::CopyOutcome::Uncertain;
    }
    outcome
}

/// Return the declared retention class of one enumerated copy.
fn retention_of(
    enumerated: &[neural_stream_memory_ir_core::recovery::CopyFacts],
    copy: neural_stream_memory_ir_core::recovery::CopyRef,
) -> Result<neural_stream_memory_ir_core::recovery::RetentionClass, super::super::Failure> {
    let facts = enumerated
        .iter()
        .find(|item| item.copy_identity == copy.copy_identity)
        .ok_or(super::super::Failure::ObservationMismatch)?;
    Ok(facts.retention)
}
