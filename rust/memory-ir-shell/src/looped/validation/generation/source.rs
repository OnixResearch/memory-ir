//! Bind the observed member to the reviewed fixture manifest and its evidence.

pub(super) struct Bindings {
    pub(super) registry: neural_stream_memory_ir_core::looped::Registration,
    pub(super) observation: neural_stream_memory_ir_core::looped::Observation,
    pub(super) layers: u16,
}

struct Receipts {
    files: neural_stream_memory_ir_contracts_core::ContentIdentity,
    notice: neural_stream_memory_ir_contracts_core::ContentIdentity,
    runtime: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

struct ManifestRow<'a> {
    paths: super::SourcePaths<'a>,
    manifest: &'a serde_json::Value,
    entry: &'a serde_json::Value,
    observed: &'a super::super::wire::Generation,
    index: usize,
}

pub(super) fn checked(observed: &super::super::wire::Generation) -> Result<Bindings, &'static str> {
    let cohort = crate::looped::fixture::sample::PILOT;
    let index = cohort
        .iter()
        .position(|&(_, repo, _)| repo == observed.repository.as_str())
        .ok_or("source-unregistered")?;
    let (_, repository, revision) = cohort[index];
    if observed.revision != revision || index >= 2 {
        return Err("source-unregistered");
    }
    debug_assert!(index < 2);
    debug_assert_eq!(observed.revision, revision);
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../research/current/looped_model_adapter");
    let manifest = checked_manifest(&root)?;
    let paths = super::SourcePaths {
        root: &root,
        repository,
        revision,
    };
    let entry = &manifest["cohort"][index];
    checked_entry(&manifest, entry, observed, &paths, index)?;
    let receipts = Receipts {
        files: super::files::checked(&paths, entry)?,
        notice: super::notice::checked(&paths, &manifest)?,
        runtime: super::runtime::checked(&paths, &manifest, entry, observed)?,
    };
    reviewed(
        &ManifestRow {
            paths,
            manifest: &manifest,
            entry,
            observed,
            index,
        },
        receipts,
    )
}

fn checked_manifest(root: &std::path::Path) -> Result<serde_json::Value, &'static str> {
    let raw =
        std::fs::read(root.join("FIXTURE_MANIFEST.json")).map_err(|_| "source-manifest-drift")?;
    let manifest: serde_json::Value =
        serde_json::from_slice(&raw).map_err(|_| "source-manifest-drift")?;
    if manifest["schema"] != "neural-stream.looped-model-adapter-manifest.v1" {
        return Err("source-manifest-drift");
    }
    let expected = manifest["manifest_blake3"]
        .as_str()
        .ok_or("source-manifest-drift")?;
    let ordered: std::collections::BTreeMap<_, _> = manifest
        .as_object()
        .ok_or("source-manifest-drift")?
        .iter()
        .filter(|(key, _)| key.as_str() != "manifest_blake3")
        .collect();
    if blake3::hash(&super::fixture_json(&ordered)?)
        .to_hex()
        .as_str()
        != expected
    {
        return Err("source-manifest-drift");
    }
    debug_assert!(manifest.is_object());
    debug_assert_eq!(
        manifest["schema"],
        "neural-stream.looped-model-adapter-manifest.v1"
    );
    Ok(manifest)
}

fn checked_entry(
    manifest: &serde_json::Value,
    entry: &serde_json::Value,
    observed: &super::super::wire::Generation,
    paths: &super::SourcePaths<'_>,
    index: usize,
) -> Result<(), &'static str> {
    let cohort = crate::looped::fixture::sample::PILOT;
    if manifest["cohort"]
        .as_array()
        .is_none_or(|rows| rows.len() != cohort.len())
    {
        return Err("source-manifest-drift");
    }
    let member = if index == 0 {
        "ouro-1.4b-thinking"
    } else {
        "ouro-1.4b"
    };
    if entry["repository"] != paths.repository
        || entry["revision"] != paths.revision
        || entry["member"] != member
    {
        return Err("source-manifest-drift");
    }
    if entry["code_review"] != "reviewed" || entry["runtime_pin"] != "pinned" {
        return Err("source-manifest-drift");
    }
    if !decision_accepted(&manifest["review_decision"], "reviewed")
        || !decision_accepted(&manifest["notice_decision"], "accepted")
        || !decision_accepted(&manifest["runtime_decision"], "pinned")
    {
        return Err("source-manifest-drift");
    }
    if entry["code_blake3"] != observed.code_blake3
        || entry["files_blake3"] != observed.files_blake3
        || entry["runtime_blake3"] != observed.runtime_blake3
    {
        return Err("source-manifest-drift");
    }
    if entry["config_layers"] != 24 || entry["config_recurrent_steps"] != 4 {
        return Err("source-manifest-drift");
    }
    debug_assert_eq!(entry["config_layers"], 24);
    debug_assert_eq!(
        manifest["cohort"].as_array().map(Vec::len),
        Some(cohort.len())
    );
    Ok(())
}

fn decision_accepted(decision: &serde_json::Value, status: &str) -> bool {
    decision["status"] == status && decision["issues"].as_array().is_some_and(Vec::is_empty)
}

fn reviewed(row: &ManifestRow<'_>, receipts: Receipts) -> Result<Bindings, &'static str> {
    let (member, _, _) = crate::looped::fixture::sample::PILOT[row.index];
    let reviewed = crate::looped::fixture::sample::pilot_registry()[row.index];
    let original = crate::looped::fixture::sample::pilot_observations()[row.index];
    if reviewed.member != member
        || reviewed.revision != crate::looped::fixture::sample::commit(row.paths.revision)
    {
        return Err("source-review-drift");
    }
    if reviewed.code != neural_stream_memory_ir_core::looped::CodeReview::Reviewed(original.code)
        || reviewed.runtime
            != neural_stream_memory_ir_core::looped::RuntimePin::Pinned(receipts.runtime)
    {
        return Err("source-review-drift");
    }
    let observed_code = super::super::parse::identity(&row.observed.code_blake3)
        .map_err(|_| "source-code-drift")?;
    if original.code != observed_code
        || row.entry["code_review_blake3"] != row.manifest["review_decision"]["decision_blake3"]
    {
        return Err("source-review-drift");
    }
    debug_assert_eq!(reviewed.member, member);
    debug_assert_eq!(
        reviewed.runtime,
        neural_stream_memory_ir_core::looped::RuntimePin::Pinned(receipts.runtime)
    );
    let registry = neural_stream_memory_ir_core::looped::Registration {
        member,
        repository: super::digest_identity(row.paths.repository.as_bytes()),
        revision: reviewed.revision,
        files: receipts.files,
        notice: Some(receipts.notice),
        code: reviewed.code,
        runtime: reviewed.runtime,
    };
    let observation = neural_stream_memory_ir_core::looped::Observation {
        member,
        repository: registry.repository,
        revision: neural_stream_memory_ir_core::looped::RevisionPin::parse(&row.observed.revision),
        files: super::super::parse::identity(&row.observed.files_blake3)
            .map_err(|_| "source-files-drift")?,
        notice: Some(receipts.notice),
        code: observed_code,
        runtime: super::super::parse::identity(&row.observed.runtime_blake3)
            .map_err(|_| "source-runtime-drift")?,
    };
    Ok(Bindings {
        registry,
        observation,
        layers: 24,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use neural_stream_memory_ir_contracts_core::ContentIdentity;
    use serde_json::{Value, json};
    use std::sync::atomic::{AtomicU64, Ordering};

    const REPOSITORY: &str = "ByteDance/Ouro-1.4B-Thinking";
    const REVISION: &str = "3aaa2224253a92ca45cf2e3d427c360e1ef9c93d";

    struct TestDirectory(std::path::PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "memory-ir-looped-source-{}-{}",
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

    fn observed() -> super::super::super::wire::Generation {
        super::super::super::wire::Generation {
            repository: REPOSITORY.to_owned(),
            revision: REVISION.to_owned(),
            files_blake3: "files".to_owned(),
            code_blake3: "code".to_owned(),
            runtime_blake3: "runtime".to_owned(),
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

    fn entry_inputs() -> (Value, Value) {
        (
            json!({
                "cohort": [{}, {}, {}],
                "review_decision": {"status": "reviewed", "issues": []},
                "notice_decision": {"status": "accepted", "issues": []},
                "runtime_decision": {"status": "pinned", "issues": []}
            }),
            json!({
                "repository": REPOSITORY,
                "revision": REVISION,
                "member": "ouro-1.4b-thinking",
                "code_review": "reviewed",
                "runtime_pin": "pinned",
                "code_blake3": "code",
                "files_blake3": "files",
                "runtime_blake3": "runtime",
                "config_layers": 24,
                "config_recurrent_steps": 4
            }),
        )
    }

    fn check_entry(
        manifest: &Value,
        entry: &Value,
        generation: &super::super::super::wire::Generation,
        index: usize,
    ) -> Result<(), &'static str> {
        let root = std::path::Path::new("unused-by-checked-entry");
        let paths = super::super::SourcePaths {
            root,
            repository: REPOSITORY,
            revision: REVISION,
        };
        checked_entry(manifest, entry, generation, &paths, index)
    }

    // Pins the closed cohort boundary before source evidence is inspected.
    #[test]
    fn upper_bound_pilot_row_is_unregistered() {
        let (_, repository, revision) = crate::looped::fixture::sample::PILOT[2];
        let mut generation = observed();
        generation.repository = repository.to_owned();
        generation.revision = revision.to_owned();
        assert_eq!(checked(&generation).err(), Some("source-unregistered"));
    }

    // Pins the manifest's content digest independently of its valid schema.
    #[test]
    fn manifest_digest_must_bind_the_manifest_body() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../research/current/looped_model_adapter/FIXTURE_MANIFEST.json");
        let mut manifest: Value =
            serde_json::from_slice(&std::fs::read(fixture).expect("fixture manifest"))
                .expect("valid fixture manifest");
        manifest["manifest_blake3"] = json!("00".repeat(32));
        let directory = TestDirectory::new();
        std::fs::write(
            directory.0.join("FIXTURE_MANIFEST.json"),
            serde_json::to_vec(&manifest).expect("serialize manifest"),
        )
        .expect("write test manifest");
        assert_eq!(checked_manifest(&directory.0), Err("source-manifest-drift"));
    }

    // Pins each independent manifest cohort, row, review, decision, identity,
    // and fixed-configuration rejection with all remaining fields valid.
    #[test]
    fn manifest_entry_rejects_each_drift() {
        let (base_manifest, base_entry) = entry_inputs();
        let cases = [
            "cohort length",
            "repository",
            "revision",
            "member",
            "code review",
            "runtime pin",
            "review decision status",
            "review decision issues",
            "notice decision",
            "runtime decision",
            "code identity",
            "file identity",
            "runtime identity",
            "layer count",
            "recurrent steps",
        ];
        for case in cases {
            let mut manifest = base_manifest.clone();
            let mut entry = base_entry.clone();
            match case {
                "cohort length" => manifest["cohort"] = json!([{}, {}]),
                "repository" => entry["repository"] = json!("other/repository"),
                "revision" => entry["revision"] = json!("other-revision"),
                "member" => entry["member"] = json!("other-member"),
                "code review" => entry["code_review"] = json!("unreviewed"),
                "runtime pin" => entry["runtime_pin"] = json!("unpinned"),
                "review decision status" => {
                    manifest["review_decision"]["status"] = json!("rejected")
                }
                "review decision issues" => {
                    manifest["review_decision"]["issues"] = json!(["unresolved"])
                }
                "notice decision" => manifest["notice_decision"]["status"] = json!("rejected"),
                "runtime decision" => manifest["runtime_decision"]["status"] = json!("unpinned"),
                "code identity" => entry["code_blake3"] = json!("other-code"),
                "file identity" => entry["files_blake3"] = json!("other-files"),
                "runtime identity" => entry["runtime_blake3"] = json!("other-runtime"),
                "layer count" => entry["config_layers"] = json!(23),
                "recurrent steps" => entry["config_recurrent_steps"] = json!(3),
                _ => unreachable!(),
            }
            assert_eq!(
                check_entry(&manifest, &entry, &observed(), 0),
                Err("source-manifest-drift"),
                "{case}"
            );
        }
    }

    // Pins both halves of the reviewed-decision predicate.
    #[test]
    fn decision_requires_expected_status_and_no_issues() {
        assert!(!decision_accepted(
            &json!({"status": "rejected", "issues": []}),
            "reviewed"
        ));
        assert!(!decision_accepted(
            &json!({"status": "reviewed", "issues": ["unresolved"]}),
            "reviewed"
        ));
    }

    // Pins the fixed member label selected for the first cohort row.
    #[test]
    fn first_cohort_row_uses_thinking_member_label() {
        let (manifest, entry) = entry_inputs();
        assert_eq!(check_entry(&manifest, &entry, &observed(), 0), Ok(()));
    }

    fn reviewed_case(
        observed_code: Option<&str>,
        entry_review_hash: Option<&str>,
        runtime: Option<ContentIdentity>,
    ) -> Result<Bindings, &'static str> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../research/current/looped_model_adapter");
        let manifest: Value = serde_json::from_slice(
            &std::fs::read(root.join("FIXTURE_MANIFEST.json")).expect("fixture manifest"),
        )
        .expect("valid fixture manifest");
        let mut entry = manifest["cohort"][0].clone();
        let decision_hash = manifest["review_decision"]["decision_blake3"]
            .as_str()
            .expect("review decision digest");
        entry["code_review_blake3"] = json!(entry_review_hash.unwrap_or(decision_hash));
        let code = observed_code.unwrap_or_else(|| {
            manifest["cohort"][0]["code_blake3"]
                .as_str()
                .expect("observed code digest")
        });
        let mut generation = observed();
        generation.code_blake3 = code.to_owned();
        generation.files_blake3 = entry["files_blake3"].as_str().unwrap().to_owned();
        generation.runtime_blake3 = entry["runtime_blake3"].as_str().unwrap().to_owned();
        let paths = super::super::SourcePaths {
            root: &root,
            repository: REPOSITORY,
            revision: REVISION,
        };
        let row = ManifestRow {
            paths,
            manifest: &manifest,
            entry: &entry,
            observed: &generation,
            index: 0,
        };
        let reviewed_runtime = match &crate::looped::fixture::sample::pilot_registry()[0].runtime {
            neural_stream_memory_ir_core::looped::RuntimePin::Pinned(identity) => *identity,
            neural_stream_memory_ir_core::looped::RuntimePin::Unpinned => {
                panic!("first pilot runtime is pinned")
            }
        };
        reviewed(
            &row,
            Receipts {
                files: ContentIdentity::from_digest([0x51; 32]),
                notice: ContentIdentity::from_digest([0x52; 32]),
                runtime: runtime.unwrap_or(reviewed_runtime),
            },
        )
    }

    // Pins the runtime receipt match required by the reviewed source row.
    #[test]
    fn reviewed_runtime_receipt_must_match_registry_pin() {
        assert_eq!(
            reviewed_case(None, None, Some(ContentIdentity::from_digest([0x53; 32]))).err(),
            Some("source-review-drift")
        );
    }

    // Pins the observed-code and review-decision digest bindings independently.
    #[test]
    fn reviewed_code_and_decision_digest_must_match() {
        assert_eq!(
            reviewed_case(Some(&"00".repeat(32)), None, None).err(),
            Some("source-review-drift")
        );
        assert_eq!(
            reviewed_case(None, Some(&"00".repeat(32)), None).err(),
            Some("source-review-drift")
        );
    }
}
