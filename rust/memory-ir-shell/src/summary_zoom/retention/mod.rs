//! Restricted, source-bound derivative inventory before retention planning.
//!
//! This binds the accepted retention request to independently observed graph
//! and canonical manifests. It performs no deletion or read-policy decision:
//! the accepted retention core and shell still own those operations.

/// Actual canonical manifest bytes observed in authorized storage, not an
/// identity claimed by model output or a prospective purge plan.
pub struct ManifestObservation<'a> {
    /// Stored summary artifact.
    pub artifact: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Exact stored summary payload identity.
    pub content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Independently observed manifest bytes.
    pub bytes: &'a [u8],
}

/// Fail closed if a known source, summary payload, manifest, or cached
/// projection lacks a complete lineage and physical-copy inventory.
#[derive(Debug)]
pub enum Error {
    /// Graph, canonical manifest, or supplied artifact binding is incomplete.
    Unavailable,
}

pub(super) fn require_dependents(
    graph: &neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot,
    closure: &neural_stream_memory_ir_planner_core::InvalidationPlan,
    request: &mut neural_stream_memory_ir_core::retention::Request,
) -> Result<(), Error> {
    if request.scope != neural_stream_memory_ir_core::retention::Scope::Whole {
        return Ok(());
    }
    let derived: Vec<_> = closure
        .steps
        .iter()
        .filter_map(|step| {
            graph.versions.iter().find(|version| {
                version.artifact == step.artifact_id
                    && version.kind
                        != neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Source
            })
        })
        .collect();
    if request.dependents.len() != derived.len()
        || derived.iter().any(|version| {
            request
                .dependents
                .iter()
                .filter(|dependent| {
                    dependent.artifact_id == version.artifact
                        && (dependent.kind
                            == if version.kind
                                == neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Cache
                            {
                                neural_stream_memory_ir_contracts_core::ArtifactKind::ActivationImage
                            } else {
                                neural_stream_memory_ir_contracts_core::ArtifactKind::Claim
                            })
                })
                .count()
                != 1
        })
    {
        return Err(Error::Unavailable);
    }
    if request.dependents.iter().any(|dependent| {
        dependent.state != neural_stream_memory_ir_core::retention::DependentState::Invalidated
    }) {
        request.inventory_complete = false;
    }
    debug_assert_eq!(derived.len(), request.dependents.len());
    Ok(())
}

fn verified_manifest(
    graph: &neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot,
    observed: &ManifestObservation<'_>,
) -> Result<neural_stream_memory_ir_core::summary_zoom::invalidation::retention::Manifest, Error> {
    let identity = super::lineage::codec::digest(observed.bytes);
    let candidate = super::lineage::codec::decode_manifest(observed.bytes, observed.content)
        .map_err(|_| Error::Unavailable)?;
    neural_stream_memory_ir_core::summary_zoom::validate_structure(&candidate)
        .map_err(|_| Error::Unavailable)?;
    let witness = graph
        .witnesses
        .iter()
        .find(|witness| witness.dependent == *observed.artifact)
        .ok_or(Error::Unavailable)?;
    if candidate.leaves.len() != witness.children.len()
        || candidate.manifest != identity
        || candidate.content != observed.content
    {
        return Err(Error::Unavailable);
    }
    if candidate.leaves.iter().zip(&witness.children).any(|(leaf, child)| {
            !graph.versions.iter().any(|version| {
                version.artifact == *child
                    && version.content == leaf.source
                    && version.kind
                        == neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Source
            })
        })
    {
        return Err(Error::Unavailable);
    }
    debug_assert_eq!(candidate.leaves.len(), witness.children.len());
    debug_assert_eq!(candidate.manifest, identity);
    Ok(
        neural_stream_memory_ir_core::summary_zoom::invalidation::retention::Manifest {
            artifact: (*observed.artifact).clone(),
            content: observed.content,
            manifest: identity,
        },
    )
}

/// Rebuild required byte identities from the complete graph at this explicit
/// read epoch, rather than trusting the caller's derivative list. The caller's
/// `inventory_complete` must be an independent authoritative observation of
/// all physical locations; neither this graph nor a purge plan proves it.
pub fn prepare<Host: super::invalidation::GraphPort>(
    host: &mut Host,
    read_plan: &neural_stream_memory_ir_query_core::query::Plan,
    source: &neural_stream_memory_ir_core::summary_zoom::invalidation::BoundSource,
    manifests: &[ManifestObservation<'_>],
    mut request: neural_stream_memory_ir_core::retention::Request,
) -> Result<neural_stream_memory_ir_core::retention::Request, Error> {
    if request.content_identity != source.content || request.artifact_id != source.artifact {
        return Err(Error::Unavailable);
    }
    let graph = host.read_graph(read_plan).map_err(|_| Error::Unavailable)?;
    // The closure and required copies below check the graph only against its
    // own epoch; the adapter must also have answered at this read epoch.
    neural_stream_memory_ir_core::summary_zoom::invalidation::validate(&graph, read_plan.epoch)
        .map_err(|_| Error::Unavailable)?;
    let closure = neural_stream_memory_ir_core::summary_zoom::invalidation::affected(
        &graph,
        &source.artifact,
    )
    .map_err(|_| Error::Unavailable)?;
    require_dependents(&graph, &closure, &mut request)?;
    let mut verified = Vec::with_capacity(manifests.len());
    for manifest in manifests {
        verified.push(verified_manifest(&graph, manifest)?);
    }
    request.required_copies =
        neural_stream_memory_ir_core::summary_zoom::invalidation::retention::required_copies(
            &graph, source, &verified,
        )
        .map_err(|_| Error::Unavailable)?;
    debug_assert!(request.required_copies.contains(&source.content));
    debug_assert!(request.required_copies.len() <= graph.versions.len().saturating_mul(2));
    Ok(request)
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn id(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
    }

    fn candidate(
        start_bytes: u64,
        end_bytes: u64,
    ) -> neural_stream_memory_ir_core::summary_zoom::Candidate {
        let child = id(2);
        neural_stream_memory_ir_core::summary_zoom::Candidate {
            epoch: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(id(3)),
            content: id(4),
            manifest: id(5),
            children: vec![child],
            leaves: vec![neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                child,
                source: id(1),
                start_bytes,
                end_bytes,
                chronology: 10,
            }],
            from: 10,
            until: 10,
            compiler_version: id(6),
            compiler_config: id(7),
            policy: id(8),
            authority: id(9),
            tests: vec![id(10)],
            known_loss: String::from("none"),
            uncertainty: String::from("bounded"),
            generation: None,
        }
    }

    fn graph(
        artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
        children: &[&str],
    ) -> neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot {
        let mut versions = Vec::with_capacity(children.len());
        let mut child_artifacts = Vec::with_capacity(children.len());
        for (index, name) in children.iter().enumerate() {
            let child = neural_stream_memory_ir_contracts_core::ArtifactId::parse(*name)
                .expect("child artifact");
            child_artifacts.push(child.clone());
            versions.push(
                neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
                    artifact: child,
                    content: id(u8::try_from(index + 1).expect("content identity")),
                    status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
                    kind: neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Source,
                },
            );
        }
        neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot {
            epoch: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(id(3)),
            versions,
            edges: Vec::new(),
            lineages: Vec::new(),
            witnesses: vec![
                neural_stream_memory_ir_core::summary_zoom::invalidation::Witness {
                    dependent: artifact.clone(),
                    children: child_artifacts,
                },
            ],
            generated_lineages: Vec::new(),
            generated_witnesses: Vec::new(),
        }
    }

    // A decoded manifest cannot omit any child witnessed by the graph.
    #[test]
    fn verified_manifest_rejects_a_leaf_count_mismatch() {
        let artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse("summary-a")
            .expect("summary artifact");
        let candidate = candidate(0, 1);
        let bytes = super::super::lineage::codec::canonical_manifest(&candidate)
            .expect("canonical manifest");
        let observation = ManifestObservation {
            artifact: &artifact,
            content: id(4),
            bytes: &bytes,
        };
        let matching_graph = graph(&artifact, &["source-a"]);
        assert!(verified_manifest(&matching_graph, &observation).is_ok());
        let graph = graph(&artifact, &["source-a", "source-b"]);
        assert!(matches!(
            verified_manifest(&graph, &observation),
            Err(Error::Unavailable)
        ));
    }

    // A canonical encoding with malformed source bounds is still rejected.
    #[test]
    fn verified_manifest_rejects_invalid_candidate_structure() {
        let artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse("summary-a")
            .expect("summary artifact");
        let candidate = candidate(0, 0);
        let bytes = super::super::lineage::codec::canonical_manifest(&candidate)
            .expect("canonical invalid fixture bytes");
        let graph = graph(&artifact, &["source-a"]);
        let observation = ManifestObservation {
            artifact: &artifact,
            content: id(4),
            bytes: &bytes,
        };
        assert!(matches!(
            verified_manifest(&graph, &observation),
            Err(Error::Unavailable)
        ));
    }

    // Every witnessed source child must match the manifest's immutable content identity.
    #[test]
    fn verified_manifest_rejects_a_child_content_mismatch() {
        let artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse("summary-a")
            .expect("summary artifact");
        let mut candidate = candidate(0, 1);
        candidate.leaves[0].source = id(77);
        let bytes = super::super::lineage::codec::canonical_manifest(&candidate)
            .expect("canonical manifest");
        let graph = graph(&artifact, &["source-a"]);
        let observation = ManifestObservation {
            artifact: &artifact,
            content: id(4),
            bytes: &bytes,
        };
        assert!(matches!(
            verified_manifest(&graph, &observation),
            Err(Error::Unavailable)
        ));
    }
}
