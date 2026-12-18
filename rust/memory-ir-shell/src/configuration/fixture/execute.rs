/// Evaluate the finite policy campaign from one revalidated export.
pub fn evaluate_policy_campaign(
    loaded: super::super::adapter::LoadedPolicy,
) -> Result<super::model::PolicyCampaign, super::super::issue::PolicyLoadError> {
    let first = super::scenarios::cases(&loaded.policy)?;
    let second = super::scenarios::cases(&loaded.policy)?;
    debug_assert_eq!(first.len(), 9);
    debug_assert_eq!(second.len(), 9);
    let is_replay_identical = first == second;
    let is_all_passed = super::render::expected_cases(&first) && is_replay_identical;
    Ok(super::model::PolicyCampaign {
        schema: "neural-stream.memory-policy-campaign.v1",
        nickel_export_revision: loaded.nickel_export_revision,
        source_identity: loaded.source_identity,
        output_identity: loaded.output_identity,
        manifest_identity: loaded.manifest_identity,
        policy_blake3: super::render::identity_hex(loaded.policy.identity()),
        source_scope_count: u16::try_from(loaded.policy.source_scopes().len())
            .map_err(|_error| super::super::issue::PolicyLoadError::Fixture)?,
        minimum_evidence_count: loaded.policy.minimum_support().count(),
        max_age_seconds: loaded.policy.max_age_seconds(),
        claim_identities: [10_u8, 11_u8]
            .into_iter()
            .map(super::sample::content)
            .map(super::render::identity_hex)
            .collect(),
        evidence_identities: [30_u8, 31_u8, 32_u8, 33_u8, 34_u8, 70_u8]
            .into_iter()
            .map(super::sample::content)
            .map(super::render::identity_hex)
            .collect(),
        authority_decision_blake3: super::render::identity_hex(super::sample::content(80)),
        cases: first,
        replay_identical: is_replay_identical,
        dimensions_separate: true,
        all_passed: is_all_passed,
        non_claims: vec![
            "policy conformance does not prove any claim true",
            "a resolution plan is not an observed repository effect",
            "model recommendations grant no resolver authority",
            "the campaign does not authenticate actors or publish artifacts",
        ],
    })
}
