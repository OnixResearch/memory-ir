//! Frozen campaign, fallback, and lifecycle admission controls.

use super::*;

#[test]
fn complete_synthetic_campaign_satisfies_every_frozen_control() -> TestResult {
    let campaign = evaluate(artifacts("campaign")?).map_err(|error| format!("{error:?}"))?;
    assert_eq!(campaign.arms.len(), 9);
    assert_eq!(campaign.benefit.len(), 3);
    assert_eq!(campaign.base_regression.len(), 3);
    assert_eq!(campaign.replay.partitions_replayed, 3);
    assert_eq!(campaign.training.steps, 200);
    assert_eq!(campaign.products.len(), 2);
    assert!(campaign.replay.is_repeatable);
    assert!(!campaign.cost.wall_time_included);
    assert!(campaign.corruption.iter().all(|row| row.is_passed));
    let failed: Vec<&str> = campaign
        .controls
        .iter()
        .filter(|row| !row.is_passed)
        .map(|row| row.name)
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
    assert!(campaign.all_passed);
    assert!(matches!(
        campaign.verdict,
        "ADAPTER_BENEFIT" | "NO_ADAPTER_BENEFIT" | "ADAPTER_REJECTED"
    ));
    assert_eq!(campaign.reuse.len(), 9);
    assert!(campaign.reuse.iter().all(|row| !row.activated));
    Ok(())
}

#[test]
fn fallback_sequence_requires_fresh_authority_for_every_step() -> TestResult {
    let mut host = host("fallback")?;
    let mut state = session()?;
    let mut observed = 0;
    while state.command().is_some() {
        let (attempt, next) = run_step(&mut host, state);
        assert!(attempt.failure.is_none());
        observed += 1;
        state = next;
    }
    assert_eq!(observed, 3);
    assert!(state.is_complete());
    assert_eq!(host.fenced(), 1);
    assert_eq!(host.disabled(), 1);
    assert_eq!(host.fallbacks(), 1);
    assert_eq!(host.in_flight(), 0);
    let checks = host.authority_checks();
    let replay = neural_stream_memory_ir_shell::materialization::execute_next(&mut host, &state);
    assert!(replay.state.observations() == state.observations());
    assert_eq!(host.authority_checks(), checks);
    Ok(())
}

#[test]
fn denied_authority_blocks_the_next_fallback_step() -> TestResult {
    let mut host = host("denied-authority")?;
    host.deny_authority_at(2);
    let mut state = session()?;
    let (first, next) = run_step(&mut host, state);
    assert!(first.failure.is_none());
    state = next;
    let (second, after) = run_step(&mut host, state.clone());
    assert!(matches!(
        second.failure,
        Some(Failure::AuthorityPort(PortFailure::AuthorityRevoked))
    ));
    assert_eq!(after.observations(), state.observations());
    assert_eq!(host.fenced(), 1);
    assert_eq!(host.disabled(), 0);
    assert_eq!(host.fallbacks(), 0);
    Ok(())
}

#[test]
fn lifecycle_gates_keep_the_adapter_out_until_promotion_is_observed() -> TestResult {
    let manifest = study::manifest().map_err(|error| format!("{error:?}"))?;
    let decide = |status, is_fenced, is_exact| {
        let case = study::routing_case(
            manifest.clone(),
            study::Lifecycle {
                status,
                is_fenced,
                is_exact_memory: is_exact,
            },
        );
        neural_stream_memory_ir_core::materialization::routing::decide(
            &case.manifest,
            &case.request,
            case.evidence,
            case.authority,
            case.fallback,
        )
    };
    type Decision = neural_stream_memory_ir_core::materialization::routing::Decision;
    assert!(!matches!(
        decide(AdapterStatus::TrainedUnverified, false, false),
        Decision::Adapter(_)
    ));
    assert!(matches!(
        decide(AdapterStatus::Promoted, false, false),
        Decision::Adapter(_)
    ));
    assert!(!matches!(
        decide(AdapterStatus::Promoted, true, false),
        Decision::Adapter(_)
    ));
    assert!(!matches!(
        decide(AdapterStatus::Promoted, false, true),
        Decision::Adapter(_)
    ));
    Ok(())
}

#[test]
fn reviewed_cohort_rows_keep_every_activation_gate_open() -> TestResult {
    let rows = neural_stream_memory_ir_shell::materialization::reuse::decisions();
    assert_eq!(rows.len(), 9);
    for row in &rows {
        assert!(!row.activated, "{}", row.mechanism);
        assert!(!row.activation_gate.is_empty());
        assert!(!row.non_claim.is_empty());
        assert_eq!(row.revision.len(), 40);
    }
    let mechanisms: Vec<&str> = rows.iter().map(|row| row.mechanism).collect();
    for required in [
        "animus-runtime-contracts",
        "bounded-exec",
        "mantle-materialization",
        "cap-root-lexical-admission",
        "durable-file-publication",
        "onixos-deployment",
    ] {
        assert!(mechanisms.contains(&required), "{required}");
    }
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::reuse::ANIMUS_CONTRACT_REVISION,
        "4f08f89d652a6e6c83b2a41fd9d3c7651daf5d68"
    );
    Ok(())
}
