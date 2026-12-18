//! Recheck and render each actual direct child from freshly observed sources.

struct RawInput<'a> {
    artifact: &'a str,
    leaf: u16,
    recorded_minute: i64,
    valid_minute: i64,
}

struct GeneratedInput<'a> {
    artifact: &'a str,
    node_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    manifest: neural_stream_memory_ir_contracts_core::ContentIdentity,
    first_leaf: u16,
    last_leaf: u16,
}

pub(super) fn render_line<Host>(
    host: &mut Host,
    replay: &super::Replay<'_>,
    input: &neural_stream_memory_ir_core::summary_zoom::generation::InputChild,
) -> Result<Vec<u8>, super::super::super::lineage::Error>
where
    Host: super::super::super::admission::AdmissionPort
        + super::super::super::lineage::ContentPort
        + super::super::super::lineage::SourcePort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
{
    let line = match input {
        neural_stream_memory_ir_core::summary_zoom::generation::InputChild::Raw {
            artifact,
            leaf,
            recorded_minute,
            valid_minute,
        } => raw_line(
            host,
            replay,
            RawInput {
                artifact,
                leaf: *leaf,
                recorded_minute: *recorded_minute,
                valid_minute: *valid_minute,
            },
        )?,
        neural_stream_memory_ir_core::summary_zoom::generation::InputChild::Summary {
            artifact,
            node_epoch,
            content,
            manifest,
            first_leaf,
            last_leaf,
        } => generated_line(
            host,
            replay,
            GeneratedInput {
                artifact,
                node_epoch: *node_epoch,
                content: *content,
                manifest: *manifest,
                first_leaf: *first_leaf,
                last_leaf: *last_leaf,
            },
        )?,
    };
    debug_assert!(!line.is_empty());
    debug_assert!(line.len() <= neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES);
    Ok(line)
}

fn raw_line<Host>(
    host: &mut Host,
    replay: &super::Replay<'_>,
    input: RawInput<'_>,
) -> Result<Vec<u8>, super::super::super::lineage::Error>
where
    Host: super::super::super::admission::AdmissionPort,
{
    let index = usize::from(
        *replay
            .parts
            .raw_order
            .get(usize::from(input.leaf))
            .ok_or(super::super::super::lineage::Error::Binding)?,
    );
    let record = replay
        .observed
        .records
        .get(index)
        .ok_or(super::super::super::lineage::Error::Binding)?;
    let bytes = replay
        .observed
        .spans
        .get(index)
        .ok_or(super::super::super::lineage::Error::Binding)?;
    if record.artifact_id.as_str() != input.artifact
        || record.valid_time.from != Some(input.valid_minute)
    {
        return Err(super::super::super::lineage::Error::Binding);
    }
    let observed = host.observe(
        super::super::super::admission::Target {
            artifact: &record.artifact_id,
            content: record.content_identity,
            is_node: false,
        },
        super::super::super::admission::Snapshot::Recorded(replay.candidate.epoch),
        replay.context.source.request.principal_identity,
    )?;
    let cutoff = host.epoch_record_time(replay.candidate.epoch)?;
    if observed.content != record.content_identity || observed.valid_time != record.valid_time {
        return Err(super::super::super::lineage::Error::Binding);
    }
    if observed.recorded_at != input.recorded_minute || input.recorded_minute > cutoff {
        return Err(super::super::super::lineage::Error::Binding);
    }
    debug_assert_eq!(observed.content, record.content_identity);
    debug_assert!(observed.recorded_at <= cutoff);
    neural_stream_memory_ir_core::summary_zoom::generation::ascii::source_line(
        neural_stream_memory_ir_core::summary_zoom::generation::ascii::SourceLine {
            id: input.artifact,
            recorded_minute: input.recorded_minute,
            valid_minute: input.valid_minute,
            bytes,
        },
    )
    .map_err(|_| super::super::super::lineage::Error::Binding)
}

/// One summary child's leaves, records and parent-verified spans, in
/// candidate order.
type Descendants = (
    Vec<neural_stream_memory_ir_core::summary_zoom::RawLeaf>,
    Vec<neural_stream_memory_ir_query_core::query::Record>,
    Vec<Vec<u8>>,
);

fn descendants(
    replay: &super::Replay<'_>,
    input: &GeneratedInput<'_>,
) -> Result<Descendants, super::super::super::lineage::Error> {
    let first = usize::from(input.first_leaf);
    let end = usize::from(input.last_leaf).saturating_add(1);
    let selected = replay
        .parts
        .raw_order
        .get(first..end)
        .ok_or(super::super::super::lineage::Error::Binding)?;
    let mut indices: Vec<_> = selected.iter().map(|index| usize::from(*index)).collect();
    indices.sort_unstable();
    let mut leaves = Vec::with_capacity(indices.len());
    let mut records = Vec::with_capacity(indices.len());
    let mut spans = Vec::with_capacity(indices.len());
    for index in indices {
        spans.push(
            replay
                .observed
                .spans
                .get(index)
                .ok_or(super::super::super::lineage::Error::Binding)?
                .clone(),
        );
        leaves.push(
            replay
                .candidate
                .leaves
                .get(index)
                .ok_or(super::super::super::lineage::Error::Binding)?
                .clone(),
        );
        records.push(
            replay
                .observed
                .records
                .get(index)
                .ok_or(super::super::super::lineage::Error::Binding)?
                .clone(),
        );
    }
    debug_assert_eq!(leaves.len(), selected.len());
    debug_assert!(
        leaves
            .iter()
            .zip(&records)
            .all(|(leaf, record)| leaf.source == record.content_identity)
    );
    Ok((leaves, records, spans))
}

fn generated_line<Host>(
    host: &mut Host,
    replay: &super::Replay<'_>,
    input: GeneratedInput<'_>,
) -> Result<Vec<u8>, super::super::super::lineage::Error>
where
    Host: super::super::super::admission::AdmissionPort
        + super::super::super::lineage::ContentPort
        + super::super::super::lineage::SourcePort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort,
{
    if input.artifact == replay.context.parent_artifact.as_str()
        || input.node_epoch == replay.context.node.request.epoch
    {
        return Err(super::super::super::lineage::Error::Binding);
    }
    let (leaves, children, spans) = descendants(replay, &input)?;
    let artifact_id = neural_stream_memory_ir_contracts_core::ArtifactId::parse(input.artifact)
        .map_err(|_| super::super::super::lineage::Error::Binding)?;
    let mut child_node = replay.context.node.clone();
    child_node.request.epoch = input.node_epoch;
    let observed = super::super::super::lineage::inspection::inspect_child(
        host,
        child_node,
        replay.context.source.clone(),
        &artifact_id,
        super::super::super::lineage::inspection::ExpectedChild {
            leaves: &leaves,
            records: &children,
            spans: Some(&spans),
        },
    )?;
    if observed.content != input.content || observed.manifest != input.manifest {
        return Err(super::super::super::lineage::Error::Binding);
    }
    if observed.epoch != replay.candidate.epoch {
        return Err(super::super::super::lineage::Error::Binding);
    }
    debug_assert_eq!(observed.content, input.content);
    debug_assert_eq!(observed.manifest, input.manifest);
    let generation = observed
        .generation
        .as_ref()
        .ok_or(super::super::super::lineage::Error::Binding)?;
    if generation.input_children.len() != 2 {
        return Err(super::super::super::lineage::Error::Binding);
    }
    let child_ids = [
        generation.input_children[0].artifact(),
        generation.input_children[1].artifact(),
    ];
    neural_stream_memory_ir_core::summary_zoom::generation::ascii::admitted_line(
        neural_stream_memory_ir_core::summary_zoom::generation::ascii::AdmittedLine {
            id: input.artifact,
            children: &child_ids,
            bytes: &generation.output,
        },
    )
    .map_err(|_| super::super::super::lineage::Error::Binding)
}

#[cfg(test)]
mod tests {
    struct Fixture {
        selection: crate::summary_zoom::lineage::SourceSelection,
        parent: neural_stream_memory_ir_contracts_core::ArtifactId,
        candidate: neural_stream_memory_ir_core::summary_zoom::Candidate,
        template: neural_stream_memory_ir_core::summary_zoom::generation::Template,
        inputs: Vec<neural_stream_memory_ir_core::summary_zoom::generation::InputChild>,
        raw_order: Vec<u16>,
        raw_artifacts: Vec<String>,
        records: Vec<neural_stream_memory_ir_query_core::query::Record>,
        spans: Vec<Vec<u8>>,
    }

    fn identity(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
    }

    fn selection() -> crate::summary_zoom::lineage::SourceSelection {
        let scope = neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
            "fixture",
            "task:zoom",
        )
        .expect("fixed test scope");
        let epoch =
            neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity(2));
        let fields = vec![neural_stream_memory_ir_query_core::query::Field::Identity];
        crate::summary_zoom::lineage::SourceSelection {
            request: neural_stream_memory_ir_query_core::query::Request {
                repository_identity: identity(1),
                epoch,
                principal_identity: identity(3),
                authority: neural_stream_memory_ir_query_core::query::AuthorityFacts {
                    decision_identity: identity(4),
                    principal_identity: identity(3),
                    can_read: true,
                    allowed_scopes: vec![scope.clone()],
                    sensitivity_ceiling:
                        neural_stream_memory_ir_contracts_core::Sensitivity::Public,
                    allowed_fields: fields.clone(),
                    observed_at: 100,
                    valid_until: 200,
                },
                filters: neural_stream_memory_ir_query_core::query::Filters {
                    identity: identity(5),
                    families: vec![
                        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
                    ],
                    scope,
                    valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
                        from: Some(10),
                        until: Some(80),
                    },
                    statuses: vec![neural_stream_memory_ir_contracts_core::ArtifactStatus::Active],
                    sensitivity_ceiling:
                        neural_stream_memory_ir_contracts_core::Sensitivity::Public,
                    fields,
                },
                bounds: neural_stream_memory_ir_query_core::query::Bounds {
                    page_items: 2,
                    total_items: 2,
                },
                policy_identity: identity(6),
                continuation: None,
                current_time: Some(110),
            },
            policy: neural_stream_memory_ir_query_core::query::Policy {
                identity: identity(6),
                ordering_identity: identity(7),
                max_families: 2,
                max_statuses: 2,
                max_fields: 4,
                max_authority_scopes: 2,
                max_page_items: 2,
                max_total_items: 2,
                max_scan_items: 2,
            },
        }
    }

    impl Fixture {
        fn new(raw_order: Vec<u16>) -> Self {
            let selection = selection();
            let epoch = selection.request.epoch;
            let scope = selection.request.filters.scope.clone();
            let valid_time = neural_stream_memory_ir_contracts_core::ValidTime {
                from: Some(10),
                until: Some(80),
            };
            let leaves = vec![
                neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                    child: identity(31),
                    source: identity(21),
                    start_bytes: 0,
                    end_bytes: 1,
                    chronology: 10,
                },
                neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                    child: identity(32),
                    source: identity(22),
                    start_bytes: 0,
                    end_bytes: 1,
                    chronology: 10,
                },
            ];
            let records = ["source-a", "source-b"]
                .into_iter()
                .zip([identity(21), identity(22)])
                .map(|(artifact, content_identity)| {
                    neural_stream_memory_ir_query_core::query::Record {
                        artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(
                            artifact,
                        )
                        .expect("fixed test artifact"),
                        content_identity,
                        family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
                        scope: scope.clone(),
                        valid_time,
                        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
                        sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
                        available_fields: vec![neural_stream_memory_ir_query_core::query::Field::Identity],
                    }
                })
                .collect();
            let candidate = neural_stream_memory_ir_core::summary_zoom::Candidate {
                epoch,
                content: identity(41),
                manifest: identity(42),
                children: leaves.iter().map(|leaf| leaf.child).collect(),
                leaves,
                from: 10,
                until: 10,
                compiler_version: identity(43),
                compiler_config: identity(44),
                policy: identity(6),
                authority: identity(4),
                tests: vec![identity(45)],
                known_loss: "details compressed".to_string(),
                uncertainty: "source truth is unverified".to_string(),
                generation: None,
            };
            Self {
                selection,
                parent: neural_stream_memory_ir_contracts_core::ArtifactId::parse("parent")
                    .expect("fixed test parent"),
                candidate,
                template: neural_stream_memory_ir_core::summary_zoom::generation::Template {
                    framing:
                        neural_stream_memory_ir_core::summary_zoom::generation::Framing::Verbatim,
                    prefix: Vec::new(),
                    separator: Vec::new(),
                    suffix: Vec::new(),
                },
                inputs: Vec::new(),
                raw_order,
                raw_artifacts: vec!["source-a".to_string(), "source-b".to_string()],
                records,
                spans: vec![vec![b'a'], vec![b'b']],
            }
        }

        fn replay(&self) -> super::super::Replay<'_> {
            super::super::Replay {
                context: super::super::super::BoundContext {
                    node: &self.selection,
                    source: &self.selection,
                    parent_artifact: &self.parent,
                },
                candidate: &self.candidate,
                parts: super::super::RenderInputs {
                    template: &self.template,
                    inputs: &self.inputs,
                    raw_order: &self.raw_order,
                    raw_artifacts: &self.raw_artifacts,
                },
                observed: super::super::super::BoundSourceSpans {
                    records: &self.records,
                    spans: &self.spans,
                },
            }
        }
    }

    // The inclusive last descendant index contributes exactly one entry.
    #[test]
    fn descendant_range_includes_its_last_leaf() {
        let fixture = Fixture::new(vec![1, 0]);
        let replay = fixture.replay();
        let input = super::GeneratedInput {
            artifact: "child",
            node_epoch: fixture.selection.request.epoch,
            content: identity(51),
            manifest: identity(52),
            first_leaf: 0,
            last_leaf: 0,
        };
        let (leaves, records, spans) = super::descendants(&replay, &input).expect("one descendant");
        assert_eq!(leaves, vec![fixture.candidate.leaves[1].clone()]);
        assert_eq!(records, vec![fixture.records[1].clone()]);
        assert_eq!(spans, vec![fixture.spans[1].clone()]);
    }

    // Descendants are reconstructed in candidate order, not chronology order.
    #[test]
    fn descendant_records_are_restored_to_candidate_order() {
        let fixture = Fixture::new(vec![1, 0]);
        let replay = fixture.replay();
        let input = super::GeneratedInput {
            artifact: "child",
            node_epoch: fixture.selection.request.epoch,
            content: identity(51),
            manifest: identity(52),
            first_leaf: 0,
            last_leaf: 1,
        };
        let (leaves, records, spans) =
            super::descendants(&replay, &input).expect("two descendants");
        assert_eq!(leaves, fixture.candidate.leaves);
        assert_eq!(records, fixture.records);
        assert_eq!(spans, fixture.spans);
    }
}
