#[test]
fn full_bounded_study_replays_without_self_promotion()
-> Result<(), neural_stream_memory_ir_shell::successor::Error> {
    let first = neural_stream_memory_ir_shell::successor::run()?;
    let second = neural_stream_memory_ir_shell::successor::run()?;
    assert_eq!(first, second);
    assert_eq!(first.branch_count()?, 16);
    assert!(first.controls_passed());
    assert_eq!(
        first.release_state(),
        "parent-retained:no-external-production-authority"
    );
    let packed = neural_stream_memory_ir_shell::successor::canonical(&first)?;
    neural_stream_memory_ir_shell::successor::check_canonical(&first, &packed)?;
    let mut inspection = serde_json::to_value(&first)
        .map_err(|_| neural_stream_memory_ir_shell::successor::Error::Binding)?;
    inspection["empirical_verdict"] = serde_json::Value::String("fabricated-promotion".to_string());
    let forged: neural_stream_memory_ir_shell::successor::Campaign =
        serde_json::from_value(inspection)
            .map_err(|_| neural_stream_memory_ir_shell::successor::Error::Binding)?;
    assert_eq!(
        neural_stream_memory_ir_shell::successor::check_canonical(&forged, &packed),
        Err(neural_stream_memory_ir_shell::successor::Error::Binding)
    );
    let mut changed = packed.clone();
    changed.push(0);
    assert_eq!(
        neural_stream_memory_ir_shell::successor::check_canonical(&first, &changed),
        Err(neural_stream_memory_ir_shell::successor::Error::Binding)
    );
    changed[0] ^= 1;
    assert_eq!(
        neural_stream_memory_ir_shell::successor::check_canonical(&first, &changed),
        Err(neural_stream_memory_ir_shell::successor::Error::Binding)
    );
    Ok(())
}

#[test]
fn inbound_candidate_grammar_cannot_encode_keys_or_host_calls() {
    assert!(neural_stream_memory_ir_shell::successor::decode_program(&[0, 1]).is_ok());
    assert!(neural_stream_memory_ir_shell::successor::decode_program(&[255, 1]).is_err());
    assert!(neural_stream_memory_ir_shell::successor::decode_program(b"read-key").is_err());
    assert!(neural_stream_memory_ir_shell::successor::decode_program(&[]).is_err());
}

#[derive(serde::Deserialize)]
#[serde(rename = "successor-artifact")]
struct ArtifactEnvelope {
    fields: Vec<(String, String)>,
}

fn campaign_value() -> serde_json::Value {
    let campaign = neural_stream_memory_ir_shell::successor::run()
        .expect("the frozen successor experiment completes");
    serde_json::to_value(campaign).expect("campaign serializes")
}

fn artifact_map(
    campaign: &serde_json::Value,
) -> std::collections::BTreeMap<String, ArtifactEnvelope> {
    campaign["artifacts"]
        .as_array()
        .expect("campaign artifacts are a list")
        .iter()
        .map(|entry| {
            let identity = entry[0]
                .as_str()
                .expect("artifact identity is text")
                .to_string();
            let bytes: Vec<u8> = serde_json::from_value(entry[1].clone())
                .expect("artifact bytes are serialized as octets");
            let canonical = kamacite_core::canonicalize_preserves(
                &bytes,
                kamacite_core::PreservesSyntax::Packed,
                kamacite_core::PreservesSchema {
                    schema_version: "neural-stream.successor.v1",
                    root_label: "successor-artifact",
                },
                kamacite_core::PreservesLimits {
                    max_input_bytes: 4 << 20,
                    max_output_bytes: 4 << 20,
                    max_depth: 32,
                    max_collection_items: 65536,
                    max_atom_bytes: 1 << 20,
                    max_values: 262144,
                },
            )
            .expect("artifact bytes canonicalize");
            let artifact: ArtifactEnvelope = kamacite_core::decode_typed_preserves(&canonical)
                .expect("artifact bytes decode to their typed envelope");
            (identity, artifact)
        })
        .collect()
}

fn artifact_field<'a>(artifact: &'a ArtifactEnvelope, name: &str) -> Option<&'a str> {
    artifact
        .fields
        .iter()
        .find(|(field, _)| field == name)
        .map(|(_, value)| value.as_str())
}

fn control_status(campaign: &serde_json::Value, name: &str) -> Option<bool> {
    campaign["controls"].as_array()?.iter().find_map(|row| {
        (row[0].as_str() == Some(name))
            .then(|| row[1].as_bool())
            .flatten()
    })
}

// Each negative and promotion control must remain in the returned campaign.
#[test]
fn successor_campaign_retains_all_control_observations() {
    let campaign = campaign_value();
    for name in [
        "hidden-final-before-close",
        "benchmark-key-injection",
        "unsupported-grammar",
        "missing-random-input",
        "budget-overrun",
        "fabricated-work-receipt",
        "prescreen-is-not-full-gate",
        "unequal-budget-comparison",
        "overlapping-merge",
        "exact-isolated-rollback",
        "credential-span-redacted-linked",
        "unauthorized-trace-denied",
        "isolated-positive-plan-not-effect",
        "judge-veto",
        "candidate-self-approval",
        "expired-authority",
        "revoked-authority",
        "prescreen-only-promotion",
    ] {
        assert_eq!(control_status(&campaign, name), Some(true), "{name}");
    }
}

// Both independently replayed work totals must be present and agree.
#[test]
fn successor_campaign_counts_verified_replay_work() {
    let campaign = campaign_value();
    assert!(
        campaign["evaluation_calls"]
            .as_u64()
            .is_some_and(|calls| calls > 0)
    );
    assert_eq!(campaign["evaluation_calls"], campaign["verification_calls"]);
}

// Content-addressed lineage and trust roots must be carried by retained artifacts.
#[test]
fn successor_campaign_artifacts_bind_sources_roots_and_lineage() {
    let campaign = campaign_value();
    assert_eq!(campaign["empirical_verdict"], "BOUNDED_SUCCESSOR_GAIN");
    assert_eq!(campaign["promotion_denial"], "Some(ReviewFailed)");
    assert!(
        campaign["artifacts"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty())
    );
    let portfolios = campaign["portfolios"].as_array().expect("two portfolios");
    assert_eq!(
        campaign["merge_sources"][0],
        portfolios[0]["branches"][0]["artifact"]
    );
    assert_eq!(campaign["merge_sources"][1], portfolios[1]["root"]);

    let artifacts = artifact_map(&campaign);
    let parent_root = portfolios[0]["root"].as_str().expect("parent root id");
    let candidate_root = portfolios[1]["root"].as_str().expect("candidate root id");
    let parent_snapshot = artifacts
        .get(parent_root)
        .expect("parent snapshot artifact");
    let candidate_artifact = artifacts
        .get(candidate_root)
        .expect("candidate lineage artifact");
    let parent_compiler = artifact_field(parent_snapshot, "compiler").expect("compiler link");

    assert_eq!(
        artifact_field(candidate_artifact, "parent"),
        Some(parent_root)
    );
    assert_eq!(
        artifact_field(candidate_artifact, "ancestor-0"),
        Some(parent_compiler)
    );
    let candidate_compiler =
        artifact_field(candidate_artifact, "compiler").expect("candidate compiler link");
    assert_eq!(
        artifact_field(
            artifacts
                .get(candidate_compiler)
                .expect("candidate compiler artifact"),
            "parent-version"
        ),
        Some(parent_compiler)
    );

    for root in campaign["roots"].as_array().expect("trust roots") {
        let field = format!("root-{}", root[0].as_str().expect("root name"));
        assert_eq!(
            artifact_field(parent_snapshot, &field),
            Some(root[1].as_str().expect("root identity"))
        );
    }
}

// Full-development rows, best selection, productivity, and risk are consumer-visible.
#[test]
fn successor_portfolios_retain_development_and_best_evidence() {
    use neural_stream_memory_ir_core::successor::study::{Score, prefer, prescreen_prunes};

    let campaign = campaign_value();
    let portfolios = campaign["portfolios"].as_array().expect("two portfolios");
    for portfolio in portfolios {
        let root = &portfolio["root_development"]["score"];
        let root_score = Score {
            tasks: root[0].as_u64().expect("task count") as u32,
            memory_correct: root[1].as_u64().expect("memory score") as u32,
            answer_correct: root[2].as_u64().expect("answer score") as u32,
        };
        let branches = portfolio["branches"].as_array().expect("eight branches");
        assert_eq!(branches.len(), 8);
        let mut productivity = 0_u32;
        let mut best_score = root_score;
        let mut best_program = portfolio["program"].clone();
        for branch in branches {
            let prescreen = &branch["prescreen"]["score"];
            let prescreen_score = Score {
                tasks: prescreen[0].as_u64().expect("prescreen task count") as u32,
                memory_correct: prescreen[1].as_u64().expect("prescreen memory score") as u32,
                answer_correct: prescreen[2].as_u64().expect("prescreen answer score") as u32,
            };
            assert_eq!(
                branch["development"].is_null(),
                prescreen_prunes(prescreen_score),
                "development presence must follow the prescreen decision"
            );
            if !branch["development"].is_null() {
                let score = &branch["development"]["score"];
                let score = Score {
                    tasks: score[0].as_u64().expect("task count") as u32,
                    memory_correct: score[1].as_u64().expect("memory score") as u32,
                    answer_correct: score[2].as_u64().expect("answer score") as u32,
                };
                productivity = productivity.saturating_add(
                    score
                        .memory_correct
                        .saturating_sub(root_score.memory_correct),
                );
                if prefer(score, best_score) {
                    best_score = score;
                    best_program = branch["program"].clone();
                }
            }
        }
        assert_eq!(
            portfolio["productivity"].as_u64(),
            Some(u64::from(productivity))
        );
        assert_eq!(portfolio["best"], best_program);
        assert_eq!(
            portfolio["best_gain"].as_u64(),
            Some(u64::from(
                best_score
                    .memory_correct
                    .saturating_sub(root_score.memory_correct)
            ))
        );

        let risk = portfolio["advisory_risk"].as_array().expect("risk rows");
        assert_eq!(risk.len(), 2);
        assert_eq!(risk[0][0], "retrieval");
        assert_eq!(risk[1][0], "proposal");
    }
}

// Empty controls cannot satisfy a non-vacuous all-controls-passed claim.
#[test]
fn successor_controls_passed_rejects_an_empty_inventory() {
    let mut value = serde_json::to_value(
        neural_stream_memory_ir_shell::successor::run().expect("the frozen experiment completes"),
    )
    .expect("campaign serializes");
    value["controls"] = serde_json::json!([]);
    let campaign: neural_stream_memory_ir_shell::successor::Campaign =
        serde_json::from_value(value).expect("empty control inventory deserializes");
    assert!(!campaign.controls_passed());
}

// Every frozen control must pass rather than allowing one failed row through.
#[test]
fn successor_controls_passed_rejects_a_failed_control() {
    let campaign = campaign_with_controls(|rows| rows[0][1] = serde_json::Value::Bool(false));
    assert!(!campaign.controls_passed());
}

/// The campaign as a consumer deserializes it after `edit` changes its control rows.
fn campaign_with_controls(
    edit: impl FnOnce(&mut Vec<serde_json::Value>),
) -> neural_stream_memory_ir_shell::successor::Campaign {
    let mut value = campaign_value();
    edit(
        value["controls"]
            .as_array_mut()
            .expect("control rows are a list"),
    );
    serde_json::from_value(value).expect("edited control inventory deserializes")
}

// A part of the frozen inventory cannot stand for all of it.
#[test]
fn successor_controls_passed_rejects_a_partial_inventory() {
    assert!(campaign_with_controls(|_rows| {}).controls_passed());
    assert!(
        !campaign_with_controls(|rows| rows.truncate(1)).controls_passed(),
        "one of 36 controls"
    );
    assert!(
        !campaign_with_controls(|rows| {
            rows.pop();
        })
        .controls_passed(),
        "35 of 36 controls"
    );
}

// A renamed or repeated row cannot take the place of a frozen control.
#[test]
fn successor_controls_passed_rejects_a_substituted_control() {
    assert!(
        !campaign_with_controls(|rows| rows[0][0] = serde_json::json!("unfrozen-control"))
            .controls_passed(),
        "renamed control"
    );
    assert!(
        !campaign_with_controls(|rows| rows[1] = rows[0].clone()).controls_passed(),
        "repeated control in place of another"
    );
}

// Rows beyond the frozen inventory cannot pass as it.
#[test]
fn successor_controls_passed_rejects_an_extra_control() {
    assert!(
        !campaign_with_controls(|rows| rows.push(serde_json::json!([
            "unfrozen-control",
            true,
            "extra"
        ])))
        .controls_passed(),
        "unfrozen extra control"
    );
    assert!(
        !campaign_with_controls(|rows| rows.push(rows[0].clone())).controls_passed(),
        "frozen control repeated"
    );
}

// The frozen inventory passes in any row order.
#[test]
fn successor_controls_passed_accepts_the_frozen_inventory_in_any_order() {
    assert!(campaign_with_controls(|rows| rows.reverse()).controls_passed());
}
