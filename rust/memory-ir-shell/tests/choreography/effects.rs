struct RuntimeFixture {
    compiled: neural_stream_memory_ir_shell::choreography::CompiledProtocol,
    session: neural_stream_memory_ir_core::choreography::SessionState,
    route: neural_stream_memory_ir_core::choreography::MessageRoute,
    operation: neural_stream_memory_ir_core::choreography::OperationIdentity,
    delivery: neural_stream_memory_ir_core::choreography::DeliveryRequest,
    sender: neural_stream_memory_ir_core::choreography::AuthorityFacts,
    receiver: neural_stream_memory_ir_core::choreography::AuthorityFacts,
}

fn runtime_fixture() -> Result<RuntimeFixture, &'static str> {
    let compiled = neural_stream_memory_ir_shell::choreography::compile_protocol(
        neural_stream_memory_ir_core::choreography::CriticalProtocol::ToolEffect,
    )
    .map_err(|_error| "protocol must compile")?;
    let session = crate::support::joined_state(&compiled)?;
    let route = compiled
        .contract()
        .routes()
        .iter()
        .copied()
        .find(|route| route.protected_operation().is_some())
        .ok_or("protected route must exist")?;
    let operation = route
        .protected_operation()
        .ok_or("protected operation must exist")?;
    let delivery = neural_stream_memory_ir_core::choreography::DeliveryRequest {
        sender_actor: crate::support::actor_for(route.from()),
        receiver_actor: crate::support::actor_for(route.to()),
        from: route.from(),
        to: route.to(),
        kind: route.kind(),
        message_type: route.message_type(),
        session: session.session(),
        protocol: session.protocol(),
        epoch: session.epoch(),
        idempotency: neural_stream_memory_ir_core::choreography::IdempotencyIdentity::from_bytes(
            [102; 32],
        ),
    };
    let sender = crate::support::core_authority(&session, route.from(), &[])?;
    let receiver = crate::support::core_authority(&session, route.to(), &[operation])?;
    debug_assert_eq!(delivery.from, route.from());
    debug_assert_eq!(delivery.to, route.to());
    Ok(RuntimeFixture {
        compiled,
        session,
        route,
        operation,
        delivery,
        sender,
        receiver,
    })
}

fn execute(
    fixture: &RuntimeFixture,
    state: &neural_stream_memory_ir_core::choreography::SessionState,
    ports: &mut crate::support::FakePorts,
) -> Result<
    neural_stream_memory_ir_shell::choreography::RuntimeOutcome,
    neural_stream_memory_ir_shell::choreography::ChoreographyFailure,
> {
    neural_stream_memory_ir_shell::choreography::execute_message(
        ports,
        neural_stream_memory_ir_shell::choreography::RuntimeRequest {
            contract: fixture.compiled.contract(),
            state,
            delivery: fixture.delivery,
            sender_authority: &fixture.sender,
            receiver_authority: &fixture.receiver,
        },
    )
}

fn observed_effect(
    fixture: &RuntimeFixture,
) -> Result<neural_stream_memory_ir_core::choreography::ObservedEffect, &'static str> {
    neural_stream_memory_ir_core::choreography::ObservedEffect::new(
        fixture.delivery.idempotency,
        fixture.operation,
        neural_stream_memory_ir_core::choreography::ReceiptIdentity::from_bytes([101; 32]),
    )
    .map_err(|_error| "effect observation must validate")
}

fn first_delivery(
    fixture: &RuntimeFixture,
    ports: &mut crate::support::FakePorts,
) -> Result<neural_stream_memory_ir_core::choreography::SessionState, &'static str> {
    let outcome = neural_stream_memory_ir_shell::choreography::execute_message(
        ports,
        neural_stream_memory_ir_shell::choreography::RuntimeRequest {
            contract: fixture.compiled.contract(),
            state: &fixture.session,
            delivery: fixture.delivery,
            sender_authority: &fixture.sender,
            receiver_authority: &fixture.receiver,
        },
    )
    .map_err(|_error| "authorized runtime request must complete")?;
    match outcome {
        neural_stream_memory_ir_shell::choreography::RuntimeOutcome::Observed {
            state,
            receipt,
        } => {
            assert!(receipt.is_new_effect_observed);
            assert!(receipt.effect.is_some());
            Ok(state)
        }
        neural_stream_memory_ir_shell::choreography::RuntimeOutcome::PriorAcknowledgement {
            ..
        } => Err("first delivery cannot be a prior acknowledgement"),
    }
}

fn replay_is_inert(
    fixture: &RuntimeFixture,
    state: &neural_stream_memory_ir_core::choreography::SessionState,
    ports: &mut crate::support::FakePorts,
) -> Result<(), &'static str> {
    let sender = crate::support::core_authority(state, fixture.route.from(), &[])?;
    let receiver = crate::support::core_authority(state, fixture.route.to(), &[fixture.operation])?;
    let prior_calls = ports.calls.clone();
    let replay = neural_stream_memory_ir_shell::choreography::execute_message(
        ports,
        neural_stream_memory_ir_shell::choreography::RuntimeRequest {
            contract: fixture.compiled.contract(),
            state,
            delivery: fixture.delivery,
            sender_authority: &sender,
            receiver_authority: &receiver,
        },
    )
    .map_err(|_error| "exact replay must return prior acknowledgement")?;
    assert!(matches!(
        replay,
        neural_stream_memory_ir_shell::choreography::RuntimeOutcome::PriorAcknowledgement { .. }
    ));
    assert_eq!(ports.calls, prior_calls);
    Ok(())
}

fn denied_effect_is_inert(fixture: &RuntimeFixture) -> Result<(), &'static str> {
    let denied_receiver =
        crate::support::core_authority(&fixture.session, fixture.route.to(), &[])?;
    let mut ports = crate::support::FakePorts::new();
    let denied = neural_stream_memory_ir_shell::choreography::execute_message(
        &mut ports,
        neural_stream_memory_ir_shell::choreography::RuntimeRequest {
            contract: fixture.compiled.contract(),
            state: &fixture.session,
            delivery: neural_stream_memory_ir_core::choreography::DeliveryRequest {
                idempotency:
                    neural_stream_memory_ir_core::choreography::IdempotencyIdentity::from_bytes(
                        [103; 32],
                    ),
                ..fixture.delivery
            },
            sender_authority: &fixture.sender,
            receiver_authority: &denied_receiver,
        },
    );
    assert!(denied.is_err());
    assert!(!ports.calls.contains(&"effect"));
    Ok(())
}

#[test]
fn core_approval_precedes_effect_and_exact_replay_is_inert() -> crate::support::TestResult {
    let fixture = runtime_fixture()?;
    let mut ports = crate::support::FakePorts::new();
    let next = first_delivery(&fixture, &mut ports)?;
    assert_eq!(ports.calls, ["deliver", "effect", "receipt"]);
    assert_eq!(ports.receipts.len(), 1);
    assert_eq!(next.observed_effects(), [observed_effect(&fixture)?]);
    replay_is_inert(&fixture, &next, &mut ports)?;
    denied_effect_is_inert(&fixture)
}

// An absent delivery receipt is refused before the effect port runs, so the
// refusal leaves no effect and a retry from the same state runs it once.
#[test]
fn absent_delivery_receipt_is_refused_before_the_effect() -> crate::support::TestResult {
    let fixture = runtime_fixture()?;
    let mut ports = crate::support::FakePorts::new();
    ports.delivery_receipt =
        neural_stream_memory_ir_core::choreography::ReceiptIdentity::from_bytes([0; 32]);
    assert_eq!(
        execute(&fixture, &fixture.session, &mut ports),
        Err(
            neural_stream_memory_ir_shell::choreography::ChoreographyFailure::Protocol(
                neural_stream_memory_ir_core::choreography::ProtocolError::InvalidIdentity {
                    field: "acknowledgement-receipt",
                },
            )
        )
    );
    assert_eq!(ports.calls, ["deliver"]);
    ports.delivery_receipt =
        neural_stream_memory_ir_core::choreography::ReceiptIdentity::from_bytes([100; 32]);
    let next = first_delivery(&fixture, &mut ports)?;
    assert_eq!(ports.calls, ["deliver", "deliver", "effect", "receipt"]);
    assert_eq!(ports.receipts.len(), 1);
    replay_is_inert(&fixture, &next, &mut ports)
}

// A failed receipt write is returned, never reported as success, and carries
// the post-effect state and the complete receipt: a retry from that state
// replays the prior acknowledgement, and record_observed records the carried
// receipt. The effect runs once.
#[test]
fn failed_receipt_write_carries_the_observed_state_and_receipt() -> crate::support::TestResult {
    let fixture = runtime_fixture()?;
    let observed = observed_effect(&fixture)?;
    let mut ports = crate::support::FakePorts::new();
    ports.fail_receipt = true;
    let Err(neural_stream_memory_ir_shell::choreography::ChoreographyFailure::ReceiptUnrecorded(
        unrecorded,
    )) = execute(&fixture, &fixture.session, &mut ports)
    else {
        return Err("a failed receipt write must carry the observed receipt");
    };
    assert_eq!(ports.calls, ["deliver", "effect", "receipt"]);
    assert!(ports.receipts.is_empty());
    assert!(unrecorded.receipt().is_new_effect_observed);
    assert_eq!(unrecorded.receipt().effect, Some(observed));
    assert_eq!(unrecorded.state().observed_effects(), [observed]);
    assert_eq!(
        neural_stream_memory_ir_shell::choreography::record_observed(
            &mut ports,
            (*unrecorded).clone()
        ),
        Err(
            neural_stream_memory_ir_shell::choreography::ChoreographyFailure::ReceiptUnrecorded(
                unrecorded.clone()
            )
        )
    );
    ports.fail_receipt = false;
    replay_is_inert(&fixture, unrecorded.state(), &mut ports)?;
    assert_eq!(
        neural_stream_memory_ir_shell::choreography::record_observed(
            &mut ports,
            (*unrecorded).clone()
        ),
        Ok(
            neural_stream_memory_ir_shell::choreography::RuntimeOutcome::Observed {
                state: unrecorded.state().clone(),
                receipt: Box::new(unrecorded.receipt().clone()),
            }
        )
    );
    assert_eq!(
        ports.calls,
        ["deliver", "effect", "receipt", "receipt", "receipt"]
    );
    assert_eq!(ports.receipts, [unrecorded.receipt().clone()]);
    Ok(())
}

// The effect port names the delivery its effect served. An observation of
// another pending message, of no message, or of another operation is refused
// before any state or receipt records it: no receipt is written, and the
// other message keeps its effect unrun instead of having it recorded as
// observed while this message is acknowledged without one.
#[test]
fn effect_observation_for_another_message_is_refused() -> crate::support::TestResult {
    let fixture = runtime_fixture()?;
    let other = neural_stream_memory_ir_core::choreography::DeliveryRequest {
        idempotency: neural_stream_memory_ir_core::choreography::IdempotencyIdentity::from_bytes(
            [104; 32],
        ),
        ..fixture.delivery
    };
    let Ok(neural_stream_memory_ir_core::choreography::DeliveryDecision::Deliver {
        next: pending,
        ..
    }) = neural_stream_memory_ir_core::choreography::plan_delivery(
        &fixture.session,
        fixture.compiled.contract(),
        other,
        &fixture.sender,
        &fixture.receiver,
    )
    else {
        return Err("the other protected message must be delivered");
    };
    let observation = |idempotency, operation| {
        neural_stream_memory_ir_core::choreography::ObservedEffect::new(
            idempotency,
            operation,
            neural_stream_memory_ir_core::choreography::ReceiptIdentity::from_bytes([101; 32]),
        )
        .map_err(|_error| "effect observation must validate")
    };
    let other_effect = observation(other.idempotency, fixture.operation)?;
    let other_observed =
        neural_stream_memory_ir_core::choreography::record_effect(&pending, other_effect)
            .map_err(|_error| "the other message's effect must record")?;
    for (state, misbound) in [
        (&*pending, other_effect),
        (&other_observed, other_effect),
        (
            &*pending,
            observation(
                neural_stream_memory_ir_core::choreography::IdempotencyIdentity::from_bytes(
                    [105; 32],
                ),
                fixture.operation,
            )?,
        ),
        (
            &*pending,
            observation(
                fixture.delivery.idempotency,
                neural_stream_memory_ir_core::choreography::OperationIdentity::from_bytes([55; 32]),
            )?,
        ),
    ] {
        let mut ports = crate::support::FakePorts::new();
        ports.observation = Some(misbound);
        assert_eq!(
            execute(&fixture, state, &mut ports),
            Err(
                neural_stream_memory_ir_shell::choreography::ChoreographyFailure::Protocol(
                    neural_stream_memory_ir_core::choreography::ProtocolError::EffectObservationMismatch,
                )
            )
        );
        assert_eq!(ports.calls, ["deliver", "effect"]);
        assert!(ports.receipts.is_empty());
    }
    let mut ports = crate::support::FakePorts::new();
    let Ok(neural_stream_memory_ir_shell::choreography::RuntimeOutcome::Observed {
        state,
        receipt,
    }) = execute(&fixture, &pending, &mut ports)
    else {
        return Err("an observation of the executed message must be recorded");
    };
    assert_eq!(receipt.effect, Some(observed_effect(&fixture)?));
    assert!(receipt.is_new_effect_observed);
    assert_eq!(state.observed_effects(), [observed_effect(&fixture)?]);
    assert_eq!(ports.calls, ["deliver", "effect", "receipt"]);
    Ok(())
}
