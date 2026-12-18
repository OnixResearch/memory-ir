#[test]
fn bounded_campaign_reports_structural_and_empirical_results_separately()
-> Result<(), Box<dyn std::error::Error>> {
    let campaign = neural_stream_memory_ir_shell::patch::fixture::evaluate()?;
    assert!(campaign.is_all_passed);
    assert_eq!(campaign.proposal.operation_count, 9);
    assert_eq!(campaign.proposal.check_count, 9);
    assert_eq!(campaign.evaluation.structural_verdict, "STRUCTURALLY_VALID");
    assert_eq!(
        campaign.evaluation.empirical_verdict,
        "NO_LEARNED_COMPILER_BENEFIT"
    );
    assert_eq!(campaign.promotion.state, "not-promoted");
    assert!(campaign.controls.iter().all(|control| control.is_passed));
    Ok(())
}
