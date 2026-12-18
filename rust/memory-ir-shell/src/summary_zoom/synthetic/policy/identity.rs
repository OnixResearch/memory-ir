//! Build-time source identity for the five separately installed physical CLIs.

const BINARIES: [&str; 5] = [
    "summary-zoom-synthetic",
    "summary-zoom-final",
    "summary-zoom-source-certificate",
    "summary-zoom-final-evaluate",
    "summary-zoom-effect-extract",
];

/// Source-bound compile inputs for the model-free CLI identity request.
pub struct BuildSource<'a> {
    /// Build-time crate directory, required to reside in the pinned source gate.
    pub compile_dir: &'a str,
    /// Exact build-time source commit OID; missing for an unbound binary.
    pub commit: Option<&'a str>,
    /// Exact build-time source tree OID; missing for an unbound binary.
    pub tree: Option<&'a str>,
}

#[derive(serde::Serialize)]
struct SourceRecord<'a> {
    schema: &'static str,
    binary: &'a str,
    source_root: &'static str,
    source_commit: &'a str,
    source_tree_oid: &'a str,
}

fn is_valid_oid(oid: &str) -> bool {
    oid.len() == 40
        // The all-zero object is the absent identity, never a commit or tree.
        && oid.bytes().any(|byte| byte != b'0')
        && oid
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

/// Encode the exact descriptor after a caller has established its own typed CLI authority.
/// This function does not parse arguments or inspect ambient process state.
pub fn encode_source_descriptor(
    binary: &'static str,
    source: BuildSource<'_>,
) -> Result<String, &'static str> {
    let commit = source.commit.ok_or("build-time H/tree missing")?;
    let tree = source.tree.ok_or("build-time H/tree missing")?;
    if !BINARIES.contains(&binary)
        || source.compile_dir.strip_prefix(super::SOURCE_GATE) != Some("/rust/memory-ir-shell")
    {
        return Err("CLI was not built from the exact source gate with an H/tree identity");
    }
    if !is_valid_oid(commit) || !is_valid_oid(tree) {
        return Err("CLI was not built from the exact source gate with an H/tree identity");
    }
    serde_json::to_string(&SourceRecord {
        schema: "neural-stream.summary-zoom-cli-source.v1",
        binary,
        source_root: super::SOURCE_GATE,
        source_commit: commit,
        source_tree_oid: tree,
    })
    .map_err(|_| "CLI source identity encoding failed")
}

#[cfg(test)]
mod tests {
    const H: &str = "0123456789abcdef0123456789abcdef01234567";
    const TREE: &str = "abcdef0123456789abcdef0123456789abcdef01";
    const COMPILE_DIR: &str = concat!(
        "<home>/scratch/ns-summary-zoom-d-source-20261008/gate-D-v2-final",
        "/rust/memory-ir-shell"
    );

    fn bound_source() -> super::BuildSource<'static> {
        super::BuildSource {
            compile_dir: COMPILE_DIR,
            commit: Some(H),
            tree: Some(TREE),
        }
    }

    #[test]
    fn descriptor_encodes_only_bound_public_source_fields() {
        let json =
            super::encode_source_descriptor("summary-zoom-effect-extract", bound_source()).unwrap();
        let record: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            record,
            serde_json::json!({
                "schema": "neural-stream.summary-zoom-cli-source.v1",
                "binary": "summary-zoom-effect-extract",
                "source_root": super::super::SOURCE_GATE,
                "source_commit": H,
                "source_tree_oid": TREE,
            })
        );
    }

    // The all-zero object is the absent identity: no commit or tree has it.
    #[test]
    fn an_absent_object_id_is_not_a_source_identity() {
        assert!(!super::is_valid_oid(&"0".repeat(40)));
        assert!(super::is_valid_oid(&format!("{}1", "0".repeat(39))));
    }

    #[test]
    fn descriptor_refuses_unbound_or_spoofed_sources() {
        assert!(
            super::encode_source_descriptor(
                "summary-zoom-final",
                super::BuildSource {
                    commit: None,
                    ..bound_source()
                }
            )
            .is_err()
        );
        assert!(
            super::encode_source_descriptor(
                "summary-zoom-final",
                super::BuildSource {
                    tree: None,
                    ..bound_source()
                }
            )
            .is_err()
        );
        for compile_dir in [
            "<home>/scratch/ns-summary-zoom-d-source-20261008/source/rust/memory-ir-shell",
            "<home>/scratch/ns-summary-zoom-d-source-20261008/gate-D-v2-final/rust/memory-ir-shell-copy",
        ] {
            assert!(
                super::encode_source_descriptor(
                    "summary-zoom-final",
                    super::BuildSource {
                        compile_dir,
                        ..bound_source()
                    }
                )
                .is_err()
            );
        }
        for commit in [
            "0123456789abcdef0123456789abcdef0123456",
            "0123456789abcdef0123456789abcdef0123456G",
            "0123456789abcdef0123456789abcdef0123456A",
        ] {
            assert!(
                super::encode_source_descriptor(
                    "summary-zoom-final",
                    super::BuildSource {
                        commit: Some(commit),
                        ..bound_source()
                    }
                )
                .is_err()
            );
        }
        assert!(
            super::encode_source_descriptor(
                "summary-zoom-final",
                super::BuildSource {
                    tree: Some("bad"),
                    ..bound_source()
                }
            )
            .is_err()
        );
        assert!(
            super::encode_source_descriptor("unrecognized-summary-zoom-binary", bound_source())
                .is_err()
        );
    }
}
