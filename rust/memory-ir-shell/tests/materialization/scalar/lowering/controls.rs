//! Unresolved source references only; no candidate or native process runs here.
#[path = "fixture.rs"]
mod fixture;

// r[verify parametric_memory.boundary]
#[test]
fn fixed_projection_matches_native_fields_without_claiming_execution() {
    let lowered =
        neural_stream_memory_ir_shell::materialization::scalar::lowering::lower(fixture::sources())
            .unwrap();
    assert!(
        lowered
            .expression()
            .contains("outputs = [\"tensor\", \"transcript\"]")
    );
    assert!(lowered.expression().contains("| Derivation"));
    assert!(!format!("{lowered:?}").contains(fixture::CODE));
    let bytes = serde_json::to_vec(&fixture::record()).unwrap();
    let identity = lowered.compare_evaluation(&bytes).unwrap();
    assert_eq!(identity.digest_bytes(), *blake3::hash(&bytes).as_bytes());
    assert_eq!(
        lowered.expression_identity().digest_bytes(),
        *blake3::hash(lowered.expression().as_bytes()).as_bytes()
    );
}

#[test]
fn closure_permutations_have_identical_projection_but_missing_runtime_rejects() {
    let first_roots = [fixture::RUNTIME, fixture::CODE];
    let second_roots = [fixture::CODE, fixture::RUNTIME];
    let mut sources = fixture::sources();
    sources.closure = &first_roots;
    let first =
        neural_stream_memory_ir_shell::materialization::scalar::lowering::lower(sources).unwrap();
    sources.closure = &second_roots;
    let second =
        neural_stream_memory_ir_shell::materialization::scalar::lowering::lower(sources).unwrap();
    assert_eq!(first.expression(), second.expression());
    assert_eq!(first.expression_identity(), second.expression_identity());
    for roots in [
        &[][..],
        &[fixture::CODE][..],
        &[fixture::RUNTIME, fixture::RUNTIME][..],
    ] {
        sources.closure = roots;
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::scalar::lowering::lower(sources)
                .unwrap_err(),
            neural_stream_memory_ir_shell::materialization::scalar::lowering::Error::Closure
        );
    }
    let excessive = [fixture::RUNTIME; 65];
    sources.closure = &excessive;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::scalar::lowering::lower(sources)
            .unwrap_err(),
        neural_stream_memory_ir_shell::materialization::scalar::lowering::Error::Closure
    );
}

#[test]
fn literal_roots_reject_shell_nickel_path_and_control_injection() {
    for root in [
        "",
        "/tmp/code",
        "/nix/store/short-code",
        "/nix/store/eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee-code",
        "/nix/store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-",
        "/nix/store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-code/../data",
        "/nix/store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-code'",
        "/nix/store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-%{x}",
        "/nix/store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-code\n",
        "/nix/store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-code;id",
        "/nix/store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-$(id)",
    ] {
        let mut sources = fixture::sources();
        sources.code = root;
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::scalar::lowering::lower(sources)
                .unwrap_err(),
            neural_stream_memory_ir_shell::materialization::scalar::lowering::Error::Root
        );
    }
    let root = "x".repeat(513);
    let mut sources = fixture::sources();
    sources.data = &root;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::scalar::lowering::lower(sources)
            .unwrap_err(),
        neural_stream_memory_ir_shell::materialization::scalar::lowering::Error::Root
    );
}

#[test]
fn each_native_field_must_match_including_environment_and_output_roles() {
    let lowered =
        neural_stream_memory_ir_shell::materialization::scalar::lowering::lower(fixture::sources())
            .unwrap();
    for (field, value) in [
        ("addressing_mode", serde_json::json!("input-addressed")),
        ("args", serde_json::json!(["-c", "true"])),
        ("builder", serde_json::json!("/bin/other")),
        ("dynamic_plan_outputs", serde_json::json!(["tensor"])),
        ("env", serde_json::json!({"PATH": "/tmp"})),
        ("inputs", serde_json::json!([fixture::CODE, fixture::DATA])),
        ("name", serde_json::json!("other")),
        ("outputs", serde_json::json!(["transcript", "tensor"])),
        ("sandbox", serde_json::json!("oci")),
        ("system", serde_json::json!("aarch64-linux")),
    ] {
        let mut record = fixture::record();
        assert_ne!(record[field], value);
        record[field] = value;
        assert_eq!(
            lowered.compare_evaluation(&serde_json::to_vec(&record).unwrap()),
            Err(neural_stream_memory_ir_shell::materialization::scalar::lowering::Error::Mismatch)
        );
    }
}

#[test]
fn unknown_missing_duplicate_and_trailing_records_reject() {
    let lowered =
        neural_stream_memory_ir_shell::materialization::scalar::lowering::lower(fixture::sources())
            .unwrap();
    let mut unknown = fixture::record();
    unknown["workspace"] = serde_json::json!({});
    let mut missing = fixture::record();
    assert!(missing.as_object_mut().unwrap().remove("env").is_some());
    let valid = serde_json::to_string(&fixture::record()).unwrap();
    let duplicate = format!(
        "{{\"name\":\"neural-scalar-materialization\",{}",
        valid.strip_prefix('{').unwrap()
    );
    for record in [
        serde_json::to_string(&unknown).unwrap(),
        serde_json::to_string(&missing).unwrap(),
        duplicate,
        format!("{valid} {{}}"),
        "{\"exit_code\":0}".to_owned(),
    ] {
        assert_eq!(
            lowered.compare_evaluation(record.as_bytes()),
            Err(neural_stream_memory_ir_shell::materialization::scalar::lowering::Error::Wire)
        );
    }
}

#[test]
fn bounds_precede_parsing_and_raw_identity_retains_whitespace() {
    let lowered =
        neural_stream_memory_ir_shell::materialization::scalar::lowering::lower(fixture::sources())
            .unwrap();
    for bytes in [vec![], vec![b' '; 65_537]] {
        assert_eq!(lowered.compare_evaluation(&bytes), Err(neural_stream_memory_ir_shell::materialization::scalar::lowering::Error::RecordLimit));
    }
    let compact = serde_json::to_vec(&fixture::record()).unwrap();
    let pretty = serde_json::to_vec_pretty(&fixture::record()).unwrap();
    assert_ne!(
        lowered.compare_evaluation(&compact).unwrap(),
        lowered.compare_evaluation(&pretty).unwrap()
    );
    let mut at_limit = compact;
    at_limit.resize(65_536, b' ');
    assert_eq!(at_limit.len(), 65_536);
    assert!(lowered.compare_evaluation(&at_limit).is_ok());
}

// Pins the inclusive 64-entry unique runtime closure boundary.
#[test]
fn runtime_closure_accepts_sixty_four_unique_roots_only() {
    let roots = (1..=65)
        .map(|value| format!("/nix/store/{value:032}-runtime"))
        .collect::<Vec<_>>();
    let roots = roots.iter().map(String::as_str).collect::<Vec<_>>();
    let mut sources = fixture::sources();
    sources.runtime = roots[0];
    sources.closure = &roots[..64];
    assert!(
        neural_stream_memory_ir_shell::materialization::scalar::lowering::lower(sources).is_ok()
    );
    sources.closure = &roots;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::scalar::lowering::lower(sources)
            .unwrap_err(),
        neural_stream_memory_ir_shell::materialization::scalar::lowering::Error::Closure
    );
}

// Pins the inclusive 512-byte Nix store root boundary.
#[test]
fn store_root_accepts_five_hundred_twelve_bytes_only() {
    let root = format!("/nix/store/{}-{}", "a".repeat(32), "n".repeat(468));
    assert_eq!(root.len(), 512);
    let mut sources = fixture::sources();
    sources.code = &root;
    assert!(
        neural_stream_memory_ir_shell::materialization::scalar::lowering::lower(sources).is_ok()
    );

    let too_long = format!("{root}n");
    sources.code = &too_long;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::scalar::lowering::lower(sources)
            .unwrap_err(),
        neural_stream_memory_ir_shell::materialization::scalar::lowering::Error::Root
    );
}

// Pins validation of every declared closure root before it enters the projection.
#[test]
fn invalid_additional_closure_roots_are_rejected() {
    let roots = ["/tmp/unverified", fixture::RUNTIME];
    let mut sources = fixture::sources();
    sources.closure = &roots;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::scalar::lowering::lower(sources)
            .unwrap_err(),
        neural_stream_memory_ir_shell::materialization::scalar::lowering::Error::Root
    );
}

// Pins that the closure check precedes the root check.
#[test]
fn empty_closure_error_precedes_invalid_source_root() {
    let mut sources = fixture::sources();
    sources.closure = &[];
    sources.code = "/tmp/unverified";
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::scalar::lowering::lower(sources)
            .unwrap_err(),
        neural_stream_memory_ir_shell::materialization::scalar::lowering::Error::Closure
    );
}

// Pins the exact 32-character lowercase Nix store hash alphabet and length.
#[test]
fn store_hash_length_is_checked_even_when_all_hash_characters_are_valid() {
    let root = format!("/nix/store/{}-code", "a".repeat(31));
    let mut sources = fixture::sources();
    sources.code = &root;
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::scalar::lowering::lower(sources)
            .unwrap_err(),
        neural_stream_memory_ir_shell::materialization::scalar::lowering::Error::Root
    );
}

// Pins acceptance of the explicitly supported punctuation in store names.
#[test]
fn store_names_accept_the_literal_safe_punctuation_subset() {
    let root = format!("/nix/store/{}-code+runtime", "d".repeat(32));
    let mut sources = fixture::sources();
    sources.code = &root;
    assert!(
        neural_stream_memory_ir_shell::materialization::scalar::lowering::lower(sources).is_ok()
    );
}
