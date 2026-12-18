//! Measured Spark generation replay and negative source-boundary controls.

use sha2::Digest;

type Value = serde_json::Value;
type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

const EVIDENCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../research/current/looped_model_adapter/"
);

fn fixture(name: &str) -> TestResult<Value> {
    let bytes = std::fs::read(format!("{EVIDENCE}{name}"))?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn identity(alias: &str) -> String {
    let bytes = [
        b"neural-stream.looped-task.v1/".as_slice(),
        alias.as_bytes(),
    ]
    .concat();
    format!("{:x}", sha2::Sha256::digest(bytes))
}

fn context(task: &Value) -> TestResult<Value> {
    let task_id = task["id"].as_str().ok_or("task ID")?;
    let artifacts: Vec<_> = task["input"]["artifacts"]
        .as_array()
        .ok_or("artifacts")?
        .iter()
        .map(|row| {
            let id = row["id"].as_str().ok_or("artifact ID")?;
            Ok(serde_json::json!({"id": identity(id),
                "family": row["family"], "active": row["active"]}))
        })
        .collect::<TestResult<_>>()?;
    let evidence: Vec<_> = task["input"]["evidence"]
        .as_array()
        .ok_or("evidence")?
        .iter()
        .map(|row| {
            let id = row["id"].as_str().ok_or("evidence ID")?;
            Ok(serde_json::json!({"id": identity(id),
                "role": row["role"], "admitted": true, "retracted": false, "valid_until": null}))
        })
        .collect::<TestResult<_>>()?;
    assert!(!artifacts.is_empty(), "measured task has no target");
    assert!(!evidence.is_empty(), "measured task has no source evidence");
    Ok(serde_json::json!({
        "artifacts": artifacts, "evidence": evidence,
        "parent_epoch": identity(&format!("epoch:{task_id}")),
        "compiler": identity("compiler:learned-memory-patch"),
        "policy": identity("policy:looped-task-v1"),
        "input_notes": [identity(&format!("request:{task_id}"))],
        "current_time": 100, "boundary_closed_at": 95, "note_recorded_at": 90,
        "input_limit": 32, "operation_limit": 16,
        "authority": {"decision_id": identity(&format!("authority:{task_id}")),
            "can_propose": true,
            "allowed_families": ["episode", "typed-skill", "conflict", "symbolic-rule"],
            "observed_at": 90, "valid_until": 110}
    }))
}

// This is a retained, actually measured Spark output, never a scripted model answer.
fn observed_request() -> TestResult<Value> {
    let raw = std::fs::read_to_string(format!(
        "{EVIDENCE}gpu_raw/development/ouro-1.4b-depth-1.jsonl"
    ))?;
    let mut measured = None;
    for line in raw.lines() {
        let row: Value = serde_json::from_str(line)?;
        if row["task_id"] == "dev-conflict-01" && row["seed"] == 11 && row["repetition"] == 0 {
            measured = Some(row);
            break;
        }
    }
    let measured = measured.ok_or("retained measured repetition")?;
    assert_eq!(measured["schema"], "neural-stream.ouro-gpu-observation.v1");
    let frozen = fixture("gpu_inputs/development/ouro-1.4b-depth-1.json")?;
    let prompt = frozen["rows"]
        .as_array()
        .ok_or("prompt rows")?
        .iter()
        .find(|row| row["task_id"] == measured["task_id"] && row["seed"] == measured["seed"])
        .ok_or("frozen measured prompt")?;
    assert_eq!(prompt["prompt_sha256"], measured["prompt_sha256"]);
    let manifest = fixture("FIXTURE_MANIFEST.json")?;
    let model = manifest["cohort"]
        .as_array()
        .ok_or("sources")?
        .iter()
        .find(|row| row["repository"] == measured["repository"])
        .ok_or("reviewed source")?;
    let task_fixture = fixture("fixtures/development.json")?;
    let task = task_fixture["tasks"]
        .as_array()
        .ok_or("tasks")?
        .iter()
        .find(|row| row["id"] == measured["task_id"])
        .ok_or("frozen task")?;
    let context = context(task)?;
    let measurements = &measured["measurements"];
    Ok(serde_json::json!({
        "schema": "neural-stream.looped-compile-input.v1",
        "model_id": measured["model_id"],
        "expected_family": "language-model",
        "context": context,
        "candidate": measured["candidate"],
        "generation": {
            "repository": measured["repository"],
            "revision": measured["revision"],
            "files_blake3": model["files_blake3"],
            "code_blake3": model["code_blake3"],
            "runtime_blake3": manifest["runtime_decision"]["record_blake3"],
            "runtime_record_sha256": measured["runtime_record_sha256"],
            "model_id": measured["model_id"],
            "prompt": prompt["prompt"],
            "prompt_sha256": measured["prompt_sha256"],
            "depth": measured["depth"],
            "executed_steps": measurements["executed_steps"],
            "selected_step": measurements["selected_step"],
            "prompt_tokens": measurements["prompt_tokens"],
            "output_tokens": measurements["output_tokens"],
            "elapsed_us": measurements["elapsed_us"],
            "peak_memory_bytes": measurements["peak_memory_bytes"],
            "forward_passes": measured["forward_passes"],
            "work_block_applications": measurements["work_block_applications"]
        }
    }))
}

fn evaluate(request: &Value) -> Value {
    neural_stream_memory_ir_shell::looped::validation::evaluate(&request.to_string())
}

#[test]
fn measured_envelope_rejects_as_patch_but_retains_work() -> TestResult<()> {
    let request = observed_request()?;
    let result = evaluate(&request);
    assert_eq!(result["status"], "rejected", "{result}");
    assert_eq!(result["code"], "core-denied", "{result}");
    assert_eq!(result["transaction_begun"], false);
    assert_eq!(result["has_promotion_authority"], false);
    assert_eq!(
        result["work"]["requested_steps"],
        request["generation"]["depth"]
    );
    assert_eq!(
        result["work"]["executed_steps"],
        request["generation"]["depth"]
    );
    assert_eq!(
        result["work"]["selected_step"],
        request["generation"]["depth"]
    );
    assert_eq!(
        result["work"]["forward_passes"],
        request["generation"]["forward_passes"]
    );
    assert_eq!(
        result["work"]["work_block_applications"],
        request["generation"]["work_block_applications"]
    );
    assert_eq!(result["work"]["block_applications_per_token"], 24);
    assert_eq!(result["work"]["is_early_termination"], false);
    assert_eq!(result["work"]["saved_steps"], 0);
    assert_eq!(
        result["measurement"]["elapsed_us"],
        request["generation"]["elapsed_us"]
    );
    assert_eq!(
        result["measurement"]["peak_memory_bytes"],
        request["generation"]["peak_memory_bytes"]
    );
    Ok(())
}

// A frozen-input fault is reported as the core's refusal, but the measured
// generation already ran, so its work and measurement are still accounted.
#[test]
fn frozen_input_refusal_still_accounts_the_measured_generation() -> TestResult<()> {
    let control = evaluate(&observed_request()?);
    assert!(control.get("work").is_some(), "{control}");
    assert!(control.get("measurement").is_some(), "{control}");
    for (pointer, value, detail) in [
        (
            "/context/authority/can_propose",
            serde_json::json!(false),
            "Core(ProposalAuthorityDenied)",
        ),
        (
            "/context/boundary_closed_at",
            serde_json::json!(101),
            "Core(EpochBoundaryOpen)",
        ),
        (
            "/context/authority/valid_until",
            serde_json::json!(100),
            "Core(ProposalAuthorityDenied)",
        ),
    ] {
        let mut request = observed_request()?;
        *request.pointer_mut(pointer).ok_or(pointer)? = value;
        let result = evaluate(&request);
        assert_eq!(result["code"], "core-denied", "{pointer}: {result}");
        assert_eq!(result["detail"], detail, "{pointer}: {result}");
        assert_eq!(result.get("work"), control.get("work"), "{pointer}");
        assert_eq!(
            result.get("measurement"),
            control.get("measurement"),
            "{pointer}"
        );
    }
    Ok(())
}

#[test]
fn mismatched_source_prompt_model_and_work_fail_before_replay() -> TestResult<()> {
    let expected = [
        ("files_blake3", "source-manifest-drift"),
        ("code_blake3", "source-manifest-drift"),
        ("runtime_blake3", "source-manifest-drift"),
        ("runtime_record_sha256", "source-runtime-drift"),
        ("prompt_sha256", "generation-prompt-drift"),
        ("model_id", "generation-model-drift"),
    ];
    let original = observed_request()?;
    for (field, code) in expected {
        let mut changed = original.clone();
        changed["generation"][field] = Value::String("00".repeat(32));
        let result = evaluate(&changed);
        assert_eq!(result["status"], "rejected", "{field}: {result}");
        assert_eq!(result["code"], code, "{field}: {result}");
        assert!(result.get("work").is_none(), "{field}: {result}");
    }
    let mut revision = original.clone();
    revision["generation"]["revision"] = serde_json::json!("main");
    assert_eq!(evaluate(&revision)["code"], "source-unregistered");
    let mut depth = original.clone();
    depth["generation"]["depth"] = serde_json::json!(5);
    assert_eq!(evaluate(&depth)["code"], "generation-trace-drift");
    let mut inconsistent = original.clone();
    inconsistent["generation"]["work_block_applications"] = serde_json::json!(1);
    assert_eq!(evaluate(&inconsistent)["code"], "generation-trace-drift");
    let mut unobserved_step = original.clone();
    unobserved_step["generation"]["selected_step"] = serde_json::json!(0);
    assert_eq!(evaluate(&unobserved_step)["code"], "generation-trace-drift");
    let mut altered_prompt = original.clone();
    altered_prompt["generation"]["prompt"] = serde_json::json!("unrelated prompt");
    assert_eq!(evaluate(&altered_prompt)["code"], "generation-prompt-drift");
    let mut changed_task_model = original.clone();
    changed_task_model["model_id"] = serde_json::json!("00".repeat(32));
    assert_eq!(
        evaluate(&changed_task_model)["code"],
        "generation-model-drift"
    );
    let mut wrong_family = original;
    wrong_family["expected_family"] = serde_json::json!("symbolic");
    assert_eq!(evaluate(&wrong_family)["code"], "generation-family-drift");
    Ok(())
}

#[test]
fn private_generation_field_and_indirect_candidate_never_gain_authority() -> TestResult<()> {
    let original = observed_request()?;
    let mut leak = original.clone();
    leak["generation"]["private"] = serde_json::json!({"hidden_state": [1, 2]});
    let denied = evaluate(&leak);
    assert_eq!(denied["code"], "transport-decode", "{denied}");
    assert!(denied.get("work").is_none());
    let mut indirect = original;
    indirect["candidate"] = serde_json::json!({"schema": "neural-stream.looped-proposal.v1",
        "content": {"family": "language-model", "approval": true}});
    let rejected = evaluate(&indirect);
    assert_eq!(rejected["code"], "core-denied", "{rejected}");
    assert!(rejected.get("work").is_some(), "{rejected}");
    assert_eq!(rejected["transaction_begun"], false);
    assert_eq!(rejected["has_promotion_authority"], false);
    Ok(())
}

// On the generation path the candidate is the model's output. A language-model
// no-op that decodes against the measured request validates with the replayed
// work; the same output with a wrong or an identical "model" placed ahead of
// the real one, as text or as an object, is undecodable instead of failing
// transport, so that work is still retained.
#[test]
fn repeated_candidate_key_is_undecodable_and_retains_work() -> TestResult<()> {
    let original = observed_request()?;
    let context = &original["context"];
    let proposal = serde_json::json!({
        "schema": "neural-stream.looped-proposal.v1",
        "identity": "16".repeat(32),
        "model": original["model_id"],
        "family": "language-model",
        "compiler": context["compiler"],
        "policy": context["policy"],
        "parent_epoch": context["parent_epoch"],
        "input_notes": context["input_notes"],
        "operations": [{"kind": "noop", "target": null,
            "evidence": {"support": [], "counterexamples": [], "contradictions": [],
                         "uncertainty_ppm": 0},
            "dependencies": [], "abstention": null}]
    });
    let steps = &original["generation"]["executed_steps"];
    let text = proposal.to_string();
    let request = |candidate: Value| {
        let mut request = original.clone();
        request["candidate"] = candidate;
        request.to_string()
    };
    let clean = neural_stream_memory_ir_shell::looped::validation::evaluate(&request(
        Value::String(text.clone()),
    ));
    assert_eq!(clean["status"], "validated-candidate", "{clean}");
    assert_eq!(&clean["work"]["executed_steps"], steps, "{clean}");
    let wrong = format!("{{\"model\":\"{}\",{}", "99".repeat(32), &text[1..]);
    let same = format!("{{\"model\":{},{}", original["model_id"], &text[1..]);
    let object = request(proposal);
    assert_eq!(object.matches(&text).count(), 1);
    for raw in [
        request(Value::String(wrong.clone())),
        request(Value::String(same)),
        object.replacen(&text, &wrong, 1),
    ] {
        let result = neural_stream_memory_ir_shell::looped::validation::evaluate(&raw);
        assert_eq!(result["status"], "rejected", "{result}");
        assert_eq!(result["code"], "core-denied", "{result}");
        assert_eq!(
            result["detail"], "ProposalAdapter(\"output protocol decode failed\")",
            "{result}"
        );
        assert_eq!(&result["work"]["executed_steps"], steps, "{result}");
    }
    Ok(())
}
