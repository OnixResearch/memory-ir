/// Execute only delivery and effect plans admitted by the functional core.
///
/// An absent delivery receipt is refused before any effect runs. An effect
/// observation that names another message or operation than the executed
/// plan is refused with
/// [`neural_stream_memory_ir_core::choreography::ProtocolError::EffectObservationMismatch`]
/// before any state or receipt records it.
///
/// # Errors
///
/// Returns core and port failures. A failed receipt write returns
/// [`crate::choreography::ChoreographyFailure::ReceiptUnrecorded`]: the effect
/// happened, and [`record_observed`] finishes the message from its payload.
pub fn execute_message<P: super::RuntimePorts>(
    ports: &mut P,
    request: super::RuntimeRequest<'_>,
) -> Result<super::RuntimeOutcome, crate::choreography::ChoreographyFailure> {
    let delivery = neural_stream_memory_ir_core::choreography::plan_delivery(
        request.state,
        request.contract,
        request.delivery,
        request.sender_authority,
        request.receiver_authority,
    )?;
    let (state, plan) = match delivery {
        neural_stream_memory_ir_core::choreography::DeliveryDecision::PriorAcknowledgement(
            receipt,
        ) => {
            return Ok(super::RuntimeOutcome::PriorAcknowledgement {
                state: request.state.clone(),
                receipt,
            });
        }
        neural_stream_memory_ir_core::choreography::DeliveryDecision::PendingReplay(plan) => {
            (request.state.clone(), plan)
        }
        neural_stream_memory_ir_core::choreography::DeliveryDecision::Deliver { next, plan } => {
            (*next, plan)
        }
    };
    let (state, receipt) = observe(ports, state, plan, request.receiver_authority)?;
    debug_assert!(!state.pending().contains(&plan));
    debug_assert_eq!(receipt.message, plan);
    record_observed(ports, super::UnrecordedReceipt { state, receipt })
}

/// Record the receipt of an observed message, calling only the receipt port.
///
/// [`execute_message`] ends here. After it returns
/// [`crate::choreography::ChoreographyFailure::ReceiptUnrecorded`], pass that
/// payload here to finish without another delivery or effect; success returns
/// the outcome the failed call would have returned. The returned state is the
/// state right after the original message, so a caller that has since
/// delivered from the payload's state keeps its later state and uses only the
/// receipt.
///
/// # Errors
///
/// Returns `ReceiptUnrecorded` with the same payload when the receipt port
/// fails again.
pub fn record_observed<P: super::RuntimePorts>(
    ports: &mut P,
    observed: super::UnrecordedReceipt,
) -> Result<super::RuntimeOutcome, crate::choreography::ChoreographyFailure> {
    if ports.record_receipt(&observed.receipt).is_err() {
        return Err(crate::choreography::ChoreographyFailure::ReceiptUnrecorded(
            Box::new(observed),
        ));
    }
    Ok(super::RuntimeOutcome::Observed {
        state: observed.state,
        receipt: Box::new(observed.receipt),
    })
}

fn observe<P: super::RuntimePorts>(
    ports: &mut P,
    mut state: neural_stream_memory_ir_core::choreography::SessionState,
    plan: neural_stream_memory_ir_core::choreography::MessagePlan,
    authority: &neural_stream_memory_ir_core::choreography::AuthorityFacts,
) -> Result<
    (
        neural_stream_memory_ir_core::choreography::SessionState,
        super::RuntimeReceipt,
    ),
    crate::choreography::ChoreographyFailure,
> {
    let delivery_receipt = ports.deliver_message(plan)?;
    // record_acknowledgement refuses an absent receipt too, but only after the
    // effect; refusing it here leaves no effect behind.
    if delivery_receipt.bytes() == [0; 32] {
        return Err(
            neural_stream_memory_ir_core::choreography::ProtocolError::InvalidIdentity {
                field: "acknowledgement-receipt",
            }
            .into(),
        );
    }
    let (effect, is_new_effect_observed) = observe_effect(ports, &mut state, plan, authority)?;
    debug_assert!(state.pending().contains(&plan));
    debug_assert_eq!(plan.epoch(), state.epoch());
    state = neural_stream_memory_ir_core::choreography::record_acknowledgement(
        &state,
        plan,
        delivery_receipt,
    )?;
    Ok((
        state,
        super::RuntimeReceipt {
            message: plan,
            delivery_receipt,
            effect,
            is_new_effect_observed,
            claim: "observed-message-delivery-and-authorized-effect-result",
            non_claims: [
                "no-delivery-guarantee-outside-the-selected-adapter",
                "no-neural-truth-or-goal-alignment",
                "no-authorization-from-protocol-shape-alone",
            ],
        },
    ))
}

fn observe_effect<P: super::RuntimePorts>(
    ports: &mut P,
    state: &mut neural_stream_memory_ir_core::choreography::SessionState,
    plan: neural_stream_memory_ir_core::choreography::MessagePlan,
    authority: &neural_stream_memory_ir_core::choreography::AuthorityFacts,
) -> Result<
    (
        Option<neural_stream_memory_ir_core::choreography::ObservedEffect>,
        bool,
    ),
    crate::choreography::ChoreographyFailure,
> {
    if plan.protected_operation().is_none() {
        return Ok((None, false));
    }
    match neural_stream_memory_ir_core::choreography::plan_effect(state, plan, authority)? {
        neural_stream_memory_ir_core::choreography::EffectDecision::Execute(effect_plan) => {
            let observed = ports.execute_effect(effect_plan)?;
            // The port names the delivery its effect served, and record_effect
            // files an observation under whichever pending message it names. One
            // of another message or operation is refused before anything records
            // it.
            let bound = neural_stream_memory_ir_core::choreography::ObservedEffect::new(
                effect_plan.message.idempotency(),
                effect_plan.operation,
                observed.receipt(),
            )?;
            if observed != bound {
                return Err(
                    neural_stream_memory_ir_core::choreography::ProtocolError::EffectObservationMismatch
                        .into(),
                );
            }
            *state = neural_stream_memory_ir_core::choreography::record_effect(state, observed)?;
            Ok((Some(observed), true))
        }
        neural_stream_memory_ir_core::choreography::EffectDecision::PriorObservation(observed) => {
            Ok((Some(observed), false))
        }
    }
}
