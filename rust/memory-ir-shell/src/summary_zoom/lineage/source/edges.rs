//! Exact raw-source and generated-child dependency edges from one canonical manifest.

fn selected_records<'a>(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    records: &'a [neural_stream_memory_ir_query_core::query::Record],
) -> Result<Vec<&'a neural_stream_memory_ir_query_core::query::Record>, super::super::model::Error>
{
    if let Some(generation) = candidate
        .generation
        .as_ref()
        .filter(|generation| !generation.raw_artifacts.is_empty())
    {
        let mut selected = Vec::with_capacity(generation.raw_artifacts.len());
        let mut previous = None;
        for artifact in &generation.raw_artifacts {
            let index = records
                .iter()
                .position(|row| row.artifact_id.as_str() == artifact)
                .ok_or(super::super::model::Error::Binding)?;
            if previous.is_some_and(|before| before >= index) {
                return Err(super::super::model::Error::Binding);
            }
            previous = Some(index);
            selected.push(&records[index]);
        }
        debug_assert_eq!(selected.len(), generation.raw_artifacts.len());
        debug_assert!(selected.len() <= records.len());
        Ok(selected)
    } else {
        Ok(records.iter().collect())
    }
}

fn generated_dependencies(
    record: &neural_stream_memory_ir_core::summary_zoom::generation::Record,
    selected: &[&neural_stream_memory_ir_query_core::query::Record],
    artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
) -> Result<super::GeneratedEdges, super::super::model::Error> {
    let mut children = Vec::with_capacity(record.input_children.len());
    let mut dependencies = Vec::with_capacity(record.input_children.len());
    for input in &record.input_children {
        let child = neural_stream_memory_ir_contracts_core::ArtifactId::parse(input.artifact())
            .map_err(|_| super::super::model::Error::Binding)?;
        if let neural_stream_memory_ir_core::summary_zoom::generation::InputChild::Raw {
            leaf,
            ..
        } = input
        {
            let index = record
                .raw_order
                .get(usize::from(*leaf))
                .map(|index| usize::from(*index))
                .ok_or(super::super::model::Error::Binding)?;
            if selected
                .get(index)
                .is_none_or(|source| source.artifact_id != child)
            {
                return Err(super::super::model::Error::Binding);
            }
        }
        dependencies.push(
            neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
                child: child.clone(),
                dependent: artifact.clone(),
            },
        );
        children.push(child);
    }
    debug_assert_eq!(children.len(), record.input_children.len());
    debug_assert_eq!(dependencies.len(), children.len());
    Ok((
        dependencies,
        neural_stream_memory_ir_core::summary_zoom::invalidation::Witness {
            dependent: artifact.clone(),
            children,
        },
    ))
}

pub(super) fn derive(
    input: super::ManifestInput<'_>,
) -> Result<super::ManifestEdges, super::super::model::Error> {
    let super::ManifestInput {
        manifest,
        manifest_identity,
        content,
        artifact,
        epoch,
        records,
    } = input;
    if super::super::codec::digest(manifest) != manifest_identity {
        return Err(super::super::model::Error::Binding);
    }
    let candidate = super::super::codec::decode_manifest(manifest, content)?;
    neural_stream_memory_ir_core::summary_zoom::validate_structure(&candidate)
        .map_err(super::super::model::Error::Lineage)?;
    if candidate.epoch != epoch || records.is_empty() {
        return Err(super::super::model::Error::Binding);
    }
    let mut artifacts = std::collections::BTreeSet::new();
    if !records
        .iter()
        .all(|record| artifacts.insert(&record.artifact_id))
    {
        return Err(super::super::model::Error::Binding);
    }
    debug_assert_eq!(candidate.epoch, epoch);
    let selected = selected_records(&candidate, records)?;
    if candidate.leaves.len() != selected.len() {
        return Err(super::super::model::Error::Binding);
    }
    let mut edges = Vec::with_capacity(selected.len());
    for (leaf, record) in candidate.leaves.iter().zip(&selected) {
        if leaf.source != record.content_identity || record.valid_time.from != Some(leaf.chronology)
        {
            return Err(super::super::model::Error::Binding);
        }
        edges.push(
            neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
                child: record.artifact_id.clone(),
                dependent: artifact.clone(),
            },
        );
    }
    let generated = candidate
        .generation
        .as_ref()
        .filter(|record| !record.input_children.is_empty())
        .map(|record| generated_dependencies(record, &selected, artifact))
        .transpose()?;
    debug_assert_eq!(edges.len(), selected.len());
    debug_assert_eq!(edges.len(), candidate.leaves.len());
    Ok((edges, generated))
}

#[cfg(test)]
mod tests {
    use super::super::super::test_support as support;
    use super::super::super::test_support::ErrorKind;

    fn derive_candidate(
        candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
        records: &[neural_stream_memory_ir_query_core::query::Record],
    ) -> Result<super::super::ManifestEdges, super::super::super::model::Error> {
        let manifest = super::super::super::codec::canonical_manifest(candidate)?;
        let manifest_identity = super::super::super::codec::digest(&manifest);
        let artifact = support::artifact("candidate-a");
        super::derive(super::super::ManifestInput {
            manifest: &manifest,
            manifest_identity,
            content: candidate.content,
            artifact: &artifact,
            epoch,
            records,
        })
    }

    fn source_fixture() -> (
        neural_stream_memory_ir_core::summary_zoom::Candidate,
        neural_stream_memory_ir_query_core::query::Record,
    ) {
        let source = support::identity(10);
        let leaf = neural_stream_memory_ir_core::summary_zoom::RawLeaf {
            child: support::identity(11),
            source,
            start_bytes: 0,
            end_bytes: 1,
            chronology: 10,
        };
        (
            support::candidate(vec![leaf]),
            support::record("source-a", source, 10),
        )
    }

    // Rule: canonical candidate structure must be validated before deriving edges.
    #[test]
    fn derive_rejects_structurally_inconsistent_manifest() {
        let (mut candidate, record) = source_fixture();
        candidate.children[0] = support::identity(12);
        support::assert_error(
            derive_candidate(&candidate, support::epoch(2), &[record]),
            ErrorKind::Lineage,
        );
    }

    // Rule: source edges can only be derived for the exact canonical epoch.
    #[test]
    fn derive_rejects_wrong_candidate_epoch() {
        let (candidate, record) = source_fixture();
        support::assert_error(
            derive_candidate(&candidate, support::epoch(8), &[record]),
            ErrorKind::Binding,
        );
    }

    // Rule: a nonempty complete authoritative source roster is required.
    #[test]
    fn derive_rejects_empty_authoritative_records() {
        let (candidate, _) = source_fixture();
        support::assert_error(
            derive_candidate(&candidate, support::epoch(2), &[]),
            ErrorKind::Binding,
        );
    }

    // Rule: every source edge binds the exact content identity from its record.
    #[test]
    fn derive_rejects_source_content_mismatch() {
        let (candidate, mut record) = source_fixture();
        record.content_identity = support::identity(12);
        support::assert_error(
            derive_candidate(&candidate, support::epoch(2), &[record]),
            ErrorKind::Binding,
        );
    }

    // Rule: a roster naming one artifact twice is refused in either order,
    // even when each record matches its leaf.
    #[test]
    fn derive_rejects_roster_with_a_repeated_artifact() {
        let first = support::identity(10);
        let second = support::identity(12);
        let candidate = support::candidate(vec![
            neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                child: support::identity(11),
                source: first,
                start_bytes: 0,
                end_bytes: 1,
                chronology: 10,
            },
            neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                child: support::identity(13),
                source: second,
                start_bytes: 0,
                end_bytes: 1,
                chronology: 20,
            },
        ]);
        let distinct = [
            support::record("source-a", first, 10),
            support::record("source-b", second, 20),
        ];
        assert_eq!(
            derive_candidate(&candidate, support::epoch(2), &distinct)
                .map(|(edges, _)| {
                    edges
                        .into_iter()
                        .map(|edge| edge.child.as_str().to_string())
                        .collect::<Vec<_>>()
                })
                .ok(),
            Some(vec!["source-a".to_string(), "source-b".to_string()])
        );
        let repeated = [
            support::record("source-a", first, 10),
            support::record("source-a", second, 20),
        ];
        let swapped = [repeated[1].clone(), repeated[0].clone()];
        for records in [repeated, swapped] {
            support::assert_error(
                derive_candidate(&candidate, support::epoch(2), &records),
                ErrorKind::Binding,
            );
        }
    }

    // Rule: every source edge binds the exact chronology from its record.
    #[test]
    fn derive_rejects_source_chronology_mismatch() {
        let (mut candidate, record) = source_fixture();
        candidate.leaves[0].chronology = 11;
        candidate.from = 11;
        candidate.until = 11;
        support::assert_error(
            derive_candidate(&candidate, support::epoch(2), &[record]),
            ErrorKind::Binding,
        );
    }
}
