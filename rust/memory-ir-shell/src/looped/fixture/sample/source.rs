//! Exact source and runtime identities for the frozen pilot fixture.

const CODE_FILES: [&str; 2] = ["configuration_ouro.py", "modeling_ouro.py"];

pub(super) fn pinned_runtime_identity()
-> Option<neural_stream_memory_ir_contracts_core::ContentIdentity> {
    let root = evidence_root();
    let raw = std::fs::read(root.join("runtime/SPARK_RUNTIME.json")).ok()?;
    let record: serde_json::Value = serde_json::from_slice(&raw).ok()?;
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("FIXTURE_MANIFEST.json")).ok()?).ok()?;
    let value = blake3::hash(&raw);
    let is_record_pinned = record["schema"] == "neural-stream.ouro-runtime-pin.v1"
        && record["host"] == "worker-node-01"
        && record["machine"] == "aarch64"
        && record["smoke"]
            .as_array()
            .is_some_and(|smoke| smoke.len() == 2);
    if !is_record_pinned {
        return None;
    }
    let digest = value.to_hex();
    let digest = digest.as_str();
    let decision = &manifest["runtime_decision"];
    if decision["status"] != "pinned" || decision["record_blake3"] != digest {
        return None;
    }
    let cohort = &manifest["cohort"];
    let is_cohort_pin_pattern = cohort[0]["runtime_pin"] == "pinned"
        && cohort[1]["runtime_pin"] == "pinned"
        && cohort[2]["runtime_pin"] == "unpinned";
    if !is_cohort_pin_pattern
        || cohort[0]["runtime_blake3"] != digest
        || cohort[1]["runtime_blake3"] != digest
    {
        return None;
    }
    debug_assert!(is_record_pinned);
    debug_assert!(is_cohort_pin_pattern);
    Some(neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(*value.as_bytes()))
}

/// True only for a current, pinned runtime receipt with two measured smokes.
#[must_use]
pub fn runtime_smoke_observed() -> bool {
    pinned_runtime_identity().is_some()
}

fn evidence_root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../research/current/looped_model_adapter")
}

/// The observed identity is calculated from inert local bytes, not the review claim.
pub(super) fn observed_code(repository: &str) -> Option<(blake3::Hash, [blake3::Hash; 2])> {
    let (owner, name) = repository.split_once('/')?;
    let root = evidence_root().join("external").join(owner).join(name);
    let files = CODE_FILES;
    let [Some(configuration), Some(modeling)] = files.map(|name| observed_file_digest(&root, name))
    else {
        return None;
    };
    let mut canonical = serde_json::to_vec(&std::collections::BTreeMap::from([
        (files[0], configuration.to_hex().to_string()),
        (files[1], modeling.to_hex().to_string()),
    ]))
    .ok()?;
    canonical.push(b'\n');
    Some((blake3::hash(&canonical), [configuration, modeling]))
}

fn observed_file_digest(root: &std::path::Path, name: &str) -> Option<blake3::Hash> {
    std::fs::read(root.join(format!("{name}.txt")))
        .map(|bytes| blake3::hash(&bytes))
        .ok()
}

struct ReviewPin<'a> {
    repository: &'a str,
    revision: &'a str,
}

fn review_evidence() -> Option<(serde_json::Value, serde_json::Value, Vec<u8>)> {
    let root = evidence_root();
    let manifest = serde_json::from_slice::<serde_json::Value>(
        &std::fs::read(root.join("FIXTURE_MANIFEST.json")).ok()?,
    )
    .ok()?;
    let raw_review = std::fs::read(root.join("reviews/CODE_REVIEW.json")).ok()?;
    let review = serde_json::from_slice::<serde_json::Value>(&raw_review).ok()?;
    Some((manifest, review, raw_review))
}

fn reviewed_files(
    row: &serde_json::Value,
    digests: [blake3::Hash; 2],
) -> Option<Vec<serde_json::Value>> {
    let files = row["files"].as_array()?;
    let mut expected_files = Vec::with_capacity(2);
    for (name, digest) in CODE_FILES.into_iter().zip(digests) {
        let file = files.iter().find(|file| file["name"] == name)?;
        if file["blake3"] != digest.to_hex().as_str() {
            return None;
        }
        expected_files.push(serde_json::json!({
            "name": name, "sha256": file["sha256"]
        }));
    }
    Some(expected_files)
}

fn reviewed_row_identity(
    row: &serde_json::Value,
    scope: &serde_json::Value,
    source: &ReviewPin<'_>,
    review_digest: &blake3::Hash,
) -> Option<neural_stream_memory_ir_contracts_core::ContentIdentity> {
    let (code, digests) = observed_code(source.repository)?;
    let expected_files = reviewed_files(row, digests)?;
    let is_reviewed_source = row["repository"] == source.repository
        && row["revision"] == source.revision
        && row["code_review"] == "reviewed";
    if !is_reviewed_source
        || row["code_review_blake3"] != review_digest.to_hex().as_str()
        || row["code_blake3"] != code.to_hex().as_str()
    {
        return None;
    }
    if scope
        != &serde_json::json!({
            "repository": source.repository,
            "revision": source.revision,
            "files": expected_files
        })
    {
        return None;
    }
    debug_assert!(is_reviewed_source);
    debug_assert_eq!(row["code_blake3"], code.to_hex().as_str());
    Some(neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(*code.as_bytes()))
}

/// Verify the frozen manifest and the currently stored review refer to the
/// same immutable revisions, SHA-256 receipts, and locally observed code bytes.
pub(super) fn reviewed_code_identities()
-> [Option<neural_stream_memory_ir_contracts_core::ContentIdentity>; 3] {
    let missing = [None; 3];
    let Some((manifest, review, raw_review)) = review_evidence() else {
        return missing;
    };
    if manifest["review_decision"]["status"] != "reviewed" {
        return missing;
    }
    let review_digest = blake3::hash(&raw_review);
    if manifest["review_decision"]["decision_blake3"] != review_digest.to_hex().as_str()
        || manifest["notice_decision"]["status"] != "accepted"
    {
        return missing;
    }
    if review["schema"] != "neural-stream.looped-model-code-review.v1"
        || review["decision"] != "reviewed"
    {
        return missing;
    }
    if review["approved_by"] != "operator"
        || review["operator_instruction"] != "do these. use a dgx spark"
    {
        return missing;
    }
    let (Some(cohort), Some(scope)) = (manifest["cohort"].as_array(), review["scope"].as_array())
    else {
        return missing;
    };
    if cohort.len() != super::PILOT.len() || scope.len() != super::PILOT.len() {
        return missing;
    }
    let mut result = missing;
    debug_assert_eq!(cohort.len(), result.len());
    debug_assert_eq!(scope.len(), result.len());
    for (index, &(_, repository, revision)) in super::PILOT.iter().enumerate() {
        let source = ReviewPin {
            repository,
            revision,
        };
        let Some(identity) =
            reviewed_row_identity(&cohort[index], &scope[index], &source, &review_digest)
        else {
            return missing;
        };
        result[index] = Some(identity);
    }
    result
}
