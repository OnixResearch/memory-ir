//! Complete graph from immutable source snapshots and committed canonical manifests.

type OriginalSources = Option<(
    neural_stream_memory_ir_store_core::store::EpochIdentity,
    Vec<neural_stream_memory_ir_query_core::query::Record>,
)>;

impl super::Repository {
    fn original_sources(
        &self,
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    ) -> Result<
        Vec<neural_stream_memory_ir_query_core::query::Record>,
        crate::summary_zoom::lineage::Error,
    > {
        let view = self
            .view(epoch)
            .ok_or(crate::summary_zoom::lineage::Error::Unavailable)?;
        let mut originals = Vec::with_capacity(self.sources.len().min(view.records.len()));
        for record in &view.records {
            if self.sources.iter().any(|source| source.record == *record) {
                originals.push(record.clone());
            }
        }
        originals.sort_by(|left, right| {
            (left.content_identity, &left.artifact_id)
                .cmp(&(right.content_identity, &right.artifact_id))
        });
        Ok(originals)
    }

    fn append_version(
        &self,
        record: &neural_stream_memory_ir_query_core::query::Record,
        snapshot: &mut neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot,
        originals: &mut OriginalSources,
    ) -> Result<(), crate::summary_zoom::lineage::Error> {
        let unavailable = || crate::summary_zoom::lineage::Error::Unavailable;
        if let Some(source) = self
            .sources
            .iter()
            .find(|source| source.record.artifact_id == record.artifact_id)
        {
            let bytes = self
                .store
                .read(&source.filename)
                .map_err(|_| unavailable())?;
            if source.record != *record {
                return Err(unavailable());
            }
            if super::super::super::lineage::codec::digest(&bytes) != record.content_identity {
                return Err(unavailable());
            }
            snapshot.versions.push(neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
                artifact: record.artifact_id.clone(),
                content: record.content_identity,
                status: record.status,
                kind: neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Source,
            });
            return Ok(());
        }
        let node = self
            .nodes
            .iter()
            .find(|node| node.record == *record)
            .ok_or_else(unavailable)?;
        self.append_candidate(node, record, snapshot, originals)
    }

    fn append_candidate(
        &self,
        node: &super::NodeEntry,
        record: &neural_stream_memory_ir_query_core::query::Record,
        snapshot: &mut neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot,
        originals: &mut OriginalSources,
    ) -> Result<(), crate::summary_zoom::lineage::Error> {
        let unavailable = || crate::summary_zoom::lineage::Error::Unavailable;
        if !super::authority::valid_read(&self.config, &node.current, record) {
            return Err(unavailable());
        }
        if !super::persistence::receipts_match(self, node) {
            return Err(unavailable());
        }
        let batch = super::persistence::read(self, node).map_err(|_| unavailable())?;
        let candidate = super::super::super::lineage::codec::decode_manifest(
            &batch.manifest,
            record.content_identity,
        )
        .map_err(|_| unavailable())?;
        super::super::super::generation::verify_record(
            &candidate,
            candidate.generation.as_ref().ok_or_else(unavailable)?,
        )
        .map_err(|_| unavailable())?;
        // Cache only the exact immutable source roster of each candidate's
        // original epoch, never the sources added by a later scan or commit.
        if originals
            .as_ref()
            .is_none_or(|(epoch, _)| *epoch != candidate.epoch)
        {
            *originals = Some((candidate.epoch, self.original_sources(candidate.epoch)?));
        }
        let (_, records) = originals.as_ref().ok_or_else(unavailable)?;
        let (raw, generated) = crate::summary_zoom::lineage::all_edges_from_manifest(
            crate::summary_zoom::lineage::ManifestInput {
                manifest: &batch.manifest,
                manifest_identity: node.manifest_identity,
                content: record.content_identity,
                artifact: &record.artifact_id,
                epoch: candidate.epoch,
                records,
            },
        )
        .map_err(|_| unavailable())?;
        let witness = neural_stream_memory_ir_core::summary_zoom::invalidation::Witness {
            dependent: record.artifact_id.clone(),
            children: raw.iter().map(|edge| edge.child.clone()).collect(),
        };
        snapshot.versions.push(neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
            artifact: record.artifact_id.clone(),
            content: record.content_identity,
            status: record.status,
            kind: neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Candidate,
        });
        snapshot.lineages.extend(raw);
        snapshot.witnesses.push(witness);
        if let Some((lineages, witness)) = generated {
            snapshot.generated_lineages.extend(lineages);
            snapshot.generated_witnesses.push(witness);
        }
        Ok(())
    }
}

impl crate::summary_zoom::invalidation::GraphPort for super::Repository {
    fn read_graph(
        &mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
    ) -> Result<
        neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot,
        crate::summary_zoom::lineage::Error,
    > {
        let unavailable = || crate::summary_zoom::lineage::Error::Unavailable;
        if !self.check_plan(plan) {
            return Err(unavailable());
        }
        let view = self.view(plan.epoch).ok_or_else(unavailable)?;
        if view.records.is_empty() || view.records.len() > 4_096 {
            return Err(crate::summary_zoom::lineage::Error::Unavailable);
        }
        let mut snapshot = neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot {
            epoch: plan.epoch,
            versions: Vec::with_capacity(view.records.len()),
            edges: view.edges.clone(),
            lineages: Vec::new(),
            witnesses: Vec::new(),
            generated_lineages: Vec::new(),
            generated_witnesses: Vec::new(),
        };
        let mut originals = None;
        for record in &view.records {
            self.append_version(record, &mut snapshot, &mut originals)?;
        }
        neural_stream_memory_ir_core::summary_zoom::invalidation::validate(&snapshot, plan.epoch)
            .map_err(|_| unavailable())?;
        Ok(snapshot)
    }
}
