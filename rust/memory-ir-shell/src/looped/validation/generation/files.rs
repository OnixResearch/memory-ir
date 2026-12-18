//! Check the exact ten-file source listing and every retained byte receipt.

pub(super) const FILES: [(&str, &str); 10] = [
    (".gitattributes", "gitattributes.txt"),
    ("README.md", "README.md"),
    ("config.json", "config.json"),
    ("configuration_ouro.py", "configuration_ouro.py.txt"),
    ("merges.txt", "merges.txt"),
    ("modeling_ouro.py", "modeling_ouro.py.txt"),
    ("special_tokens_map.json", "special_tokens_map.json"),
    ("tokenizer.json", "tokenizer.json"),
    ("tokenizer_config.json", "tokenizer_config.json"),
    ("vocab.json", "vocab.json"),
];

struct FileReceipt<'a> {
    file: &'a serde_json::Value,
    sibling: &'a serde_json::Value,
    raw: &'a [u8],
    name: &'a str,
    stored: &'a str,
    relative: &'a str,
}

pub(super) fn checked(
    paths: &super::SourcePaths<'_>,
    entry: &serde_json::Value,
) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, &'static str> {
    let files = entry["files"].as_array().ok_or("source-files-drift")?;
    if files.len() != FILES.len()
        || blake3::hash(&super::fixture_json(files)?).to_hex().as_str()
            != entry["files_blake3"].as_str().ok_or("source-files-drift")?
    {
        return Err("source-files-drift");
    }
    let relative = format!("external/{}", paths.repository);
    let listing_raw = std::fs::read(paths.root.join(&relative).join("REVISION_LISTING.json"))
        .map_err(|_| "source-files-drift")?;
    let listing: serde_json::Value =
        serde_json::from_slice(&listing_raw).map_err(|_| "source-files-drift")?;
    let siblings = listing["siblings"].as_array().ok_or("source-files-drift")?;
    if !listing_matches(&listing, entry, paths, &relative, &listing_raw) {
        return Err("source-files-drift");
    }
    for (file, &(name, stored)) in files.iter().zip(&FILES) {
        let raw = std::fs::read(paths.root.join(&relative).join(stored))
            .map_err(|_| "source-files-drift")?;
        let sibling = siblings
            .iter()
            .find(|item| item["name"] == name)
            .ok_or("source-files-drift")?;
        if !matches_receipt(&FileReceipt {
            file,
            sibling,
            raw: &raw,
            name,
            stored,
            relative: &relative,
        }) {
            return Err("source-files-drift");
        }
    }
    debug_assert_eq!(files.len(), FILES.len());
    debug_assert!(siblings.len() >= FILES.len());
    super::super::parse::identity(entry["files_blake3"].as_str().ok_or("source-files-drift")?)
        .map_err(|_| "source-files-drift")
}

fn listing_matches(
    listing: &serde_json::Value,
    entry: &serde_json::Value,
    paths: &super::SourcePaths<'_>,
    relative: &str,
    raw: &[u8],
) -> bool {
    if listing["id"] != paths.repository
        || listing["sha"] != paths.revision
        || listing["license"] != "apache-2.0"
    {
        return false;
    }
    let is_listing_bound = entry["listing_blake3"] == blake3::hash(raw).to_hex().as_str()
        && entry["listing_path"]
            == format!("research/current/looped_model_adapter/{relative}/REVISION_LISTING.json");
    if is_listing_bound {
        debug_assert_eq!(listing["id"], paths.repository);
        debug_assert_eq!(listing["sha"], paths.revision);
    }
    is_listing_bound
}

fn matches_receipt(receipt: &FileReceipt<'_>) -> bool {
    if receipt.file["name"] != receipt.name
        || receipt.file["path"]
            != format!(
                "research/current/looped_model_adapter/{}/{}",
                receipt.relative, receipt.stored
            )
        || receipt.file["bytes"].as_u64() != Some(receipt.raw.len() as u64)
    {
        return false;
    }
    if receipt.sibling["size"] != receipt.file["bytes"]
        || receipt.sibling["blob_id"] != receipt.file["git_blob_sha1"]
        || receipt.sibling["lfs_sha256"] != serde_json::Value::Null
    {
        return false;
    }
    let has_matching_digests = receipt.file["sha256"] == super::sha256(receipt.raw)
        && receipt.file["blake3"] == blake3::hash(receipt.raw).to_hex().as_str();
    if has_matching_digests {
        debug_assert_eq!(receipt.file["name"], receipt.name);
        debug_assert_eq!(receipt.sibling["blob_id"], receipt.file["git_blob_sha1"]);
    }
    has_matching_digests
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_TEMP: AtomicUsize = AtomicUsize::new(0);

    struct TempDir(std::path::PathBuf);

    impl TempDir {
        fn new() -> Self {
            let serial = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "memory-ir-looped-files-{}-{serial}",
                std::process::id()
            ));
            std::fs::create_dir_all(&path).expect("create isolated temporary directory");
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn checked_fixture() -> (TempDir, serde_json::Value) {
        let temp = TempDir::new();
        let repository = "fixture/repository";
        let revision = "0123456789012345678901234567890123456789";
        let relative = format!("external/{repository}");
        let source_dir = temp.0.join(&relative);
        std::fs::create_dir_all(&source_dir).expect("create source fixture directory");
        let mut files = Vec::new();
        let mut siblings = Vec::new();
        for (index, &(name, stored)) in super::FILES.iter().enumerate() {
            let raw = format!("retained source bytes {index}").into_bytes();
            std::fs::write(source_dir.join(stored), &raw).expect("write retained source bytes");
            let blob_id = format!("blob-{index}");
            files.push(serde_json::json!({
                "name": name,
                "path": format!(
                    "research/current/looped_model_adapter/{relative}/{stored}"
                ),
                "bytes": raw.len(),
                "git_blob_sha1": blob_id,
                "sha256": super::super::sha256(&raw),
                "blake3": blake3::hash(&raw).to_hex().as_str()
            }));
            siblings.push(serde_json::json!({
                "name": name,
                "size": raw.len(),
                "blob_id": blob_id,
                "lfs_sha256": serde_json::Value::Null
            }));
        }
        let listing = serde_json::json!({
            "id": repository,
            "sha": revision,
            "license": "apache-2.0",
            "siblings": siblings
        });
        let listing_raw = serde_json::to_vec(&listing).expect("encode source listing");
        std::fs::write(source_dir.join("REVISION_LISTING.json"), &listing_raw)
            .expect("write source listing");
        let files_blake3 = blake3::hash(
            &super::super::fixture_json(&files).expect("encode source file inventory"),
        )
        .to_hex()
        .to_string();
        let entry = serde_json::json!({
            "files": files,
            "files_blake3": files_blake3,
            "listing_blake3": blake3::hash(&listing_raw).to_hex().as_str(),
            "listing_path": format!(
                "research/current/looped_model_adapter/{relative}/REVISION_LISTING.json"
            )
        });
        (temp, entry)
    }

    fn listing_case() -> (serde_json::Value, serde_json::Value, Vec<u8>) {
        let listing = serde_json::json!({
            "id": "fixture/repository",
            "sha": "0123456789012345678901234567890123456789",
            "license": "apache-2.0"
        });
        let raw = serde_json::to_vec(&listing).expect("encode listing");
        let entry = serde_json::json!({
            "listing_blake3": blake3::hash(&raw).to_hex().as_str(),
            "listing_path": "research/current/looped_model_adapter/external/fixture/repository/REVISION_LISTING.json"
        });
        (listing, entry, raw)
    }

    fn file_receipt() -> (serde_json::Value, serde_json::Value, Vec<u8>) {
        let name = super::FILES[0].0;
        let stored = super::FILES[0].1;
        let relative = "external/fixture/repository";
        let raw = b"retained fixture bytes".to_vec();
        let blob_id = "bound-blob-id";
        let file = serde_json::json!({
            "name": name,
            "path": format!(
                "research/current/looped_model_adapter/{relative}/{stored}"
            ),
            "bytes": raw.len(),
            "git_blob_sha1": blob_id,
            "sha256": super::super::sha256(&raw),
            "blake3": blake3::hash(&raw).to_hex().as_str()
        });
        let sibling = serde_json::json!({
            "size": raw.len(),
            "blob_id": blob_id,
            "lfs_sha256": serde_json::Value::Null
        });
        (file, sibling, raw)
    }

    fn matches(file: &serde_json::Value, sibling: &serde_json::Value, raw: &[u8]) -> bool {
        super::matches_receipt(&FileReceipt {
            file,
            sibling,
            raw,
            name: super::FILES[0].0,
            stored: super::FILES[0].1,
            relative: "external/fixture/repository",
        })
    }

    // This pins the exact ten-file inventory and its independently bound digest.
    #[test]
    fn source_inventory_requires_exact_cardinality_and_digest() {
        let (temp, mut entry) = checked_fixture();
        entry["files"].as_array_mut().expect("files array").pop();
        entry["files_blake3"] = serde_json::json!(
            blake3::hash(
                &super::super::fixture_json(&entry["files"]).expect("encode shortened inventory")
            )
            .to_hex()
            .to_string()
        );
        let paths = super::super::SourcePaths {
            root: &temp.0,
            repository: "fixture/repository",
            revision: "0123456789012345678901234567890123456789",
        };
        assert_eq!(checked(&paths, &entry), Err("source-files-drift"));

        let (temp, mut entry) = checked_fixture();
        entry["files"][0]["name"] = serde_json::json!("wrong-name");
        entry["files_blake3"] = serde_json::json!(
            blake3::hash(
                &super::super::fixture_json(&entry["files"]).expect("encode changed inventory")
            )
            .to_hex()
            .to_string()
        );
        let paths = super::super::SourcePaths {
            root: &temp.0,
            repository: "fixture/repository",
            revision: "0123456789012345678901234567890123456789",
        };
        assert_eq!(checked(&paths, &entry), Err("source-files-drift"));

        let (temp, mut entry) = checked_fixture();
        entry["files_blake3"] = serde_json::json!("00".repeat(32));
        let paths = super::super::SourcePaths {
            root: &temp.0,
            repository: "fixture/repository",
            revision: "0123456789012345678901234567890123456789",
        };
        assert_eq!(checked(&paths, &entry), Err("source-files-drift"));
    }

    // This pins all listing identities, metadata, and byte bindings independently.
    #[test]
    fn revision_listing_requires_repository_revision_license_and_receipts() {
        let (listing, entry, raw) = listing_case();
        let paths = super::super::SourcePaths {
            root: std::path::Path::new("unused"),
            repository: "fixture/repository",
            revision: "0123456789012345678901234567890123456789",
        };
        for (field, wrong) in [
            ("id", serde_json::json!("other/repository")),
            ("sha", serde_json::json!("other-revision")),
            ("license", serde_json::json!("mit")),
        ] {
            let mut changed = listing.clone();
            changed[field] = wrong;
            assert!(!listing_matches(
                &changed,
                &entry,
                &paths,
                "external/fixture/repository",
                &raw
            ));
        }

        for (field, wrong) in [
            ("listing_blake3", serde_json::json!("00".repeat(32))),
            ("listing_path", serde_json::json!("wrong/path")),
        ] {
            let mut changed = entry.clone();
            changed[field] = wrong;
            assert!(!listing_matches(
                &listing,
                &changed,
                &paths,
                "external/fixture/repository",
                &raw
            ));
        }
    }

    // This pins file and sibling receipt metadata before their content digests are accepted.
    #[test]
    fn retained_file_receipts_bind_name_path_length_and_sibling_fields() {
        let (file, sibling, raw) = file_receipt();
        let mut changed = file.clone();
        changed["name"] = serde_json::json!("other.txt");
        assert!(!matches(&changed, &sibling, &raw));

        let mut changed = file.clone();
        changed["path"] = serde_json::json!("wrong/path");
        assert!(!matches(&changed, &sibling, &raw));

        let mut changed = file.clone();
        changed["bytes"] = serde_json::json!(raw.len() + 1);
        let mut matching_sibling = sibling.clone();
        matching_sibling["size"] = serde_json::json!(raw.len() + 1);
        assert!(!matches(&changed, &matching_sibling, &raw));

        let mut changed = sibling.clone();
        changed["size"] = serde_json::json!(raw.len() + 1);
        assert!(!matches(&file, &changed, &raw));

        let mut changed = sibling.clone();
        changed["blob_id"] = serde_json::json!("other-blob");
        assert!(!matches(&file, &changed, &raw));

        let mut changed = sibling.clone();
        changed["lfs_sha256"] = serde_json::json!("unbound");
        assert!(!matches(&file, &changed, &raw));
    }

    // This pins both independently computed digests over retained source bytes.
    #[test]
    fn retained_file_receipts_bind_sha256_and_blake3() {
        let (file, sibling, raw) = file_receipt();
        let mut changed = file.clone();
        changed["sha256"] = serde_json::json!("00".repeat(32));
        assert!(!matches(&changed, &sibling, &raw));

        let mut changed = file;
        changed["blake3"] = serde_json::json!("00".repeat(32));
        assert!(!matches(&changed, &sibling, &raw));
    }
}
