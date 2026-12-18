//! Fixed witnessed graph shared by source-currency and dependent-closure scenarios.

pub(super) fn artifact(
    name: &str,
) -> super::super::support::Fixture<neural_stream_memory_ir_contracts_core::ArtifactId> {
    neural_stream_memory_ir_contracts_core::ArtifactId::parse(name).map_err(|_| "artifact")
}

pub(super) struct EdgeInput<'a> {
    pub source: &'a str,
    pub target: &'a str,
    pub relation: neural_stream_memory_ir_planner_core::RelationKind,
}

pub(super) fn edge(
    input: EdgeInput<'_>,
) -> super::super::support::Fixture<neural_stream_memory_ir_planner_core::DependencyEdge> {
    Ok(neural_stream_memory_ir_planner_core::DependencyEdge {
        source: artifact(input.source)?,
        target: artifact(input.target)?,
        relation: input.relation,
        provenance: neural_stream_memory_ir_planner_core::EdgeProvenance::Declared,
    })
}

fn versions() -> super::super::support::Fixture<
    Vec<neural_stream_memory_ir_core::summary_zoom::invalidation::Version>,
> {
    let names = ["left", "right", "parent", "root", "cache", "replacement"];
    let versions = names
        .iter()
        .enumerate()
        .map(|(index, name)| {
            Ok(neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
                artifact: artifact(name)?,
                content: super::super::support::id(
                    u8::try_from(index.saturating_add(1)).map_err(|_| "index")?,
                ),
                status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
                kind: match *name {
                    "parent" | "root" => {
                        neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Candidate
                    }
                    "cache" => neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Cache,
                    _ => neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Source,
                },
            })
        })
        .collect::<super::super::support::Fixture<Vec<_>>>()?;
    debug_assert_eq!(versions.len(), names.len());
    debug_assert!(versions
        .iter()
        .all(|version| version.status
            == neural_stream_memory_ir_contracts_core::ArtifactStatus::Active));
    Ok(versions)
}

pub(super) fn snapshot() -> super::super::support::Fixture<
    neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot,
> {
    let relation = neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom;
    let graph = neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot {
        epoch: super::super::support::epoch(2),
        versions: versions()?,
        edges: vec![
            edge(EdgeInput {
                source: "parent",
                target: "root",
                relation,
            })?,
            edge(EdgeInput {
                source: "right",
                target: "root",
                relation,
            })?,
        ],
        lineages: vec![
            neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
                child: artifact("left")?,
                dependent: artifact("parent")?,
            },
            neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
                child: artifact("parent")?,
                dependent: artifact("cache")?,
            },
            neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
                child: artifact("parent")?,
                dependent: artifact("root")?,
            },
            neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage {
                child: artifact("right")?,
                dependent: artifact("root")?,
            },
        ],
        witnesses: vec![
            neural_stream_memory_ir_core::summary_zoom::invalidation::Witness {
                dependent: artifact("parent")?,
                children: vec![artifact("left")?],
            },
            neural_stream_memory_ir_core::summary_zoom::invalidation::Witness {
                dependent: artifact("root")?,
                children: vec![artifact("parent")?, artifact("right")?],
            },
            neural_stream_memory_ir_core::summary_zoom::invalidation::Witness {
                dependent: artifact("cache")?,
                children: vec![artifact("parent")?],
            },
        ],
        generated_lineages: vec![],
        generated_witnesses: vec![],
    };
    debug_assert_eq!(graph.versions.len(), 6);
    debug_assert!(
        neural_stream_memory_ir_core::summary_zoom::invalidation::validate(&graph, graph.epoch)
            .is_ok()
    );
    Ok(graph)
}
