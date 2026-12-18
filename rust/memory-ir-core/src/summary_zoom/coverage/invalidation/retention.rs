//! Exact source-to-summary and cache copy inventory for retention decisions.
//!
//! The graph and manifest identities are independent observations supplied by
//! the application. This function does not decide deletion, read permission,
//! legal holds, or whether a location operation actually succeeded.

/// Independently observed canonical manifest of one derived summary.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Manifest {
    /// Candidate artifact whose separate canonical manifest contains source
    /// lineage and, for generated candidates, rendered source input bytes.
    pub artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Candidate payload identity witnessed by the repository graph.
    pub content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Identity of the manifest's actual canonical bytes.
    pub manifest: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

fn candidate_manifest(
    version: &super::Version,
    manifests: &[Manifest],
) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, super::Error> {
    let mut matches = manifests
        .iter()
        .filter(|manifest| manifest.artifact == version.artifact);
    let manifest = matches.next().ok_or(super::Error::Graph)?;
    if matches.next().is_some()
        || manifest.content != version.content
        || manifest.manifest.digest_bytes() == [0; 32]
    {
        return Err(super::Error::Graph);
    }
    Ok(manifest.manifest)
}

/// Return every byte-bearing source, candidate payload, canonical manifest,
/// and cached projection in the precise dependent closure. Unrelated siblings
/// are not required copies. The caller must independently enumerate every
/// physical location of these identities before claiming deletion complete.
pub fn required_copies(
    snapshot: &super::Snapshot,
    source: &super::BoundSource,
    manifests: &[Manifest],
) -> Result<alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>, super::Error>
{
    super::validate(snapshot, snapshot.epoch)?;
    let root = snapshot
        .versions
        .iter()
        .find(|version| version.artifact == source.artifact)
        .ok_or(super::Error::Graph)?;
    if root.kind != super::VersionKind::Source || root.content != source.content {
        return Err(super::Error::Graph);
    }
    let closure = super::affected(snapshot, &source.artifact)?;
    let mut required =
        alloc::vec::Vec::with_capacity(closure.steps.len().saturating_mul(2).saturating_add(1));
    required.push(source.content);
    let candidate_count = closure
        .steps
        .iter()
        .filter(|step| {
            snapshot.versions.iter().any(|version| {
                version.artifact == step.artifact_id
                    && version.kind == super::VersionKind::Candidate
            })
        })
        .count();
    if manifests.len() != candidate_count {
        return Err(super::Error::Graph);
    }
    for step in &closure.steps {
        let version = snapshot
            .versions
            .iter()
            .find(|version| version.artifact == step.artifact_id)
            .ok_or(super::Error::Graph)?;
        if version.kind == super::VersionKind::Source {
            continue;
        }
        if !required.contains(&version.content) {
            required.push(version.content);
        }
        if version.kind == super::VersionKind::Candidate {
            let manifest = candidate_manifest(version, manifests)?;
            if !required.contains(&manifest) {
                required.push(manifest);
            }
        }
    }
    if manifests.iter().any(|manifest| {
        !closure
            .steps
            .iter()
            .any(|step| step.artifact_id == manifest.artifact)
    }) {
        return Err(super::Error::Graph);
    }
    debug_assert!(required.contains(&source.content));
    debug_assert!(required.len() <= closure.steps.len().saturating_mul(2).saturating_add(1));
    Ok(required)
}
