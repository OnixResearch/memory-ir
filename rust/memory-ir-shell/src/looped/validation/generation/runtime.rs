//! Bind the runtime pin, snapshot, compatibility review, and model identity.

pub(super) fn checked(
    paths: &super::SourcePaths<'_>,
    manifest: &serde_json::Value,
    entry: &serde_json::Value,
    observed: &super::super::wire::Generation,
) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, &'static str> {
    let raw = std::fs::read(paths.root.join("runtime/SPARK_RUNTIME.json"))
        .map_err(|_| "source-runtime-drift")?;
    let record: serde_json::Value =
        serde_json::from_slice(&raw).map_err(|_| "source-runtime-drift")?;
    let digest = checked_record(&record, &raw, &manifest["runtime_decision"], observed)?;
    let (snapshot, weight_sha) = checked_snapshot(paths, entry, &record)?;
    checked_compatibility(paths, entry, &record, snapshot)?;
    let identity = std::collections::BTreeMap::from([
        ("repository", paths.repository),
        ("revision", paths.revision),
        (
            "runtime_record_sha256",
            observed.runtime_record_sha256.as_str(),
        ),
        ("weights_sha256", weight_sha),
    ]);
    let binding = serde_json::to_vec(&identity).map_err(|_| "source-runtime-drift")?;
    if observed.model_id != super::sha256(&binding) {
        return Err("generation-model-drift");
    }
    debug_assert_eq!(record["schema"], "neural-stream.ouro-runtime-pin.v1");
    debug_assert_eq!(snapshot["revision"], paths.revision);
    Ok(neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(*digest.as_bytes()))
}

fn checked_record(
    record: &serde_json::Value,
    raw: &[u8],
    receipt: &serde_json::Value,
    observed: &super::super::wire::Generation,
) -> Result<blake3::Hash, &'static str> {
    let digest = blake3::hash(raw);
    let raw_sha256 = super::sha256(raw);
    checked_header(record)?;
    if receipt["record_blake3"] != digest.to_hex().as_str()
        || observed.runtime_blake3 != digest.to_hex().as_str()
    {
        return Err("source-runtime-drift");
    }
    if receipt["record_sha256"] != raw_sha256 || observed.runtime_record_sha256 != raw_sha256 {
        return Err("source-runtime-drift");
    }
    debug_assert_eq!(observed.runtime_blake3, digest.to_hex().as_str());
    debug_assert_eq!(observed.runtime_record_sha256, raw_sha256);
    Ok(digest)
}

fn checked_header(record: &serde_json::Value) -> Result<(), &'static str> {
    if record["schema"] != "neural-stream.ouro-runtime-pin.v1"
        || record["host"] != "worker-node-01"
        || record["machine"] != "aarch64"
    {
        return Err("source-runtime-drift");
    }
    if record["attention_backend"] != "sdpa" || record["precision"] != "bfloat16" {
        return Err("source-runtime-drift");
    }
    checked_fixed_depths(&record["fixed_depths"])?;
    Ok(())
}

fn checked_fixed_depths(value: &serde_json::Value) -> Result<(), &'static str> {
    let depths = value.as_array().ok_or("source-runtime-drift")?;
    if depths.len() != 4
        || !depths.iter().enumerate().all(|(index, depth)| {
            depth.as_u64()
                == u64::try_from(index)
                    .ok()
                    .and_then(|index| index.checked_add(1))
        })
    {
        return Err("source-runtime-drift");
    }
    Ok(())
}

fn checked_snapshot<'a, 'b>(
    paths: &super::SourcePaths<'_>,
    entry: &'a serde_json::Value,
    record: &'b serde_json::Value,
) -> Result<(&'b serde_json::Value, &'a str), &'static str> {
    let snapshots = record["snapshots"]
        .as_array()
        .ok_or("source-runtime-drift")?;
    let snapshot = snapshots
        .iter()
        .find(|item| item["repository"] == paths.repository)
        .ok_or("source-runtime-drift")?;
    let weights = entry["weights"].as_array().ok_or("source-runtime-drift")?;
    let weight = weights.first().ok_or("source-runtime-drift")?;
    let weight_sha = weight["sha256"].as_str().ok_or("source-runtime-drift")?;
    let source_files = entry["files"].as_array().ok_or("source-runtime-drift")?;
    let checked = snapshot["files"]
        .as_object()
        .ok_or("source-runtime-drift")?;
    let listing_raw = std::fs::read(
        paths
            .root
            .join("external")
            .join(paths.repository)
            .join("REVISION_LISTING.json"),
    )
    .map_err(|_| "source-runtime-drift")?;
    let listing: serde_json::Value =
        serde_json::from_slice(&listing_raw).map_err(|_| "source-runtime-drift")?;
    let listed_weights = listing["siblings"]
        .as_array()
        .ok_or("source-runtime-drift")?
        .iter()
        .find(|file| file["name"] == "model.safetensors")
        .ok_or("source-runtime-drift")?;
    if snapshot["revision"] != paths.revision || snapshots.len() != 2 {
        return Err("source-runtime-drift");
    }
    if weights.len() != 1 || weight["name"] != "model.safetensors" {
        return Err("source-runtime-drift");
    }
    if listed_weights["lfs_sha256"] != weight_sha
        || listed_weights["size"] != weight["bytes"]
        || snapshot["files"]["model.safetensors"] != weight_sha
    {
        return Err("source-runtime-drift");
    }
    if checked.len() != super::files::FILES.len().saturating_sub(1)
        || source_files.iter().any(|file| {
            let Some(name) = file["name"].as_str() else {
                return true;
            };
            !matches!(name, ".gitattributes" | "README.md" | "modeling_ouro.py")
                && snapshot["files"][name] != file["sha256"]
        })
    {
        return Err("source-runtime-drift");
    }
    debug_assert_eq!(weights.len(), 1);
    debug_assert_eq!(snapshots.len(), 2);
    Ok((snapshot, weight_sha))
}

fn checked_compatibility(
    paths: &super::SourcePaths<'_>,
    entry: &serde_json::Value,
    record: &serde_json::Value,
    snapshot: &serde_json::Value,
) -> Result<(), &'static str> {
    let compatibility_raw = std::fs::read(paths.root.join("reviews/COMPATIBILITY_REVIEW.json"))
        .map_err(|_| "source-runtime-drift")?;
    let compatibility: serde_json::Value =
        serde_json::from_slice(&compatibility_raw).map_err(|_| "source-runtime-drift")?;
    let review_raw = std::fs::read(paths.root.join("reviews/CODE_REVIEW.json"))
        .map_err(|_| "source-runtime-drift")?;
    let script = std::fs::read(
        paths
            .root
            .join("../../../environment/ouro/compatibility.py"),
    )
    .map_err(|_| "source-runtime-drift")?;
    let wheel_lock = std::fs::read(
        paths
            .root
            .join("../../../environment/ouro/requirements.lock"),
    )
    .map_err(|_| "source-runtime-drift")?;
    let patch = compatibility["scope"]
        .as_array()
        .ok_or("source-runtime-drift")?
        .iter()
        .find(|item| item["repository"] == paths.repository)
        .ok_or("source-runtime-drift")?;
    let upstream = entry["files"]
        .as_array()
        .ok_or("source-runtime-drift")?
        .iter()
        .find(|item| item["name"] == "modeling_ouro.py")
        .ok_or("source-runtime-drift")?;
    if compatibility["decision"] != "reviewed"
        || record["compatibility_review_sha256"] != super::sha256(&compatibility_raw)
        || record["review_sha256"] != super::sha256(&review_raw)
    {
        return Err("source-runtime-drift");
    }
    if compatibility["script_sha256"] != super::sha256(&script)
        || record["wheel_lock_sha256"] != super::sha256(&wheel_lock)
    {
        return Err("source-runtime-drift");
    }
    if patch["revision"] != paths.revision
        || patch["upstream_sha256"] != upstream["sha256"]
        || patch["patched_sha256"] != snapshot["files"]["modeling_ouro.py"]
    {
        return Err("source-runtime-drift");
    }
    debug_assert_eq!(compatibility["decision"], "reviewed");
    debug_assert_eq!(patch["revision"], paths.revision);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::sync::atomic::{AtomicU64, Ordering};

    const REPOSITORY: &str = "ByteDance/Ouro-1.4B-Thinking";
    const REVISION: &str = "3aaa2224253a92ca45cf2e3d427c360e1ef9c93d";
    const WEIGHT_SHA: &str = "abababababababababababababababababababababababababababababababab";

    struct TestDirectory(std::path::PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "memory-ir-looped-runtime-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir(&path).expect("unique test directory");
            Self(path)
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).expect("remove test directory");
        }
    }

    fn generation() -> super::super::super::wire::Generation {
        super::super::super::wire::Generation {
            repository: REPOSITORY.to_owned(),
            revision: REVISION.to_owned(),
            files_blake3: String::new(),
            code_blake3: String::new(),
            runtime_blake3: String::new(),
            runtime_record_sha256: String::new(),
            model_id: String::new(),
            prompt: String::new(),
            prompt_sha256: String::new(),
            depth: 0,
            executed_steps: 0,
            selected_step: 0,
            prompt_tokens: 0,
            output_tokens: 0,
            elapsed_us: 0,
            peak_memory_bytes: 0,
            forward_passes: 0,
            work_block_applications: 0,
        }
    }

    fn valid_header() -> Value {
        json!({
            "schema": "neural-stream.ouro-runtime-pin.v1",
            "host": "worker-node-01",
            "machine": "aarch64",
            "attention_backend": "sdpa",
            "precision": "bfloat16",
            "fixed_depths": [1, 2, 3, 4]
        })
    }

    // Pins the runtime record's complete byte receipt in both producer claims.
    #[test]
    fn runtime_record_requires_both_blake3_and_sha256_receipts() {
        let record = valid_header();
        let raw = serde_json::to_vec(&record).expect("serialize runtime record");
        let digest = blake3::hash(&raw);
        let raw_sha256 = super::super::sha256(&raw);
        let mut receipt = json!({
            "record_blake3": digest.to_hex().as_str(),
            "record_sha256": raw_sha256
        });
        let mut seen = generation();
        seen.runtime_blake3 = digest.to_hex().to_string();
        seen.runtime_record_sha256 = raw_sha256.clone();

        let mut bad_receipt = receipt.clone();
        bad_receipt["record_blake3"] = json!("wrong");
        assert_eq!(
            checked_record(&record, &raw, &bad_receipt, &seen).err(),
            Some("source-runtime-drift")
        );

        let mut bad_observation = generation();
        bad_observation.runtime_blake3 = "wrong".to_owned();
        bad_observation.runtime_record_sha256 = raw_sha256.clone();
        assert_eq!(
            checked_record(&record, &raw, &receipt, &bad_observation).err(),
            Some("source-runtime-drift")
        );

        receipt["record_sha256"] = json!("wrong");
        assert_eq!(
            checked_record(&record, &raw, &receipt, &seen).err(),
            Some("source-runtime-drift")
        );

        receipt["record_sha256"] = json!(raw_sha256);
        let mut bad_sha_observation = generation();
        bad_sha_observation.runtime_blake3 = digest.to_hex().to_string();
        bad_sha_observation.runtime_record_sha256 = "wrong".to_owned();
        assert_eq!(
            checked_record(&record, &raw, &receipt, &bad_sha_observation).err(),
            Some("source-runtime-drift")
        );
    }

    // Pins propagation of a malformed runtime header through record checking.
    #[test]
    fn runtime_record_propagates_header_failure() {
        let mut record = valid_header();
        record["host"] = json!("unapproved-host");
        let raw = serde_json::to_vec(&record).expect("serialize runtime record");
        let digest = blake3::hash(&raw);
        let raw_sha256 = super::super::sha256(&raw);
        let receipt = json!({
            "record_blake3": digest.to_hex().as_str(),
            "record_sha256": raw_sha256
        });
        let mut seen = generation();
        seen.runtime_blake3 = digest.to_hex().to_string();
        seen.runtime_record_sha256 = raw_sha256;
        assert_eq!(
            checked_record(&record, &raw, &receipt, &seen).err(),
            Some("source-runtime-drift")
        );
    }

    // Pins each host, architecture, backend, and precision runtime identity.
    #[test]
    fn runtime_header_rejects_each_unpinned_value() {
        for field in [
            "schema",
            "host",
            "machine",
            "attention_backend",
            "precision",
        ] {
            let mut record = valid_header();
            record[field] = json!("unapproved");
            assert_eq!(
                checked_header(&record),
                Err("source-runtime-drift"),
                "{field}"
            );
        }
    }

    // Pins fixed-depth cardinality and the exact ordered 1-through-4 sequence.
    #[test]
    fn fixed_depths_reject_wrong_length_and_order() {
        assert_eq!(
            checked_fixed_depths(&json!([1, 2, 3])),
            Err("source-runtime-drift")
        );
        assert_eq!(
            checked_fixed_depths(&json!([1, 2, 3, 5])),
            Err("source-runtime-drift")
        );
    }

    // Pins propagation of invalid fixed-depth evidence through the runtime header.
    #[test]
    fn runtime_header_propagates_invalid_fixed_depths() {
        let mut record = valid_header();
        record["fixed_depths"] = json!([1, 2, 3]);
        assert_eq!(checked_header(&record), Err("source-runtime-drift"));
    }

    fn snapshot_data() -> (Value, Value, Value) {
        let entry = json!({
            "weights": [{"name": "model.safetensors", "sha256": WEIGHT_SHA, "bytes": 123}],
            "files": [{"name": "config.json", "sha256": "config-sha"}]
        });
        let snapshot = json!({
            "repository": REPOSITORY,
            "revision": REVISION,
            "files": {
                "model.safetensors": WEIGHT_SHA,
                "config.json": "config-sha",
                "configuration_ouro.py": "configuration-sha",
                "merges.txt": "merges-sha",
                "special_tokens_map.json": "special-sha",
                "tokenizer.json": "tokenizer-sha",
                "tokenizer_config.json": "tokenizer-config-sha",
                "vocab.json": "vocab-sha",
                "tokenizer.model": "extra-sha"
            }
        });
        let record = json!({
            "snapshots": [snapshot, {"repository": "other/repository", "revision": "other", "files": {}}]
        });
        let listing = json!({
            "siblings": [{"name": "model.safetensors", "lfs_sha256": WEIGHT_SHA, "size": 123}]
        });
        (entry, record, listing)
    }

    fn store_listing(directory: &TestDirectory, listing: &Value) {
        store_listing_at(&directory.0, listing);
    }

    fn store_listing_at(root: &std::path::Path, listing: &Value) {
        let listing_path = root
            .join("external")
            .join(REPOSITORY)
            .join("REVISION_LISTING.json");
        std::fs::create_dir_all(listing_path.parent().unwrap()).expect("listing directory");
        std::fs::write(
            listing_path,
            serde_json::to_vec(listing).expect("serialize revision listing"),
        )
        .expect("write revision listing");
    }

    fn check_snapshot(
        directory: &TestDirectory,
        entry: &Value,
        record: &Value,
    ) -> Result<(Value, String), &'static str> {
        let paths = super::super::SourcePaths {
            root: &directory.0,
            repository: REPOSITORY,
            revision: REVISION,
        };
        checked_snapshot(&paths, entry, record)
            .map(|(snapshot, weight_sha)| (snapshot.clone(), weight_sha.to_owned()))
    }

    // Pins each snapshot, weight, and listed-file receipt independently.
    #[test]
    fn snapshot_rejects_each_mismatched_binding() {
        for case in [
            "revision",
            "snapshot count",
            "weight count",
            "weight name",
            "listed weight hash",
            "listed weight size",
            "snapshot weight hash",
            "checked file count",
            "source file digest",
        ] {
            let directory = TestDirectory::new();
            let (mut entry, mut record, mut listing) = snapshot_data();
            match case {
                "revision" => record["snapshots"][0]["revision"] = json!("other-revision"),
                "snapshot count" => {
                    record["snapshots"].as_array_mut().unwrap().pop();
                }
                "weight count" => entry["weights"].as_array_mut().unwrap().push(json!({
                    "name": "other.safetensors", "sha256": "other", "bytes": 1
                })),
                "weight name" => entry["weights"][0]["name"] = json!("other.safetensors"),
                "listed weight hash" => listing["siblings"][0]["lfs_sha256"] = json!("wrong"),
                "listed weight size" => listing["siblings"][0]["size"] = json!(124),
                "snapshot weight hash" => {
                    record["snapshots"][0]["files"]["model.safetensors"] = json!("wrong")
                }
                "checked file count" => {
                    record["snapshots"][0]["files"]
                        .as_object_mut()
                        .unwrap()
                        .remove("tokenizer.model");
                }
                "source file digest" => entry["files"][0]["sha256"] = json!("wrong"),
                _ => unreachable!(),
            }
            store_listing(&directory, &listing);
            assert_eq!(
                check_snapshot(&directory, &entry, &record).err(),
                Some("source-runtime-drift"),
                "{case}"
            );
        }
    }

    // Pins rejection when a listed source file has no name to compare.
    #[test]
    fn snapshot_rejects_source_rows_without_a_name() {
        let directory = TestDirectory::new();
        let (mut entry, record, listing) = snapshot_data();
        entry["files"] = json!([{"sha256": "config-sha"}]);
        store_listing(&directory, &listing);
        let result = check_snapshot(&directory, &entry, &record)
            .map(|(snapshot, weight)| (snapshot["revision"].clone(), weight));
        assert_eq!(result.err(), Some("source-runtime-drift"));
    }

    fn compatibility_case() -> (TestDirectory, Value, Value, Value) {
        let directory = TestDirectory::new();
        let root = directory.0.join("research/current/looped_model_adapter");
        std::fs::create_dir_all(root.join("reviews")).expect("review directory");
        let environment = directory.0.join("environment/ouro");
        std::fs::create_dir_all(&environment).expect("environment directory");
        std::fs::write(
            environment.join("compatibility.py"),
            b"compatibility script\n",
        )
        .expect("write script");
        std::fs::write(environment.join("requirements.lock"), b"wheel==1\n").expect("write lock");
        let script_sha = super::super::sha256(b"compatibility script\n");
        let lock_sha = super::super::sha256(b"wheel==1\n");
        let review_raw = b"{\"decision\":\"reviewed\"}";
        std::fs::write(root.join("reviews/CODE_REVIEW.json"), review_raw)
            .expect("write code review");
        let compatibility = json!({
            "decision": "reviewed",
            "script_sha256": script_sha,
            "scope": [{
                "repository": REPOSITORY,
                "revision": REVISION,
                "upstream_sha256": "upstream-sha",
                "patched_sha256": "patched-sha"
            }]
        });
        let compatibility_raw = serde_json::to_vec(&compatibility).expect("serialize review");
        std::fs::write(
            root.join("reviews/COMPATIBILITY_REVIEW.json"),
            &compatibility_raw,
        )
        .expect("write compatibility review");
        let record = json!({
            "compatibility_review_sha256": super::super::sha256(&compatibility_raw),
            "review_sha256": super::super::sha256(review_raw),
            "wheel_lock_sha256": lock_sha
        });
        let entry = json!({
            "files": [{"name": "modeling_ouro.py", "sha256": "upstream-sha"}]
        });
        let snapshot = json!({"files": {"modeling_ouro.py": "patched-sha"}});
        (directory, compatibility, record, json!([entry, snapshot]))
    }

    fn check_compatibility(
        directory: &TestDirectory,
        compatibility: &Value,
        mut record: Value,
        entry_and_snapshot: &Value,
    ) -> Result<(), &'static str> {
        let root = directory.0.join("research/current/looped_model_adapter");
        let raw = serde_json::to_vec(compatibility).expect("serialize compatibility review");
        std::fs::write(root.join("reviews/COMPATIBILITY_REVIEW.json"), &raw)
            .expect("write compatibility review");
        record["compatibility_review_sha256"] = json!(super::super::sha256(&raw));
        let entry = &entry_and_snapshot[0];
        let snapshot = &entry_and_snapshot[1];
        let paths = super::super::SourcePaths {
            root: &root,
            repository: REPOSITORY,
            revision: REVISION,
        };
        checked_compatibility(&paths, entry, &record, snapshot)
    }

    // Pins the compatibility review's status, content receipts, and patch scope.
    #[test]
    fn compatibility_review_rejects_each_mismatched_binding() {
        for case in [
            "decision",
            "compatibility review receipt",
            "code review receipt",
            "script receipt",
            "wheel lock receipt",
            "patch revision",
            "upstream source digest",
            "patched source digest",
        ] {
            let (directory, mut compatibility, record, entry_and_snapshot) = compatibility_case();
            let mut adjusted_record = record.clone();
            match case {
                "decision" => compatibility["decision"] = json!("rejected"),
                "compatibility review receipt" => {
                    adjusted_record["compatibility_review_sha256"] = json!("wrong")
                }
                "code review receipt" => adjusted_record["review_sha256"] = json!("wrong"),
                "script receipt" => compatibility["script_sha256"] = json!("wrong"),
                "wheel lock receipt" => adjusted_record["wheel_lock_sha256"] = json!("wrong"),
                "patch revision" => compatibility["scope"][0]["revision"] = json!("wrong"),
                "upstream source digest" => {
                    compatibility["scope"][0]["upstream_sha256"] = json!("wrong")
                }
                "patched source digest" => {
                    compatibility["scope"][0]["patched_sha256"] = json!("wrong")
                }
                _ => unreachable!(),
            }
            if case == "compatibility review receipt" {
                let root = directory.0.join("research/current/looped_model_adapter");
                let raw = serde_json::to_vec(&compatibility).unwrap();
                std::fs::write(root.join("reviews/COMPATIBILITY_REVIEW.json"), raw)
                    .expect("write compatibility review");
                let paths = super::super::SourcePaths {
                    root: &root,
                    repository: REPOSITORY,
                    revision: REVISION,
                };
                assert_eq!(
                    checked_compatibility(
                        &paths,
                        &entry_and_snapshot[0],
                        &adjusted_record,
                        &entry_and_snapshot[1]
                    ),
                    Err("source-runtime-drift"),
                    "{case}"
                );
            } else {
                assert_eq!(
                    check_compatibility(
                        &directory,
                        &compatibility,
                        adjusted_record,
                        &entry_and_snapshot
                    ),
                    Err("source-runtime-drift"),
                    "{case}"
                );
            }
        }
    }

    fn top_level_case() -> (
        TestDirectory,
        Value,
        Value,
        Value,
        super::super::super::wire::Generation,
    ) {
        let directory = TestDirectory::new();
        let root = directory.0.join("research/current/looped_model_adapter");
        std::fs::create_dir_all(root.join("runtime")).expect("runtime directory");
        let (entry, snapshot_source, listing) = snapshot_data();
        let runtime_record = json!({
            "schema": "neural-stream.ouro-runtime-pin.v1",
            "host": "worker-node-01",
            "machine": "aarch64",
            "attention_backend": "sdpa",
            "precision": "bfloat16",
            "fixed_depths": [1, 2, 3, 4],
            "snapshots": snapshot_source["snapshots"].clone()
        });
        let record = runtime_record;
        let raw = serde_json::to_vec(&record).expect("serialize runtime record");
        let digest = blake3::hash(&raw);
        let raw_sha = super::super::sha256(&raw);
        std::fs::write(root.join("runtime/SPARK_RUNTIME.json"), &raw).expect("write runtime");
        store_listing_at(&root, &listing);
        let manifest = json!({
            "runtime_decision": {
                "record_blake3": digest.to_hex().as_str(),
                "record_sha256": raw_sha
            }
        });
        let mut seen = generation();
        seen.runtime_blake3 = digest.to_hex().to_string();
        seen.runtime_record_sha256 = raw_sha.clone();
        let identity = std::collections::BTreeMap::from([
            ("repository", REPOSITORY),
            ("revision", REVISION),
            ("runtime_record_sha256", seen.runtime_record_sha256.as_str()),
            ("weights_sha256", WEIGHT_SHA),
        ]);
        seen.model_id = super::super::sha256(&serde_json::to_vec(&identity).unwrap());
        (directory, manifest, entry, record, seen)
    }

    // Pins failure propagation from the top-level runtime check into compatibility.
    #[test]
    fn top_level_runtime_check_propagates_compatibility_failure() {
        let (directory, manifest, entry, _record, seen) = top_level_case();
        let root = directory.0.join("research/current/looped_model_adapter");
        let paths = super::super::SourcePaths {
            root: &root,
            repository: REPOSITORY,
            revision: REVISION,
        };
        let raw = std::fs::read(root.join("runtime/SPARK_RUNTIME.json")).unwrap();
        assert_eq!(
            checked_record(
                &entry_record(&raw),
                &raw,
                &manifest["runtime_decision"],
                &seen
            )
            .err(),
            None
        );
        let record = entry_record(&raw);
        assert_eq!(
            checked_snapshot(&paths, &entry, &record)
                .map(|(snapshot, weight)| (snapshot["revision"].clone(), weight.to_owned())),
            Ok((json!(REVISION), WEIGHT_SHA.to_owned()))
        );
        assert_eq!(
            checked_compatibility(&paths, &entry, &record, &record["snapshots"][0]).err(),
            Some("source-runtime-drift")
        );
        assert_eq!(
            checked(&paths, &manifest, &entry, &seen).err(),
            Some("source-runtime-drift")
        );
    }

    fn entry_record(raw: &[u8]) -> Value {
        serde_json::from_slice(raw).expect("valid runtime record")
    }
}
