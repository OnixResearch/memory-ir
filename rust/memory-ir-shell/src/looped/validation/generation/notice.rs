//! Verify the retained license and the operator's scoped notice decision.

pub(super) fn checked(
    paths: &super::SourcePaths<'_>,
    manifest: &serde_json::Value,
) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, &'static str> {
    let raw = std::fs::read(paths.root.join("notices/NOTICE_DECISION.json"))
        .map_err(|_| "source-notice-drift")?;
    let notice: serde_json::Value =
        serde_json::from_slice(&raw).map_err(|_| "source-notice-drift")?;
    let raw_license = std::fs::read(paths.root.join("notices/LICENSE-Apache-2.0.txt"))
        .map_err(|_| "source-notice-drift")?;
    checked_scope(&notice["scope"], paths)?;
    let receipt = &manifest["notice_decision"];
    let digest = blake3::hash(&raw);
    checked_decision(&notice, receipt, &digest)?;
    checked_license(&notice, receipt, &raw_license)?;
    Ok(neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(*digest.as_bytes()))
}

fn checked_decision(
    notice: &serde_json::Value,
    receipt: &serde_json::Value,
    digest: &blake3::Hash,
) -> Result<(), &'static str> {
    let decision = notice["decision"].as_str().ok_or("source-notice-drift")?;
    let is_decision_bound = notice["schema"] == "neural-stream.looped-model-notice-decision.v1"
        && decision == "accepted"
        && notice["decided_by"] == "operator"
        && receipt["decision_blake3"] == digest.to_hex().as_str();
    is_decision_bound.then_some(()).ok_or("source-notice-drift")
}

fn checked_license(
    notice: &serde_json::Value,
    receipt: &serde_json::Value,
    raw_license: &[u8],
) -> Result<(), &'static str> {
    let license = notice["license"].as_str().ok_or("source-notice-drift")?;
    if license != "Apache-2.0" || receipt["license"] != "Apache-2.0" {
        return Err("source-notice-drift");
    }
    if receipt["license_text_blake3"] != blake3::hash(raw_license).to_hex().as_str()
        || notice["retained_license"]["sha256"] != super::sha256(raw_license)
    {
        return Err("source-notice-drift");
    }
    if notice["retained_license"]["path"]
        != "research/current/looped_model_adapter/notices/LICENSE-Apache-2.0.txt"
    {
        return Err("source-notice-drift");
    }
    Ok(())
}

fn checked_scope(
    scope: &serde_json::Value,
    paths: &super::SourcePaths<'_>,
) -> Result<(), &'static str> {
    let scope = scope.as_array().ok_or("source-notice-drift")?;
    if scope.len() != crate::looped::fixture::sample::PILOT.len() {
        return Err("source-notice-drift");
    }
    if !crate::looped::fixture::sample::PILOT
        .iter()
        .all(|&(_, repo, revision)| {
            scope
                .iter()
                .filter(|item| item["repository"] == repo && item["revision"] == revision)
                .count()
                == 1
        })
    {
        return Err("source-notice-drift");
    }
    if !scope
        .iter()
        .any(|item| item["repository"] == paths.repository && item["revision"] == paths.revision)
    {
        return Err("source-notice-drift");
    }
    debug_assert_eq!(scope.len(), crate::looped::fixture::sample::PILOT.len());
    debug_assert!(scope.iter().any(|item| {
        item["repository"] == paths.repository && item["revision"] == paths.revision
    }));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_TEMP: AtomicUsize = AtomicUsize::new(0);
    const LICENSE: &[u8] = b"retained Apache license fixture\n";

    struct TempDir(std::path::PathBuf);

    impl TempDir {
        fn new() -> Self {
            let serial = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "memory-ir-looped-notice-{}-{serial}",
                std::process::id()
            ));
            std::fs::create_dir_all(path.join("notices"))
                .expect("create isolated notice fixture directory");
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn valid_scope() -> serde_json::Value {
        serde_json::Value::Array(
            crate::looped::fixture::sample::PILOT
                .iter()
                .map(|&(_, repository, revision)| {
                    serde_json::json!({"repository": repository, "revision": revision})
                })
                .collect(),
        )
    }

    fn valid_notice() -> serde_json::Value {
        serde_json::json!({
            "schema": "neural-stream.looped-model-notice-decision.v1",
            "decision": "accepted",
            "decided_by": "operator",
            "scope": valid_scope(),
            "license": "Apache-2.0",
            "retained_license": {
                "path": "research/current/looped_model_adapter/notices/LICENSE-Apache-2.0.txt",
                "sha256": super::super::sha256(LICENSE)
            }
        })
    }

    fn checked_case(notice: &serde_json::Value) -> (TempDir, serde_json::Value) {
        let temp = TempDir::new();
        let raw = serde_json::to_vec(notice).expect("encode notice decision");
        std::fs::write(temp.0.join("notices/NOTICE_DECISION.json"), &raw)
            .expect("write notice decision");
        std::fs::write(temp.0.join("notices/LICENSE-Apache-2.0.txt"), LICENSE)
            .expect("write retained license");
        let manifest = serde_json::json!({
            "notice_decision": {
                "decision_blake3": blake3::hash(&raw).to_hex().as_str(),
                "license": "Apache-2.0",
                "license_text_blake3": blake3::hash(LICENSE).to_hex().as_str()
            }
        });
        (temp, manifest)
    }

    fn decision_values() -> (serde_json::Value, serde_json::Value, blake3::Hash) {
        let digest = blake3::hash(b"notice decision bytes");
        let notice = serde_json::json!({
            "schema": "neural-stream.looped-model-notice-decision.v1",
            "decision": "accepted",
            "decided_by": "operator"
        });
        let receipt = serde_json::json!({
            "decision_blake3": digest.to_hex().as_str()
        });
        (notice, receipt, digest)
    }

    fn license_values() -> (serde_json::Value, serde_json::Value) {
        (
            serde_json::json!({
                "license": "Apache-2.0",
                "retained_license": {
                    "path": "research/current/looped_model_adapter/notices/LICENSE-Apache-2.0.txt",
                    "sha256": super::super::sha256(LICENSE)
                }
            }),
            serde_json::json!({
                "license": "Apache-2.0",
                "license_text_blake3": blake3::hash(LICENSE).to_hex().as_str()
            }),
        )
    }

    fn paths<'a>(repository: &'a str, revision: &'a str) -> super::super::SourcePaths<'a> {
        super::super::SourcePaths {
            root: std::path::Path::new("unused"),
            repository,
            revision,
        }
    }

    fn paths_under<'a>(
        root: &'a std::path::Path,
        repository: &'a str,
        revision: &'a str,
    ) -> super::super::SourcePaths<'a> {
        super::super::SourcePaths {
            root,
            repository,
            revision,
        }
    }

    // This pins propagation of scope, operator-decision, and license receipt failures.
    #[test]
    fn notice_checked_propagates_each_rejected_receipt() {
        let mut notice = valid_notice();
        notice["scope"] = serde_json::json!([]);
        let (temp, manifest) = checked_case(&notice);
        let path = paths_under(
            &temp.0,
            crate::looped::fixture::sample::PILOT[0].1,
            crate::looped::fixture::sample::PILOT[0].2,
        );
        assert_eq!(checked(&path, &manifest), Err("source-notice-drift"));

        let mut notice = valid_notice();
        notice["schema"] = serde_json::json!("wrong-schema");
        let (temp, manifest) = checked_case(&notice);
        let path = paths_under(
            &temp.0,
            crate::looped::fixture::sample::PILOT[0].1,
            crate::looped::fixture::sample::PILOT[0].2,
        );
        assert_eq!(checked(&path, &manifest), Err("source-notice-drift"));

        let notice = valid_notice();
        let (temp, mut manifest) = checked_case(&notice);
        manifest["notice_decision"]["license"] = serde_json::json!("MIT");
        let path = paths_under(
            &temp.0,
            crate::looped::fixture::sample::PILOT[0].1,
            crate::looped::fixture::sample::PILOT[0].2,
        );
        assert_eq!(checked(&path, &manifest), Err("source-notice-drift"));
    }

    // This pins every operator decision field and its byte-bound receipt.
    #[test]
    fn notice_decision_requires_schema_acceptance_operator_and_digest() {
        let (mut notice, receipt, digest) = decision_values();
        notice["schema"] = serde_json::json!("wrong-schema");
        assert_eq!(
            checked_decision(&notice, &receipt, &digest),
            Err("source-notice-drift")
        );

        let (mut notice, receipt, digest) = decision_values();
        notice["decision"] = serde_json::json!("rejected");
        assert_eq!(
            checked_decision(&notice, &receipt, &digest),
            Err("source-notice-drift")
        );

        let (mut notice, receipt, digest) = decision_values();
        notice["decided_by"] = serde_json::json!("model");
        assert_eq!(
            checked_decision(&notice, &receipt, &digest),
            Err("source-notice-drift")
        );

        let (notice, mut receipt, digest) = decision_values();
        receipt["decision_blake3"] = serde_json::json!("00".repeat(32));
        assert_eq!(
            checked_decision(&notice, &receipt, &digest),
            Err("source-notice-drift")
        );
    }

    // This pins the license identity, both byte digests, and the retained path.
    #[test]
    fn retained_license_requires_exact_identity_digests_and_path() {
        let (mut notice, receipt) = license_values();
        notice["license"] = serde_json::json!("MIT");
        assert_eq!(
            checked_license(&notice, &receipt, LICENSE),
            Err("source-notice-drift")
        );

        let (notice, mut receipt) = license_values();
        receipt["license"] = serde_json::json!("MIT");
        assert_eq!(
            checked_license(&notice, &receipt, LICENSE),
            Err("source-notice-drift")
        );

        let (notice, mut receipt) = license_values();
        receipt["license_text_blake3"] = serde_json::json!("00".repeat(32));
        assert_eq!(
            checked_license(&notice, &receipt, LICENSE),
            Err("source-notice-drift")
        );

        let (mut notice, receipt) = license_values();
        notice["retained_license"]["sha256"] = serde_json::json!("00".repeat(32));
        assert_eq!(
            checked_license(&notice, &receipt, LICENSE),
            Err("source-notice-drift")
        );

        let (mut notice, receipt) = license_values();
        notice["retained_license"]["path"] = serde_json::json!("wrong/path");
        assert_eq!(
            checked_license(&notice, &receipt, LICENSE),
            Err("source-notice-drift")
        );
    }

    // This pins one-and-only-one membership for every design-pinned pilot source.
    #[test]
    fn notice_scope_requires_exactly_one_entry_for_each_pilot_source() {
        let empty = serde_json::json!([]);
        let path = paths(
            crate::looped::fixture::sample::PILOT[0].1,
            crate::looped::fixture::sample::PILOT[0].2,
        );
        assert_eq!(checked_scope(&empty, &path), Err("source-notice-drift"));

        let mut scope = valid_scope();
        scope[1] = scope[0].clone();
        assert_eq!(checked_scope(&scope, &path), Err("source-notice-drift"));
    }

    // This pins repository and revision as a joint membership key for every pilot source.
    #[test]
    fn notice_scope_matches_each_pilot_repository_and_revision_pair() {
        let mut wrong_repository = valid_scope();
        wrong_repository[1]["repository"] = serde_json::json!("other/repository");
        let path = paths(
            crate::looped::fixture::sample::PILOT[0].1,
            crate::looped::fixture::sample::PILOT[0].2,
        );
        assert_eq!(
            checked_scope(&wrong_repository, &path),
            Err("source-notice-drift")
        );

        let mut wrong_revision = valid_scope();
        wrong_revision[1]["revision"] = serde_json::json!("other-revision");
        assert_eq!(
            checked_scope(&wrong_revision, &path),
            Err("source-notice-drift")
        );
    }

    // This pins the separate requirement that the checked source occurs in the notice scope.
    #[test]
    fn notice_scope_contains_the_checked_repository_and_revision() {
        let scope = valid_scope();
        let existing_revision = crate::looped::fixture::sample::PILOT[0].2;
        let missing_repository = paths("missing/repository", existing_revision);
        assert_eq!(
            checked_scope(&scope, &missing_repository),
            Err("source-notice-drift")
        );

        let existing_repository = crate::looped::fixture::sample::PILOT[0].1;
        let missing_revision = paths(existing_repository, "missing-revision");
        assert_eq!(
            checked_scope(&scope, &missing_revision),
            Err("source-notice-drift")
        );

        let missing_pair = paths("missing/repository", "missing-revision");
        assert_eq!(
            checked_scope(&scope, &missing_pair),
            Err("source-notice-drift")
        );
    }
}
