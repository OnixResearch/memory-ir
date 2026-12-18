/// Execute the pure linker twice and apply the preregistered matched benchmark rule.
pub fn evaluate() -> Result<super::CampaignOutput, super::Failure> {
    let request = super::sample::request()?;
    let first =
        neural_stream_memory_ir_image_core::image::plan(request.clone(), super::sample::policy())
            .map_err(|_| super::Failure::Linker)?;
    let second = neural_stream_memory_ir_image_core::image::plan(request, super::sample::policy())
        .map_err(|_| super::Failure::Linker)?;
    let benchmark = super::sample::benchmark();
    let receipt = crate::image::evidence::build(&first, &benchmark)?;
    let selected: Vec<String> = first
        .selected
        .iter()
        .map(|item| item.artifact_id.as_str().to_string())
        .collect();
    let exclusions: Vec<String> = first
        .exclusions
        .iter()
        .map(|item| {
            format!(
                "{}:{}",
                item.artifact_id.as_str(),
                crate::image::evidence::exclusion_label(item.reason)
            )
        })
        .collect();
    let belief_items = super::sample::count(first.views.belief.len())?;
    let progress_items = super::sample::count(first.views.progress.len())?;
    let experience_items = super::sample::count(first.views.experience.len())?;
    let verdict = crate::image::evidence::verdict_label(
        neural_stream_memory_ir_core::memory_benefit::decide(&benchmark),
    );
    let is_replay_identical = first == second;
    let is_expected = selected == ["dependency", "rule", "exact"]
        && exclusions == ["parametric:exact-override", "retracted:status"]
        && verdict == "NO_MEMORY_BENEFIT";
    debug_assert!(first.ephemeral);
    debug_assert!(!first.effect_authority);
    Ok(super::CampaignOutput {
        schema: "neural-stream.task-memory-image-campaign.v1",
        selected,
        exclusions,
        belief_items,
        progress_items,
        experience_items,
        replay_identical: is_replay_identical,
        ephemeral: first.ephemeral,
        effect_authority: first.effect_authority,
        reuse: crate::image::reuse::decisions(),
        development_blake3: super::sample::identity_hex(benchmark.development_identity),
        selection_blake3: super::sample::identity_hex(benchmark.selection_identity),
        final_blake3: super::sample::identity_hex(benchmark.final_identity),
        final_frozen_before_selection: benchmark.final_frozen_before_selection,
        final_opened_after_gates: benchmark.final_opened_after_gates,
        arms: super::sample::arm_rows(&benchmark),
        verdict,
        receipt_blake3: receipt.receipt_blake3,
        all_passed: is_expected && is_replay_identical,
        non_claims: vec![
            "the fixture does not retrieve load or execute an artifact",
            "the neutral verdict does not prove memory is never useful",
            "the matched synthetic corpus does not prove external task benefit",
            "the image and its views grant no publication or effect authority",
        ],
    })
}
