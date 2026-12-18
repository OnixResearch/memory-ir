pub(super) fn prepared_state(
    compiled: &crate::choreography::CompiledProtocol,
) -> Result<super::model::PreparedState, crate::choreography::ChoreographyFailure> {
    let mut state = neural_stream_memory_ir_core::choreography::SessionState::new(
        compiled.contract(),
        neural_stream_memory_ir_core::choreography::SessionIdentity::from_bytes([110; 32]),
        neural_stream_memory_ir_core::choreography::ProtocolEpoch::new(1)?,
        neural_stream_memory_ir_core::choreography::CheckpointIdentity::from_bytes([111; 32]),
    )?;
    let operation = compiled
        .contract()
        .routes()
        .iter()
        .find_map(|route| route.protected_operation())
        .ok_or(crate::choreography::ChoreographyFailure::FixtureInvariant)?;
    for role in compiled.contract().participants() {
        let facts = authority(&state, *role, vec![operation])?;
        state = match neural_stream_memory_ir_core::choreography::decide_join(
            &state,
            compiled.contract(),
            neural_stream_memory_ir_core::choreography::JoinRequest {
                actor: actor(*role),
                role: *role,
                location: location(*role),
                session: state.session(),
                protocol: state.protocol(),
                epoch: state.epoch(),
            },
            &facts,
        )? {
            neural_stream_memory_ir_core::choreography::JoinDecision::Joined(next)
            | neural_stream_memory_ir_core::choreography::JoinDecision::Existing(next) => next,
        };
    }
    let (state, ordinary) = deliver(&state, compiled, 0, 120, operation)?;
    let protected_index = compiled
        .contract()
        .routes()
        .iter()
        .position(|route| route.protected_operation().is_some())
        .ok_or(crate::choreography::ChoreographyFailure::FixtureInvariant)?;
    let (state, protected) = deliver(&state, compiled, protected_index, 121, operation)?;
    let observed = neural_stream_memory_ir_core::choreography::ObservedEffect::new(
        protected.idempotency(),
        operation,
        neural_stream_memory_ir_core::choreography::ReceiptIdentity::from_bytes([122; 32]),
    )?;
    let state = neural_stream_memory_ir_core::choreography::record_effect(&state, observed)?;
    debug_assert_eq!(state.pending().len(), 2);
    debug_assert_eq!(state.observed_effects().len(), 1);
    Ok(super::model::PreparedState {
        state,
        ordinary,
        protected,
    })
}

pub(super) fn plan_fault(
    compiled: &crate::choreography::CompiledProtocol,
    prepared: &super::model::PreparedState,
) -> Result<super::model::FaultPlan, crate::choreography::ChoreographyFailure> {
    let failed_actor = actor(neural_stream_memory_ir_core::choreography::MemoryRole::Executor);
    let failed_actor_identity = identity_hex(failed_actor.bytes());
    let checkpoint_identity = identity_hex(prepared.state.checkpoint().bytes());
    let schedule = chaoscontrol_sim_core::ScheduledProtocolFault {
        sequence: super::model::FAULT_SEQUENCE,
        at_tick: super::model::FAULT_TICK,
        hook: chaoscontrol_sim_core::ProtocolFaultHook::NodeLoss {
            node_id: failed_actor_identity.clone(),
        },
    };
    let schedule_bytes = serde_json::to_vec(&schedule)
        .map_err(|_error| crate::choreography::ChoreographyFailure::ChaosControl)?;
    let schedule_digest = digest(&schedule_bytes);
    let context = fault_context(compiled, prepared);
    let decision = chaoscontrol_sim_core::plan_protocol_fault(&context, &schedule)
        .map_err(|_error| crate::choreography::ChoreographyFailure::ChaosControl)?;
    let expected = chaoscontrol_sim_core::ProtocolFaultEffect::MarkNodeLost {
        node_id: failed_actor_identity.clone(),
    };
    if decision.effect != expected {
        return Err(crate::choreography::ChoreographyFailure::ChaosControl);
    }
    debug_assert_eq!(decision.next_expected_sequence, 1);
    debug_assert!(!schedule_digest.is_empty());
    Ok(super::model::FaultPlan {
        effect: decision.effect,
        schedule_digest,
        failed_actor,
        failed_actor_identity,
        checkpoint_identity,
    })
}

fn fault_context(
    compiled: &crate::choreography::CompiledProtocol,
    prepared: &super::model::PreparedState,
) -> chaoscontrol_sim_core::ProtocolFaultContext {
    let mut known_nodes = std::collections::BTreeSet::new();
    for role in compiled.contract().participants() {
        known_nodes.insert(identity_hex(actor(*role).bytes()));
    }
    chaoscontrol_sim_core::ProtocolFaultContext {
        current_tick: super::model::FAULT_TICK,
        expected_sequence: super::model::FAULT_SEQUENCE,
        known_nodes,
        known_messages: std::collections::BTreeSet::from([
            identity_hex(prepared.ordinary.idempotency().bytes()),
            identity_hex(prepared.protected.idempotency().bytes()),
        ]),
        maximum_partition_nodes: 4,
        maximum_additional_copies: 2,
    }
}

fn deliver(
    state: &neural_stream_memory_ir_core::choreography::SessionState,
    compiled: &crate::choreography::CompiledProtocol,
    route_index: usize,
    idempotency_seed: u8,
    operation: neural_stream_memory_ir_core::choreography::OperationIdentity,
) -> Result<
    (
        neural_stream_memory_ir_core::choreography::SessionState,
        neural_stream_memory_ir_core::choreography::MessagePlan,
    ),
    crate::choreography::ChoreographyFailure,
> {
    let route = *compiled
        .contract()
        .routes()
        .get(route_index)
        .ok_or(crate::choreography::ChoreographyFailure::FixtureInvariant)?;
    let sender = authority(state, route.from(), Vec::new())?;
    let receiver = authority(state, route.to(), vec![operation])?;
    let request = neural_stream_memory_ir_core::choreography::DeliveryRequest {
        sender_actor: actor(route.from()),
        receiver_actor: actor(route.to()),
        from: route.from(),
        to: route.to(),
        kind: route.kind(),
        message_type: route.message_type(),
        session: state.session(),
        protocol: state.protocol(),
        epoch: state.epoch(),
        idempotency: neural_stream_memory_ir_core::choreography::IdempotencyIdentity::from_bytes(
            [idempotency_seed; 32],
        ),
    };
    debug_assert_eq!(request.from, route.from());
    debug_assert_eq!(request.to, route.to());
    match neural_stream_memory_ir_core::choreography::plan_delivery(
        state,
        compiled.contract(),
        request,
        &sender,
        &receiver,
    )? {
        neural_stream_memory_ir_core::choreography::DeliveryDecision::Deliver { next, plan } => {
            Ok((*next, plan))
        }
        neural_stream_memory_ir_core::choreography::DeliveryDecision::PendingReplay(_)
        | neural_stream_memory_ir_core::choreography::DeliveryDecision::PriorAcknowledgement(_) => {
            Err(crate::choreography::ChoreographyFailure::FixtureInvariant)
        }
    }
}

pub(super) fn is_stale_delivery_rejected(
    compiled: &crate::choreography::CompiledProtocol,
    old_state: &neural_stream_memory_ir_core::choreography::SessionState,
    recovered: &neural_stream_memory_ir_core::choreography::SessionState,
) -> Result<bool, crate::choreography::ChoreographyFailure> {
    let route = compiled.contract().routes()[0];
    let sender = authority(old_state, route.from(), Vec::new())?;
    let receiver = authority(old_state, route.to(), Vec::new())?;
    let request = neural_stream_memory_ir_core::choreography::DeliveryRequest {
        sender_actor: actor(route.from()),
        receiver_actor: actor(route.to()),
        from: route.from(),
        to: route.to(),
        kind: route.kind(),
        message_type: route.message_type(),
        session: old_state.session(),
        protocol: old_state.protocol(),
        epoch: old_state.epoch(),
        idempotency: neural_stream_memory_ir_core::choreography::IdempotencyIdentity::from_bytes(
            [123; 32],
        ),
    };
    debug_assert_ne!(old_state.epoch(), recovered.epoch());
    debug_assert_eq!(request.epoch, old_state.epoch());
    Ok(matches!(
        neural_stream_memory_ir_core::choreography::plan_delivery(
            recovered,
            compiled.contract(),
            request,
            &sender,
            &receiver,
        ),
        Err(neural_stream_memory_ir_core::choreography::ProtocolError::EpochMismatch)
    ))
}

fn authority(
    state: &neural_stream_memory_ir_core::choreography::SessionState,
    role: neural_stream_memory_ir_core::choreography::MemoryRole,
    operations: Vec<neural_stream_memory_ir_core::choreography::OperationIdentity>,
) -> Result<
    neural_stream_memory_ir_core::choreography::AuthorityFacts,
    crate::choreography::ChoreographyFailure,
> {
    Ok(neural_stream_memory_ir_core::choreography::AuthorityFacts {
        actor: actor(role),
        role,
        location: location(role),
        session: state.session(),
        protocol: state.protocol(),
        projection: state.projection(),
        epoch: state.epoch(),
        runtime_seal: neural_stream_memory_ir_core::choreography::RuntimeSealIdentity::from_bytes(
            [role_seed(role).saturating_add(30); 32],
        ),
        capabilities: neural_stream_memory_ir_core::choreography::CapabilityFacts::new(
            neural_stream_memory_ir_core::choreography::CapabilityDraft {
                can_join: true,
                can_send: true,
                can_receive: true,
                operations,
            },
        )?,
    })
}

const fn actor(
    role: neural_stream_memory_ir_core::choreography::MemoryRole,
) -> neural_stream_memory_ir_core::choreography::ActorIdentity {
    neural_stream_memory_ir_core::choreography::ActorIdentity::from_bytes([role_seed(role); 32])
}

const fn location(
    role: neural_stream_memory_ir_core::choreography::MemoryRole,
) -> neural_stream_memory_ir_core::choreography::LocationIdentity {
    neural_stream_memory_ir_core::choreography::LocationIdentity::from_bytes(
        [role_seed(role).saturating_add(100); 32],
    )
}

const fn role_seed(role: neural_stream_memory_ir_core::choreography::MemoryRole) -> u8 {
    match role {
        neural_stream_memory_ir_core::choreography::MemoryRole::Compiler => 1,
        neural_stream_memory_ir_core::choreography::MemoryRole::Authority => 2,
        neural_stream_memory_ir_core::choreography::MemoryRole::Repository => 3,
        neural_stream_memory_ir_core::choreography::MemoryRole::Publisher => 4,
        neural_stream_memory_ir_core::choreography::MemoryRole::Requester => 5,
        neural_stream_memory_ir_core::choreography::MemoryRole::Executor => 6,
        neural_stream_memory_ir_core::choreography::MemoryRole::Observer => 7,
        neural_stream_memory_ir_core::choreography::MemoryRole::Proposer => 8,
        neural_stream_memory_ir_core::choreography::MemoryRole::Evaluator => 9,
        neural_stream_memory_ir_core::choreography::MemoryRole::Promoter => 10,
        neural_stream_memory_ir_core::choreography::MemoryRole::Detector => 11,
    }
}

pub(super) fn digest(bytes: &[u8]) -> String {
    format!("blake3:{}", blake3::hash(bytes).to_hex())
}

pub(super) fn identity_hex(bytes: [u8; 32]) -> String {
    blake3::Hash::from_bytes(bytes).to_hex().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use neural_stream_memory_ir_core::choreography::MemoryRole;

    // Role-to-identity seeds remain distinct and stable for every role.
    #[test]
    fn role_seed_table_and_derived_identities_are_exact() {
        let cases = [
            (MemoryRole::Compiler, 1),
            (MemoryRole::Authority, 2),
            (MemoryRole::Repository, 3),
            (MemoryRole::Publisher, 4),
            (MemoryRole::Requester, 5),
            (MemoryRole::Executor, 6),
            (MemoryRole::Observer, 7),
            (MemoryRole::Proposer, 8),
            (MemoryRole::Evaluator, 9),
            (MemoryRole::Promoter, 10),
            (MemoryRole::Detector, 11),
        ];
        for (role, expected_seed) in cases {
            assert_eq!(role_seed(role), expected_seed);
            assert_eq!(actor(role).bytes(), [expected_seed; 32]);
            assert_eq!(location(role).bytes(), [expected_seed + 100; 32]);
        }
    }

    // The protocol fault schedule names the exact executor and checkpoint.
    #[test]
    fn valid_tool_effect_setup_has_exact_fault_effect() {
        let compiled = crate::choreography::compile_protocol(
            neural_stream_memory_ir_core::choreography::CriticalProtocol::ToolEffect,
        )
        .unwrap();
        let prepared = prepared_state(&compiled).unwrap();
        let plan = plan_fault(&compiled, &prepared).unwrap();
        assert_eq!(
            plan.effect,
            chaoscontrol_sim_core::ProtocolFaultEffect::MarkNodeLost {
                node_id: plan.failed_actor_identity.clone(),
            }
        );
        assert_eq!(plan.failed_actor.bytes(), [6; 32]);
        assert_eq!(plan.failed_actor_identity, identity_hex([6; 32]));
        assert_eq!(
            plan.checkpoint_identity,
            identity_hex(prepared.state.checkpoint().bytes())
        );
        assert!(plan.schedule_digest.starts_with("blake3:"));
        let schedule = chaoscontrol_sim_core::ScheduledProtocolFault {
            sequence: super::super::model::FAULT_SEQUENCE,
            at_tick: 7,
            hook: chaoscontrol_sim_core::ProtocolFaultHook::NodeLoss {
                node_id: identity_hex([6; 32]),
            },
        };
        let expected_schedule_bytes = serde_json::to_vec(&schedule).unwrap();
        assert_eq!(plan.schedule_digest, digest(&expected_schedule_bytes));
    }

    // A duplicate fixture delivery is rejected as a fixture invariant.
    #[test]
    fn duplicate_fixture_delivery_maps_to_fixture_invariant() {
        let compiled = crate::choreography::compile_protocol(
            neural_stream_memory_ir_core::choreography::CriticalProtocol::ToolEffect,
        )
        .unwrap();
        let prepared = prepared_state(&compiled).unwrap();
        let operation = compiled
            .contract()
            .routes()
            .iter()
            .find_map(|route| route.protected_operation())
            .unwrap();
        let failure = deliver(&prepared.state, &compiled, 0, 120, operation).err();
        assert_eq!(
            failure,
            Some(crate::choreography::ChoreographyFailure::FixtureInvariant)
        );
    }
}
