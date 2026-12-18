#[test]
fn four_protocols_project_deterministically_without_effect_authority() -> crate::support::TestResult
{
    for kind in crate::support::protocol_kinds() {
        let compiled = neural_stream_memory_ir_shell::choreography::compile_protocol(kind)
            .map_err(|_error| "protocol must compile")?;
        let replay = neural_stream_memory_ir_shell::choreography::compile_protocol(kind)
            .map_err(|_error| "protocol replay must compile")?;
        assert_eq!(compiled, replay);
        assert_eq!(compiled.quotations().len(), 4);
        assert!(
            compiled
                .quotations()
                .iter()
                .all(|local| !local.effect_authority() && local.terminal_count() > 0)
        );
        assert!(!compiled.observation().has_effect_authority);
        assert!(compiled.observation().is_canonical_preserves);
    }
    Ok(())
}

#[test]
fn every_projected_send_has_one_matching_receive() -> crate::support::TestResult {
    for kind in crate::support::protocol_kinds() {
        let compiled = neural_stream_memory_ir_shell::choreography::compile_protocol(kind)
            .map_err(|_error| "protocol must compile")?;
        let steps = compiled
            .quotations()
            .iter()
            .flat_map(|local| {
                local.steps().iter().map(move |step| {
                    (
                        local.role(),
                        step.direction(),
                        step.peer(),
                        step.label(),
                        step.payload().as_str(),
                        step.owned_value(),
                    )
                })
            })
            .collect::<Vec<_>>();
        assert_eq!(steps.len(), 8);
        for (role, direction, peer, label, payload, value) in &steps {
            let opposite = opposite(*direction);
            let matches = steps.iter().filter(|candidate| {
                candidate.0 == *peer
                    && candidate.1 == opposite
                    && candidate.2 == *role
                    && candidate.3 == *label
                    && candidate.4 == *payload
                    && candidate.5 == *value
            });
            assert_eq!(matches.count(), 1);
        }
    }
    Ok(())
}

#[test]
fn consumer_negative_projectability_controls_pass() -> crate::support::TestResult {
    let report = neural_stream_memory_ir_shell::choreography::campaign::evaluate()
        .map_err(|_error| "fixture must run")?;
    assert!(report.is_all_passed);
    assert_eq!(report.protocols.len(), 4);
    assert!(report.controls.iter().all(|control| control.is_passed));
    assert!(report.recovery.is_deterministic_replay);
    assert!(report.recovery.is_changed_output_detected);
    assert!(report.recovery.is_stale_reference_rejected);
    assert!(report.recovery.is_observed_effect_not_repeated);
    assert_eq!(report.recovery.replay_count, 1);
    assert_eq!(report.recovery.suppressed_effect_count, 1);
    assert!(!report.recovery.has_effect_authority);
    Ok(())
}

const fn opposite(
    direction: neural_stream_memory_ir_shell::choreography::LocalDirection,
) -> neural_stream_memory_ir_shell::choreography::LocalDirection {
    match direction {
        neural_stream_memory_ir_shell::choreography::LocalDirection::Send => {
            neural_stream_memory_ir_shell::choreography::LocalDirection::Receive
        }
        neural_stream_memory_ir_shell::choreography::LocalDirection::Receive => {
            neural_stream_memory_ir_shell::choreography::LocalDirection::Send
        }
        neural_stream_memory_ir_shell::choreography::LocalDirection::SendOwned => {
            neural_stream_memory_ir_shell::choreography::LocalDirection::ReceiveOwned
        }
        neural_stream_memory_ir_shell::choreography::LocalDirection::ReceiveOwned => {
            neural_stream_memory_ir_shell::choreography::LocalDirection::SendOwned
        }
    }
}
