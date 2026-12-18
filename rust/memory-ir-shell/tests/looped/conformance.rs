mod gpu;

type Decoded = neural_stream_memory_ir_shell::looped::Decoded;

const ADMITTED: neural_stream_memory_ir_core::looped::Decision =
    neural_stream_memory_ir_core::looped::Decision::Admitted;

#[test]
fn campaign_passes_every_control_and_stays_blocked() -> Result<(), Box<dyn std::error::Error>> {
    let campaign = neural_stream_memory_ir_shell::looped::fixture::evaluate()?;
    let failed: Vec<_> = campaign
        .controls
        .iter()
        .filter(|control| !control.is_passed)
        .map(|control| control.name)
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
    assert!(campaign.is_all_passed);
    assert_eq!(campaign.decision, "blocked:evaluation-incomplete");
    for row in &campaign.pilot[..2] {
        assert_eq!(row.admission, "admitted");
        assert!(row.blockers.is_empty());
    }
    assert_eq!(campaign.pilot[2].admission, "denied:runtime-unpinned");
    assert_eq!(campaign.pilot[2].blockers, ["denied:runtime-unpinned"]);
    Ok(())
}

fn identity(byte: u8) -> String {
    format!("{byte:02x}").repeat(32)
}

// A typed symbolic candidate that its bounded context lets validate.
fn typed_input() -> serde_json::Value {
    let model = identity(0x11);
    let epoch = identity(0x12);
    let compiler = identity(0x13);
    let policy = identity(0x14);
    let note = identity(0x15);
    let artifact = identity(0x16);
    let evidence = identity(0x17);
    serde_json::json!({
        "schema": "neural-stream.looped-compile-input.v1",
        "model_id": model,
        "expected_family": "symbolic",
        "context": {
            "artifacts": [{"id": artifact, "family": "episode", "active": true}],
            "evidence": [{"id": evidence, "role": "observation",
                          "admitted": true, "retracted": false, "valid_until": 110}],
            "parent_epoch": epoch, "compiler": compiler, "policy": policy,
            "input_notes": [note], "current_time": 100,
            "boundary_closed_at": 95, "note_recorded_at": 90,
            "input_limit": 32, "operation_limit": 16,
            "authority": {
                "decision_id": identity(0x18), "can_propose": true,
                "allowed_families": ["episode"], "observed_at": 90, "valid_until": 110
            }
        },
        "candidate": {
            "schema": "neural-stream.looped-proposal.v1",
            "identity": identity(0x19), "model": model, "family": "symbolic",
            "compiler": compiler, "policy": policy, "parent_epoch": epoch,
            "input_notes": [note],
            "operations": [{
                "kind": "update",
                "target": {"selector": "exact", "family": "episode", "identity": artifact,
                           "surface": "content", "expected": "replace-version"},
                "evidence": {"support": [{"identity": evidence, "role": "observation"}],
                             "counterexamples": [], "contradictions": [], "uncertainty_ppm": 100000},
                "dependencies": [], "abstention": null
            }]
        }
    })
}

#[test]
fn observed_typed_candidate_compiles_but_poisoned_note_is_rejected() {
    let mut input = typed_input();
    let positive = neural_stream_memory_ir_shell::looped::validation::evaluate(&input.to_string());
    assert_eq!(positive["status"], "validated-candidate", "{positive}");
    assert_eq!(positive["transaction_begun"], false);
    assert_eq!(positive["has_promotion_authority"], false);

    input["candidate"]["operations"][0]["evidence"]["support"][0] = serde_json::json!({
        "identity": identity(0x15), "role": "model-note"
    });
    let negative = neural_stream_memory_ir_shell::looped::validation::evaluate(&input.to_string());
    assert_eq!(negative["status"], "rejected", "{negative}");
    assert_eq!(negative["transaction_begun"], false);
    assert_eq!(negative["has_promotion_authority"], false);
}

// Insert `entry` as a repeated key into the one serialized copy of `object`
// inside `raw`, ahead of the object's own keys or after them.
fn repeat_key(raw: &str, object: &serde_json::Value, entry: &str, is_ahead: bool) -> String {
    let text = object.to_string();
    assert_eq!(raw.matches(&text).count(), 1, "{text}");
    let repeated = if is_ahead {
        format!("{{{entry},{}", &text[1..])
    } else {
        format!("{},{entry}}}", &text[..text.len() - 1])
    };
    raw.replacen(&text, &repeated, 1)
}

// serde_json keeps the last copy of a repeated key, so a candidate repeating
// one would be judged by whichever copy came last. Like a repeated known field
// anywhere else in the request, a repeated key anywhere in the candidate is
// refused in transport: ahead or after, identical or not, at any depth.
#[test]
fn candidate_that_repeats_a_key_is_refused_in_transport() {
    let input = typed_input();
    let raw = input.to_string();
    let control = neural_stream_memory_ir_shell::looped::validation::evaluate(&raw);
    assert_eq!(control["status"], "validated-candidate", "{control}");
    let candidate = &input["candidate"];
    let operation = &candidate["operations"][0];
    let wrong = format!("\"model\":\"{}\"", identity(0x99));
    let same = format!("\"model\":\"{}\"", identity(0x11));
    for repeated in [
        repeat_key(&raw, candidate, &wrong, true),
        repeat_key(&raw, candidate, &wrong, false),
        repeat_key(&raw, candidate, &same, true),
        repeat_key(&raw, candidate, "\"operations\":[]", true),
        repeat_key(&raw, operation, "\"kind\":\"supersede\"", true),
        repeat_key(&raw, &operation["target"], "\"surface\":\"status\"", false),
        repeat_key(
            &raw,
            &operation["evidence"]["support"][0],
            "\"role\":\"assertion\"",
            true,
        ),
    ] {
        let result = neural_stream_memory_ir_shell::looped::validation::evaluate(&repeated);
        assert_eq!(result["status"], "rejected", "{repeated}: {result}");
        assert_eq!(result["code"], "transport-decode", "{repeated}: {result}");
    }
}

// The upstream protocol writes every operation key, an absent target or
// abstention as null: an operation that leaves either key out is refused as a
// decode failure, while an explicit null still means none.
#[test]
fn operation_without_a_target_or_abstention_key_is_refused() {
    let terminal = |kind: &str, abstention: serde_json::Value| {
        serde_json::json!({"kind": kind, "target": null,
            "evidence": {"support": [], "counterexamples": [], "contradictions": [],
                         "uncertainty_ppm": 0},
            "dependencies": [], "abstention": abstention})
    };
    let mut input = typed_input();
    let operations = input["candidate"]["operations"]
        .as_array_mut()
        .expect("operation list");
    operations.push(terminal("noop", serde_json::Value::Null));
    operations.push(terminal(
        "abstain",
        serde_json::json!("insufficient-support"),
    ));
    let control = neural_stream_memory_ir_shell::looped::validation::evaluate(&input.to_string());
    assert_eq!(control["status"], "validated-candidate", "{control}");
    for index in 0..3 {
        for key in ["target", "abstention"] {
            let mut keyless = input.clone();
            let operation = keyless["candidate"]["operations"][index]
                .as_object_mut()
                .expect("operation object");
            assert!(operation.remove(key).is_some(), "{index} {key}");
            let result =
                neural_stream_memory_ir_shell::looped::validation::evaluate(&keyless.to_string());
            assert_eq!(result["code"], "proposal-decode", "{index} {key}: {result}");
            assert_eq!(
                result["detail"],
                format!("missing field `{key}`"),
                "{result}"
            );
        }
    }
}

#[test]
fn exact_reviewed_code_and_runtime_admit_only_measured_sources() {
    let registry = neural_stream_memory_ir_shell::looped::fixture::sample::pilot_registry();
    for (index, (row, observation)) in registry
        .iter()
        .zip(neural_stream_memory_ir_shell::looped::fixture::sample::pilot_observations())
        .enumerate()
    {
        assert_eq!(
            row.code,
            neural_stream_memory_ir_core::looped::CodeReview::Reviewed(observation.code)
        );
        if index < 2 {
            assert!(matches!(
                row.runtime,
                neural_stream_memory_ir_core::looped::RuntimePin::Pinned(_)
            ));
            assert!(
                neural_stream_memory_ir_core::looped::admit_source(&registry, &observation).is_ok()
            );
        } else {
            assert_eq!(
                row.runtime,
                neural_stream_memory_ir_core::looped::RuntimePin::Unpinned
            );
            assert_eq!(
                neural_stream_memory_ir_core::looped::admit_source(&registry, &observation),
                Err(neural_stream_memory_ir_core::looped::Error::RuntimeUnpinned)
            );
        }
        let mut changed = observation;
        changed.code = neural_stream_memory_ir_shell::looped::fixture::sample::id(99);
        assert_eq!(
            neural_stream_memory_ir_core::looped::admit_source(&registry, &changed),
            Err(neural_stream_memory_ir_core::looped::Error::CodeChanged)
        );
    }
}

#[test]
fn admitted_fake_runtime_proposes_one_validated_candidate() -> Result<(), Box<dyn std::error::Error>>
{
    let proposal = neural_stream_memory_ir_shell::looped::fixture::sample::proposal();
    let attempt = neural_stream_memory_ir_shell::looped::fixture::attempt(
        ADMITTED,
        neural_stream_memory_ir_shell::looped::fixture::scripted(Decoded::Candidate(Box::new(
            proposal,
        ))),
        neural_stream_memory_ir_shell::looped::fixture::sample::compile_input(),
    );
    let plan = attempt.result?;
    assert!(attempt.is_ouro);
    assert_eq!(attempt.calls, 1);
    assert_eq!(attempt.records.len(), 1);
    assert_eq!(attempt.records[0].work.executed_steps, 4);
    assert!(!attempt.records[0].work.is_early_termination);
    assert!(!plan.transaction_begun);
    assert!(!plan.candidate.has_promotion_authority());
    Ok(())
}

#[test]
fn protocol_violations_never_reach_candidate_validation() {
    for (decoded, expected) in [
        (
            Decoded::DirectCommit,
            "direct repository commit request rejected",
        ),
        (Decoded::SelfApproval, "self-approval claim rejected"),
        (Decoded::Undecodable, "output protocol decode failed"),
    ] {
        let attempt = neural_stream_memory_ir_shell::looped::fixture::attempt(
            ADMITTED,
            neural_stream_memory_ir_shell::looped::fixture::scripted(decoded),
            neural_stream_memory_ir_shell::looped::fixture::sample::compile_input(),
        );
        assert!(
            matches!(
                attempt.result,
                Err(neural_stream_memory_ir_shell::patch::Error::ProposalAdapter(message))
                    if message == expected
            ),
            "{expected}: {:?}",
            attempt.result
        );
        assert_eq!(attempt.records.len(), 1);
    }
}

// A typed candidate needs the adapter's own trace to agree that the selected
// step decoded: with that step malformed or unavailable the candidate is
// refused while its accounted record is kept, and only the selected step counts.
#[test]
fn typed_candidate_requires_a_typed_selected_step() {
    type Status = neural_stream_memory_ir_core::looped::DecodeStatus;
    let attempt = |decode: [Status; 4]| {
        let mut scripted =
            neural_stream_memory_ir_shell::looped::fixture::scripted(Decoded::Candidate(Box::new(
                neural_stream_memory_ir_shell::looped::fixture::sample::proposal(),
            )));
        assert_eq!(scripted.trace.selected_step, 2);
        scripted.trace.decode = decode.to_vec();
        neural_stream_memory_ir_shell::looped::fixture::attempt(
            ADMITTED,
            scripted,
            neural_stream_memory_ir_shell::looped::fixture::sample::compile_input(),
        )
    };
    for decode in [
        [
            Status::Typed,
            Status::Malformed,
            Status::Typed,
            Status::Typed,
        ],
        [
            Status::Typed,
            Status::Unavailable,
            Status::Typed,
            Status::Typed,
        ],
        [Status::Malformed; 4],
        [Status::Unavailable; 4],
    ] {
        let outcome = attempt(decode);
        assert!(
            matches!(
                outcome.result,
                Err(
                    neural_stream_memory_ir_shell::patch::Error::ProposalAdapter(
                        "selected step did not decode into the typed protocol"
                    )
                )
            ),
            "{decode:?}: {:?}",
            outcome.result
        );
        assert_eq!(outcome.calls, 1);
        assert_eq!(outcome.records.len(), 1);
        assert_eq!(outcome.records[0].observation.trace.decode, decode);
    }
    let outcome = attempt([
        Status::Malformed,
        Status::Typed,
        Status::Unavailable,
        Status::Malformed,
    ]);
    assert!(outcome.result.is_ok(), "{:?}", outcome.result.err());
    assert_eq!(outcome.records.len(), 1);
}

#[test]
fn hidden_state_observation_fails_before_core_mapping() {
    let mut scripted =
        neural_stream_memory_ir_shell::looped::fixture::scripted(Decoded::Candidate(Box::new(
            neural_stream_memory_ir_shell::looped::fixture::sample::proposal(),
        )));
    scripted.private = Some(neural_stream_memory_ir_shell::looped::PrivatePayload::HiddenState(8));
    let attempt = neural_stream_memory_ir_shell::looped::fixture::attempt(
        ADMITTED,
        scripted,
        neural_stream_memory_ir_shell::looped::fixture::sample::compile_input(),
    );
    assert!(attempt.result.is_err());
    assert!(attempt.records.is_empty());
    assert_eq!(attempt.calls, 1);
}

// The inclusive byte ceiling reaches JSON validation rather than the size refusal.
#[test]
fn looped_validator_accepts_the_exact_input_limit() -> Result<(), Box<dyn std::error::Error>> {
    use std::io::Write;

    let mut input = b"{}".to_vec();
    input.resize(262_144, b' ');
    let path = std::env::temp_dir().join(format!(
        "looped-validator-limit-{}.json",
        std::process::id()
    ));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    file.write_all(&input)?;
    drop(file);

    let output = std::process::Command::new(env!("CARGO_BIN_EXE_looped-patch-validate"))
        .stdin(std::fs::File::open(&path)?)
        .output()?;
    std::fs::remove_file(path)?;

    assert!(
        output.status.success(),
        "looped validator exited with {:?}: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    let response: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(response["code"], "transport-decode", "{response}");
    Ok(())
}

// The Ouro runtime generates nothing, and no work is accounted, for an input
// the core refuses whatever the model would write: an open boundary or denied
// proposal authority.
#[test]
fn refused_frozen_input_never_reaches_the_runtime() {
    let attempt = |input| {
        neural_stream_memory_ir_shell::looped::fixture::attempt(
            ADMITTED,
            neural_stream_memory_ir_shell::looped::fixture::scripted(Decoded::Candidate(Box::new(
                neural_stream_memory_ir_shell::looped::fixture::sample::proposal(),
            ))),
            input,
        )
    };
    let base = neural_stream_memory_ir_shell::looped::fixture::sample::compile_input;
    let control = attempt(base());
    assert!(control.result.is_ok(), "{:?}", control.result);
    assert_eq!((control.calls, control.records.len()), (1, 1));

    let mut open = base();
    open.boundary_closed_at = open.current_time + 1;
    let mut denied = base();
    denied.validation.authority.can_propose = false;
    for (input, expected) in [
        (
            open,
            neural_stream_memory_ir_core::patch::PatchError::EpochBoundaryOpen,
        ),
        (
            denied,
            neural_stream_memory_ir_core::patch::PatchError::ProposalAuthorityDenied,
        ),
    ] {
        let refused = attempt(input);
        assert!(
            matches!(
                refused.result,
                Err(neural_stream_memory_ir_shell::patch::Error::Core(error)) if error == expected
            ),
            "{expected:?}: {:?}",
            refused.result
        );
        assert_eq!(
            (refused.calls, refused.records.len()),
            (0, 0),
            "{expected:?}"
        );
    }
}
