const POLICY: &[u8] = include_bytes!("../../../../config/generated/memory-policy.json");
const MANIFEST: &[u8] = include_bytes!("../../../../config/generated/memory-policy.manifest.json");

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Serialize `manifest` with its `manifest_identity` derived as the exporter
/// derives it: BLAKE3 of the compact JSON without that field, in the
/// manifest's own field order. A case that changes one manifest field reseals
/// the manifest, so that field's own check is the one that refuses it.
fn sealed(mut manifest: serde_json::Value) -> Result<Vec<u8>, serde_json::Error> {
    let mut body = manifest.clone();
    body.as_object_mut()
        .expect("manifest is a JSON object")
        .shift_remove("manifest_identity");
    let identity = blake3::hash(&serde_json::to_vec(&body)?);
    manifest["manifest_identity"] = serde_json::Value::String(format!("b3:{}", identity.to_hex()));
    serde_json::to_vec(&manifest)
}

fn rebound_manifest(policy: &[u8]) -> Result<Vec<u8>, serde_json::Error> {
    let mut manifest: serde_json::Value = serde_json::from_slice(MANIFEST)?;
    manifest["exports"][0]["output"]["identity"] =
        serde_json::Value::String(format!("b3:{}", blake3::hash(policy).to_hex()));
    manifest["exports"][0]["output"]["bytes"] = serde_json::json!(policy.len());
    sealed(manifest)
}

#[test]
fn fresh_nickel_export_revalidates_as_domain_policy() -> TestResult {
    let loaded =
        neural_stream_memory_ir_shell::configuration::load_reviewed_policy(MANIFEST, POLICY)?;
    assert_eq!(loaded.policy().source_scopes().len(), 2);
    assert_eq!(loaded.policy().max_age_seconds(), 86_400);
    assert_eq!(loaded.policy().minimum_support().count(), 2);
    assert_eq!(
        loaded.output_identity(),
        "b3:c63fa5117f23ad1ee72d5747f044626c32cd98ef193cc0c9425cd85b5ed50f53"
    );
    assert_eq!(
        loaded.source_identity(),
        "b3:974aa8b8b595e844a200ef9e5324f6f6780ecc6028ce54daea3a89d5497e9730"
    );
    assert_eq!(
        loaded.manifest_identity(),
        "b3:4b10045e917f96025654abd313ddc4118350076d002ae0a6b2896506dba79d73"
    );
    assert_eq!(
        loaded.nickel_export_revision(),
        "257fafc1c746f1faf156207043a4c826bfb16d49"
    );
    Ok(())
}

#[test]
fn changed_output_and_manifest_contract_fail_closed() -> TestResult {
    let mut changed = POLICY.to_vec();
    changed.push(b'\n');
    assert_eq!(
        neural_stream_memory_ir_shell::configuration::load_reviewed_policy(MANIFEST, &changed),
        Err(neural_stream_memory_ir_shell::configuration::PolicyLoadError::OutputIdentityMismatch)
    );
    let mut manifest: serde_json::Value = serde_json::from_slice(MANIFEST)?;
    manifest["exports"][0]["contract"] = serde_json::Value::String("other.ncl".to_string());
    let changed_manifest = sealed(manifest)?;
    assert_eq!(
        neural_stream_memory_ir_shell::configuration::load_reviewed_policy(
            &changed_manifest,
            POLICY,
        ),
        Err(neural_stream_memory_ir_shell::configuration::PolicyLoadError::ExportContractMismatch)
    );
    Ok(())
}

#[test]
fn generated_policy_cannot_bypass_rust_temporal_validation() -> TestResult {
    let mut policy: serde_json::Value = serde_json::from_slice(POLICY)?;
    policy["temporal"]["max_age_seconds"] = serde_json::json!(0);
    let policy_bytes = serde_json::to_vec_pretty(&policy)?;
    let manifest_bytes = rebound_manifest(&policy_bytes)?;
    assert_eq!(
        neural_stream_memory_ir_shell::configuration::load_reviewed_policy(
            &manifest_bytes,
            &policy_bytes,
        ),
        Err(
            neural_stream_memory_ir_shell::configuration::PolicyLoadError::Domain(
                neural_stream_memory_ir_policy_core::resolution::PolicyError::InvalidTemporalBound
            )
        )
    );
    Ok(())
}

// A reviewed export must match each independently declared producer field.
#[test]
fn manifest_rejects_each_nonreviewed_export_field() -> TestResult {
    let original: serde_json::Value = serde_json::from_slice(MANIFEST)?;
    let cases = [
        ("/schema", serde_json::json!("other-manifest")),
        ("/generator", serde_json::json!("other-generator")),
        ("/exports/0/schema", serde_json::json!("other-receipt")),
        ("/exports/0/family_id", serde_json::json!("other-family")),
        (
            "/exports/0/source/path",
            serde_json::json!("policy/other.ncl"),
        ),
        (
            "/exports/0/output/path",
            serde_json::json!("config/other.json"),
        ),
        (
            "/exports/0/dependencies/0/path",
            serde_json::json!("policy/other-contract.ncl"),
        ),
        (
            "/exports/0/import_paths",
            serde_json::json!(["policy/other"]),
        ),
        ("/exports/0/selector", serde_json::json!("selected")),
        ("/exports/0/format", serde_json::json!("yaml")),
        ("/exports/0/diagnostics", serde_json::json!(["warning"])),
        (
            "/exports/0/evaluator/options",
            serde_json::json!(["changed-option"]),
        ),
        (
            "/exports/0/evaluator/identity",
            serde_json::json!("other-evaluator"),
        ),
        (
            "/exports/0/evaluator/version",
            serde_json::json!("other-version"),
        ),
        (
            "/exports/0/evaluator/import_path_policy",
            serde_json::json!("ambient"),
        ),
        (
            "/exports/0/contract",
            serde_json::json!("policy/other-contract.ncl"),
        ),
        ("/exports/0/non_claim", serde_json::json!("")),
    ];
    for (path, replacement) in cases {
        let mut changed = original.clone();
        *changed
            .pointer_mut(path)
            .expect("reviewed manifest fixture path exists") = replacement;
        let changed_bytes = sealed(changed)?;
        assert_eq!(
            neural_stream_memory_ir_shell::configuration::load_reviewed_policy(
                &changed_bytes,
                POLICY,
            ),
            Err(
                neural_stream_memory_ir_shell::configuration::PolicyLoadError::ExportContractMismatch
            ),
            "manifest field {path} must remain reviewed"
        );
    }

    // Equal exporter and manifest descriptors still need the reviewed values.
    let paired_evaluator_fields = [
        (
            "/exports/0/evaluator/identity",
            "/evaluator/identity",
            serde_json::json!("other-evaluator"),
        ),
        (
            "/exports/0/evaluator/version",
            "/evaluator/version",
            serde_json::json!("other-version"),
        ),
        (
            "/exports/0/evaluator/import_path_policy",
            "/evaluator/import_path_policy",
            serde_json::json!("ambient"),
        ),
        (
            "/exports/0/evaluator/options",
            "/evaluator/options",
            serde_json::json!(["contract=policy/other.ncl", "format=yaml", "import-path=/"]),
        ),
        (
            "/exports/0/evaluator/options",
            "/evaluator/options",
            serde_json::json!([]),
        ),
        (
            "/exports/0/evaluator/options",
            "/evaluator/options",
            serde_json::json!([
                "format=json",
                "contract=policy/memory/conflict.ncl",
                "import-path=policy/memory"
            ]),
        ),
        (
            "/exports/0/evaluator/options",
            "/evaluator/options",
            serde_json::json!([
                "contract=policy/memory/conflict.ncl",
                "format=json",
                "import-path=policy/memory",
                "import-path=/"
            ]),
        ),
    ];
    for (export_path, manifest_path, replacement) in paired_evaluator_fields {
        let mut changed = original.clone();
        *changed
            .pointer_mut(export_path)
            .expect("export evaluator field exists") = replacement.clone();
        *changed
            .pointer_mut(manifest_path)
            .expect("manifest evaluator field exists") = replacement;
        let changed_bytes = sealed(changed)?;
        assert_eq!(
            neural_stream_memory_ir_shell::configuration::load_reviewed_policy(
                &changed_bytes,
                POLICY,
            ),
            Err(
                neural_stream_memory_ir_shell::configuration::PolicyLoadError::ExportContractMismatch
            ),
            "equal evaluator field {export_path} must retain its reviewed value"
        );
    }

    let mut no_exports = original.clone();
    no_exports["exports"] = serde_json::json!([]);
    let no_exports = sealed(no_exports)?;
    assert_eq!(
        neural_stream_memory_ir_shell::configuration::load_reviewed_policy(&no_exports, POLICY),
        Err(neural_stream_memory_ir_shell::configuration::PolicyLoadError::ExportContractMismatch)
    );

    // An export that names no dependency is refused, never read past its end.
    let mut no_dependencies = original.clone();
    no_dependencies["exports"][0]["dependencies"] = serde_json::json!([]);
    let no_dependencies = sealed(no_dependencies)?;
    assert_eq!(
        neural_stream_memory_ir_shell::configuration::load_reviewed_policy(
            &no_dependencies,
            POLICY,
        ),
        Err(neural_stream_memory_ir_shell::configuration::PolicyLoadError::ExportContractMismatch)
    );

    let mut changed = original;
    let dependencies = changed["exports"][0]["dependencies"]
        .as_array_mut()
        .expect("manifest dependencies are an array");
    let extra_dependency = dependencies[0].clone();
    dependencies.push(extra_dependency);
    let changed_bytes = sealed(changed)?;
    assert_eq!(
        neural_stream_memory_ir_shell::configuration::load_reviewed_policy(&changed_bytes, POLICY,),
        Err(neural_stream_memory_ir_shell::configuration::PolicyLoadError::ExportContractMismatch)
    );
    Ok(())
}

// The source, dependency and output identities are checked before use; the
// manifest identity must equal the digest of the manifest body.
#[test]
fn manifest_identity_shapes_are_checked_before_policy_loading() -> TestResult {
    let original: serde_json::Value = serde_json::from_slice(MANIFEST)?;
    let invalid = [
        (
            "/exports/0/source/identity",
            serde_json::json!(format!("b3:{}", "a".repeat(63))),
            neural_stream_memory_ir_shell::configuration::PolicyLoadError::ExportContractMismatch,
        ),
        (
            "/exports/0/dependencies/0/identity",
            serde_json::json!(format!("b3:{}", "a".repeat(63))),
            neural_stream_memory_ir_shell::configuration::PolicyLoadError::ExportContractMismatch,
        ),
        (
            "/exports/0/output/identity",
            serde_json::json!(format!("b3:{}", "a".repeat(63))),
            neural_stream_memory_ir_shell::configuration::PolicyLoadError::ExportContractMismatch,
        ),
    ];
    for (path, replacement, expected) in invalid {
        let mut changed = original.clone();
        *changed
            .pointer_mut(path)
            .expect("reviewed manifest identity path exists") = replacement;
        let changed_bytes = sealed(changed)?;
        assert_eq!(
            neural_stream_memory_ir_shell::configuration::load_reviewed_policy(
                &changed_bytes,
                POLICY,
            ),
            Err(expected),
            "manifest identity {path} must have the reviewed shape"
        );
    }
    Ok(())
}

// The manifest identity is the exporter's digest of the manifest body, not of
// the file's formatting: a body edited after export no longer carries it.
#[test]
fn manifest_identity_is_the_digest_of_the_manifest_body() -> TestResult {
    let original: serde_json::Value = serde_json::from_slice(MANIFEST)?;
    let reviewed = "b3:4b10045e917f96025654abd313ddc4118350076d002ae0a6b2896506dba79d73";
    let compact = serde_json::to_vec(&original)?;
    assert_eq!(
        neural_stream_memory_ir_shell::configuration::load_reviewed_policy(&compact, POLICY)?
            .manifest_identity(),
        reviewed
    );

    // Fields the loader cannot otherwise check are still bound by the identity.
    let edits = [
        (
            "/exports/0/source/identity",
            serde_json::json!(format!("b3:{}", "ab".repeat(32))),
        ),
        ("/exports/0/source/bytes", serde_json::json!(892)),
        (
            "/exports/0/dependencies/0/identity",
            serde_json::json!(format!("b3:{}", "cd".repeat(32))),
        ),
        ("/exports/0/dependencies/0/bytes", serde_json::json!(1)),
        (
            "/exports/0/non_claim",
            serde_json::json!("another non-claim"),
        ),
    ];
    for (path, replacement) in edits {
        let mut changed = original.clone();
        *changed
            .pointer_mut(path)
            .expect("reviewed manifest fixture path exists") = replacement;
        let stale = serde_json::to_vec(&changed)?;
        assert_eq!(
            neural_stream_memory_ir_shell::configuration::load_reviewed_policy(&stale, POLICY),
            Err(
                neural_stream_memory_ir_shell::configuration::PolicyLoadError::ExportContractMismatch
            ),
            "an edited {path} must not keep the reviewed manifest identity"
        );
        let resealed = sealed(changed)?;
        let resealed_identity =
            serde_json::from_slice::<serde_json::Value>(&resealed)?["manifest_identity"].clone();
        let loaded =
            neural_stream_memory_ir_shell::configuration::load_reviewed_policy(&resealed, POLICY)?;
        assert_ne!(loaded.manifest_identity(), reviewed);
        assert_eq!(Some(loaded.manifest_identity()), resealed_identity.as_str());
    }

    // Any other identity is refused: absent, well formed but another
    // digest, or malformed.
    let others = [
        format!("b3:{}", "0".repeat(64)),
        format!("b3:{}", "ab".repeat(32)),
        format!("b3:{}", "a".repeat(63)),
    ];
    for identity in others {
        let mut changed = original.clone();
        changed["manifest_identity"] = serde_json::Value::String(identity);
        let changed_bytes = serde_json::to_vec(&changed)?;
        assert_eq!(
            neural_stream_memory_ir_shell::configuration::load_reviewed_policy(
                &changed_bytes,
                POLICY,
            ),
            Err(
                neural_stream_memory_ir_shell::configuration::PolicyLoadError::ExportContractMismatch
            )
        );
    }
    Ok(())
}

// The all-zero digest means absent: the source and dependency identities may
// not be it, while any other digest, however close, is accepted.
#[test]
fn manifest_refuses_an_absent_source_or_dependency_identity() -> TestResult {
    let original: serde_json::Value = serde_json::from_slice(MANIFEST)?;
    let output_identity = format!("b3:{}", blake3::hash(POLICY).to_hex());
    for path in [
        "/exports/0/source/identity",
        "/exports/0/dependencies/0/identity",
    ] {
        let mut absent = original.clone();
        *absent
            .pointer_mut(path)
            .expect("reviewed manifest identity path exists") =
            serde_json::json!(format!("b3:{}", "0".repeat(64)));
        assert_eq!(
            neural_stream_memory_ir_shell::configuration::load_reviewed_policy(
                &sealed(absent)?,
                POLICY,
            ),
            Err(
                neural_stream_memory_ir_shell::configuration::PolicyLoadError::ExportContractMismatch
            ),
            "{path} must not be the absent identity"
        );
        for present in [
            format!("b3:1{}", "0".repeat(63)),
            format!("b3:{}1", "0".repeat(63)),
        ] {
            let mut changed = original.clone();
            *changed
                .pointer_mut(path)
                .expect("reviewed manifest identity path exists") = serde_json::json!(present);
            let loaded = neural_stream_memory_ir_shell::configuration::load_reviewed_policy(
                &sealed(changed)?,
                POLICY,
            )?;
            assert_eq!(loaded.output_identity(), output_identity);
        }
    }
    Ok(())
}

// Output identity and output byte count independently bind the generated bytes.
#[test]
fn generated_output_identity_and_length_are_independent() -> TestResult {
    let original: serde_json::Value = serde_json::from_slice(MANIFEST)?;
    let mut changed_identity = original.clone();
    changed_identity["exports"][0]["output"]["identity"] =
        serde_json::Value::String(format!("b3:{}", "0".repeat(64)));
    let changed_identity = sealed(changed_identity)?;
    assert_eq!(
        neural_stream_memory_ir_shell::configuration::load_reviewed_policy(
            &changed_identity,
            POLICY,
        ),
        Err(neural_stream_memory_ir_shell::configuration::PolicyLoadError::OutputIdentityMismatch)
    );

    let mut changed_length = original;
    changed_length["exports"][0]["output"]["bytes"] = serde_json::json!(POLICY.len() + 1);
    let changed_length = sealed(changed_length)?;
    assert_eq!(
        neural_stream_memory_ir_shell::configuration::load_reviewed_policy(&changed_length, POLICY,),
        Err(neural_stream_memory_ir_shell::configuration::PolicyLoadError::OutputIdentityMismatch)
    );
    Ok(())
}

// The consumer accepts only the exact policy wire schema and conflict semantics.
#[test]
fn policy_wire_rejects_each_unsupported_contract_value() -> TestResult {
    let original: serde_json::Value = serde_json::from_slice(POLICY)?;
    let cases = [
        ("/schema", serde_json::json!("other-policy")),
        (
            "/conflict/grouping",
            serde_json::json!("implicit-conflict-identity"),
        ),
        ("/conflict/equivalence", serde_json::json!("family-only")),
        (
            "/stable_ordering",
            serde_json::json!("claim-recorded-at-ascending"),
        ),
    ];
    for (path, replacement) in cases {
        let mut changed = original.clone();
        *changed
            .pointer_mut(path)
            .expect("generated policy fixture path exists") = replacement;
        let policy_bytes = serde_json::to_vec(&changed)?;
        let manifest_bytes = rebound_manifest(&policy_bytes)?;
        assert_eq!(
            neural_stream_memory_ir_shell::configuration::load_reviewed_policy(
                &manifest_bytes,
                &policy_bytes,
            ),
            Err(
                neural_stream_memory_ir_shell::configuration::PolicyLoadError::UnsupportedPolicyValue
            ),
            "policy field {path} must remain supported"
        );
    }
    Ok(())
}

// Resolver capabilities are closed labels, not arbitrary policy text.
#[test]
fn policy_wire_rejects_unknown_resolver_capabilities() -> TestResult {
    let mut policy: serde_json::Value = serde_json::from_slice(POLICY)?;
    policy["resolver_capabilities"][0] = serde_json::json!("memory.conflict.escalate");
    let policy_bytes = serde_json::to_vec(&policy)?;
    let manifest_bytes = rebound_manifest(&policy_bytes)?;
    assert_eq!(
        neural_stream_memory_ir_shell::configuration::load_reviewed_policy(
            &manifest_bytes,
            &policy_bytes,
        ),
        Err(neural_stream_memory_ir_shell::configuration::PolicyLoadError::UnsupportedPolicyValue)
    );
    Ok(())
}

// Identity syntax rejects bad length, prefix, non-hex text, and uppercase hex.
#[test]
fn manifest_identity_syntax_is_lowercase_b3_hex() -> TestResult {
    let original: serde_json::Value = serde_json::from_slice(MANIFEST)?;
    let invalid = [
        ("b3:", "a".repeat(63)),
        ("xx:", "a".repeat(64)),
        ("b3:", "g".repeat(64)),
        ("b3:", "A".repeat(64)),
    ];
    for (prefix, digest) in invalid {
        let mut changed = original.clone();
        changed["exports"][0]["source"]["identity"] =
            serde_json::Value::String(format!("{prefix}{digest}"));
        let changed_bytes = sealed(changed)?;
        assert_eq!(
            neural_stream_memory_ir_shell::configuration::load_reviewed_policy(
                &changed_bytes,
                POLICY,
            ),
            Err(
                neural_stream_memory_ir_shell::configuration::PolicyLoadError::ExportContractMismatch
            )
        );
    }
    Ok(())
}

// The generated policy identity is the BLAKE3 digest of the accepted output bytes.
#[test]
fn loaded_policy_identity_binds_generated_output_bytes() -> TestResult {
    let loaded =
        neural_stream_memory_ir_shell::configuration::load_reviewed_policy(MANIFEST, POLICY)?;
    assert_eq!(
        loaded.policy().identity().digest_bytes(),
        *blake3::hash(POLICY).as_bytes()
    );
    Ok(())
}
