/// Run one pure ChaosControl campaign after projection fixtures pass.
///
/// The campaign runs a second time from the same inputs. It reports a
/// deterministic replay only when that run reproduces the first run's
/// history and output bytes and its receipt.
pub fn run_recovery_campaign(
    compiled: &crate::choreography::CompiledProtocol,
) -> Result<super::model::RecoveryCampaign, crate::choreography::ChoreographyFailure> {
    let first = run_once(compiled)?;
    let replay = run_once(compiled)?;
    report(compiled, first, &replay)
}

/// Publish the first run with the flags its comparisons observed.
fn report(
    compiled: &crate::choreography::CompiledProtocol,
    first: super::model::CampaignRun,
    replay: &super::model::CampaignRun,
) -> Result<super::model::RecoveryCampaign, crate::choreography::ChoreographyFailure> {
    let is_deterministic_replay = is_replayed(&first, replay)?;
    let is_changed_output_detected = is_changed_output_detected(compiled, &first)?;
    debug_assert!(is_changed_output_detected);
    Ok(super::model::RecoveryCampaign {
        chaoscontrol_revision: super::model::CHAOSCONTROL_REVISION,
        seed: super::model::CAMPAIGN_SEED,
        schedule_digest: first.fault.schedule_digest,
        failed_actor_identity: first.fault.failed_actor_identity,
        checkpoint_identity: first.fault.checkpoint_identity,
        replacement_location_identity: super::setup::identity_hex([202; 32]),
        replay_count: first.recovered.output.replay_count,
        suppressed_effect_count: first.recovered.output.suppressed_effect_count,
        next_epoch: first.recovered.output.next_epoch,
        is_stale_reference_rejected: first.recovered.output.is_stale_reference_rejected,
        is_observed_effect_not_repeated: first.recovered.output.is_observed_effect_not_repeated,
        is_deterministic_replay,
        is_changed_output_detected,
        receipt: first.receipt,
        has_effect_authority: false,
        non_claim: "adapter-protocol-simulation-only-not-kvm-or-production-recovery-proof",
    })
}

/// Prepare, fault, recover, and receipt one exact run of the campaign.
fn run_once(
    compiled: &crate::choreography::CompiledProtocol,
) -> Result<super::model::CampaignRun, crate::choreography::ChoreographyFailure> {
    let prepared = super::setup::prepared_state(compiled)?;
    let fault = super::setup::plan_fault(compiled, &prepared)?;
    let recovered = recover(compiled, &prepared, &fault)?;
    let receipt = chaoscontrol_sim_core::build_protocol_simulation_receipt(
        super::bindings::campaign_config(compiled, fault.schedule_digest.clone()),
        &recovered.history_bytes,
        &recovered.output_bytes,
    )
    .map_err(|_error| crate::choreography::ChoreographyFailure::ChaosControl)?;
    Ok(super::model::CampaignRun {
        fault,
        recovered,
        receipt,
    })
}

fn recover(
    compiled: &crate::choreography::CompiledProtocol,
    prepared: &super::model::PreparedState,
    fault: &super::model::FaultPlan,
) -> Result<super::model::RecoveryOutput, crate::choreography::ChoreographyFailure> {
    let next_epoch = prepared.state.epoch().successor()?;
    let plan = neural_stream_memory_ir_core::choreography::plan_recovery(
        &prepared.state,
        compiled.contract(),
        neural_stream_memory_ir_core::choreography::RecoveryRequest {
            session: prepared.state.session(),
            protocol: prepared.state.protocol(),
            current_epoch: prepared.state.epoch(),
            next_epoch,
            checkpoint: prepared.state.checkpoint(),
            next_checkpoint:
                neural_stream_memory_ir_core::choreography::CheckpointIdentity::from_bytes(
                    [201; 32],
                ),
            failed_role: neural_stream_memory_ir_core::choreography::MemoryRole::Executor,
            failed_actor: fault.failed_actor,
            replacement_actor:
                neural_stream_memory_ir_core::choreography::ActorIdentity::from_bytes([200; 32]),
            replacement_location:
                neural_stream_memory_ir_core::choreography::LocationIdentity::from_bytes([202; 32]),
        },
    )?;
    let output = super::model::CampaignOutput {
        replay_count: plan.replay().len(),
        suppressed_effect_count: plan.suppressed().len(),
        next_epoch: plan.state().epoch().value(),
        is_stale_reference_rejected: super::setup::is_stale_delivery_rejected(
            compiled,
            &prepared.state,
            plan.state(),
        )?,
        is_observed_effect_not_repeated: plan
            .suppressed()
            .iter()
            .any(|item| item.idempotency == prepared.protected.idempotency()),
    };
    let history = super::model::CampaignHistory {
        seed: super::model::CAMPAIGN_SEED,
        fault: &fault.effect,
        failed_actor: fault.failed_actor_identity.as_str(),
        checkpoint: fault.checkpoint_identity.as_str(),
        pending_messages: prepared.state.pending().len(),
        observed_effects: prepared.state.observed_effects().len(),
    };
    let history_bytes = serde_json::to_vec(&history)
        .map_err(|_error| crate::choreography::ChoreographyFailure::ChaosControl)?;
    let output_bytes = serde_json::to_vec(&output)
        .map_err(|_error| crate::choreography::ChoreographyFailure::ChaosControl)?;
    debug_assert_eq!(output.replay_count, 1);
    debug_assert_eq!(output.suppressed_effect_count, 1);
    Ok(super::model::RecoveryOutput {
        output,
        history_bytes,
        output_bytes,
    })
}

/// Whether a second run reproduced the first: the same history and output
/// bytes, and receipts ChaosControl compares as equal.
fn is_replayed(
    first: &super::model::CampaignRun,
    replay: &super::model::CampaignRun,
) -> Result<bool, crate::choreography::ChoreographyFailure> {
    let comparison = chaoscontrol_sim_core::compare_protocol_simulation_receipts(
        &first.receipt,
        &replay.receipt,
    )
    .map_err(|_error| crate::choreography::ChoreographyFailure::ChaosControl)?;
    Ok(
        first.recovered.history_bytes == replay.recovered.history_bytes
            && first.recovered.output_bytes == replay.recovered.output_bytes
            && comparison.matched,
    )
}

/// Whether ChaosControl reports an output mismatch for the first run's
/// history with a changed output.
fn is_changed_output_detected(
    compiled: &crate::choreography::CompiledProtocol,
    first: &super::model::CampaignRun,
) -> Result<bool, crate::choreography::ChoreographyFailure> {
    let output = &first.recovered.output_bytes;
    let mut changed_output = Vec::with_capacity(output.len().saturating_add(7));
    changed_output.extend_from_slice(output);
    changed_output.extend_from_slice(b"changed");
    let changed = chaoscontrol_sim_core::build_protocol_simulation_receipt(
        super::bindings::campaign_config(compiled, first.fault.schedule_digest.clone()),
        &first.recovered.history_bytes,
        &changed_output,
    )
    .map_err(|_error| crate::choreography::ChoreographyFailure::ChaosControl)?;
    let comparison =
        chaoscontrol_sim_core::compare_protocol_simulation_receipts(&first.receipt, &changed)
            .map_err(|_error| crate::choreography::ChoreographyFailure::ChaosControl)?;
    debug_assert!(changed_output.len() > output.len());
    debug_assert!(!comparison.matched);
    Ok(comparison.mismatch.is_some_and(|mismatch| {
        mismatch.class == chaoscontrol_sim_core::ProtocolReplayMismatchClass::Output
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Recovery results and receipts remain independent of Vec capacity hints.
    #[test]
    fn recovery_campaign_preserves_exact_capacity_independent_observations() {
        let compiled = crate::choreography::compile_protocol(
            neural_stream_memory_ir_core::choreography::CriticalProtocol::ToolEffect,
        )
        .unwrap();
        let campaign = run_recovery_campaign(&compiled).unwrap();
        assert_eq!(campaign.seed, 20_260_904);
        assert_eq!(campaign.replay_count, 1);
        assert_eq!(campaign.suppressed_effect_count, 1);
        assert_eq!(campaign.next_epoch, 2);
        assert!(campaign.is_stale_reference_rejected);
        assert!(campaign.is_observed_effect_not_repeated);
        assert!(campaign.is_deterministic_replay);
        assert!(campaign.is_changed_output_detected);
        assert!(!campaign.has_effect_authority);
    }

    // The published replay flag compares a second run with the first: history
    // bytes, output bytes, and receipt must each match. Each replay below
    // differs from the first run in one of them only, and the published
    // receipt stays the first run's.
    #[test]
    fn replay_must_reproduce_the_first_run_bytes_and_receipt() {
        let compiled = crate::choreography::compile_protocol(
            neural_stream_memory_ir_core::choreography::CriticalProtocol::ToolEffect,
        )
        .unwrap();
        let published = |replay: &super::super::model::CampaignRun| {
            let campaign = report(&compiled, run_once(&compiled).unwrap(), replay).unwrap();
            assert_eq!(campaign.receipt, run_once(&compiled).unwrap().receipt);
            assert!(campaign.is_changed_output_detected);
            campaign.is_deterministic_replay
        };
        assert!(published(&run_once(&compiled).unwrap()));

        let mut history = run_once(&compiled).unwrap();
        history.recovered.history_bytes.push(b' ');
        let mut output = run_once(&compiled).unwrap();
        output.recovered.output_bytes.push(b' ');
        let mut receipt = run_once(&compiled).unwrap();
        receipt.receipt = chaoscontrol_sim_core::build_protocol_simulation_receipt(
            super::super::bindings::campaign_config(
                &compiled,
                format!("blake3:{}", "11".repeat(32)),
            ),
            &receipt.recovered.history_bytes,
            &receipt.recovered.output_bytes,
        )
        .unwrap();
        for replay in [history, output, receipt] {
            assert!(!published(&replay));
        }
    }
}
