//! Append newly observed synthetic sources and declared supersession atomically.

mod custody;

use super::*;

struct StagedSources {
    records: Vec<neural_stream_memory_ir_query_core::query::Record>,
    entries: Vec<(SourceEntry, Vec<u8>)>,
    additions: Vec<(String, [u8; 32])>,
}

impl Repository {
    /// Advance only the stale control's reviewable synthetic event clock. A
    /// separate observed real UTC time is durably recorded for every phase;
    /// synthetic minute 6 never claims a historical real-world model call.
    pub fn advance_clock(&mut self, next_minute: i64) -> Result<(), Error> {
        let current = self.config.current_minute;
        let view = self
            .view(self.state.active_epoch.identity())
            .ok_or(Error::Invalid("clock active epoch unavailable"))?;
        let is_allowed = self.config.temporal_control
            && self.reserved.is_none()
            && self.pending.is_none()
            && match (current, next_minute) {
                (6, 14) => {
                    !self.nodes.is_empty()
                        && view.recorded_minute == 6
                        && self.nodes.last().is_some_and(|node| {
                            node.original_epoch == view.epoch.identity()
                                && node.repository_receipt.is_some()
                                && node.admission_receipt.is_some()
                        })
                }
                (14, 60) => {
                    view.recorded_minute == 14
                        && view.transition.is_some()
                        && view.edges.iter().any(|edge| {
                            edge.relation
                                == neural_stream_memory_ir_planner_core::RelationKind::Supersedes
                        })
                }
                _ => false,
            };
        if !is_allowed {
            return Err(Error::Invalid("unobserved synthetic temporal transition"));
        }
        let wall_ns = super::super::clock::wall_unix_ns()
            .map_err(|_| Error::Invalid("wall clock unavailable"))?;
        if wall_ns <= self.last_wall_ns {
            return Err(Error::Invalid("nonmonotonic observed wall clock"));
        }
        let marker = format!(
            "synthetic-clock-transition-v1\nfrom={current}\nto={next_minute}\nwall_unix_ns={wall_ns}\nactive_epoch={}\n",
            storage::hex(self.state.active_epoch.identity().content_identity()),
        );
        let filename = format!("clock-{current}-to-{next_minute}");
        self.store.immutable(&filename, marker.as_bytes())?;
        if !self.store.matches(&filename, marker.as_bytes())? {
            return Err(Error::Invalid("temporal transition readback"));
        }
        self.config.current_minute = next_minute;
        self.last_wall_ns = wall_ns;
        for source in &mut self.sources {
            source.current.observed_at = next_minute;
        }
        for node in &mut self.nodes {
            node.current.observed_at = next_minute;
        }
        Ok(())
    }

    /// A declaration is staged only; E1's complete immutable graph is committed
    /// by `advance_epoch`, never mutated after its active pointer is published.
    pub fn declare_supersedes(
        &mut self,
        successor: neural_stream_memory_ir_contracts_core::ArtifactId,
        predecessor: neural_stream_memory_ir_contracts_core::ArtifactId,
    ) -> Result<(), Error> {
        if self.reserved.is_some() || self.pending.is_some() || successor == predecessor {
            return Err(Error::Invalid("invalid pending supersession"));
        }
        let has_successor = self
            .sources
            .iter()
            .any(|source| source.record.artifact_id == successor)
            || self
                .staged_supersessions
                .iter()
                .any(|(source, _)| source == &successor);
        if has_successor {
            return Err(Error::Invalid("invalid pending supersession"));
        }
        if !super::snapshot::has_recorded_predecessor(self, &predecessor) {
            return Err(Error::Invalid("invalid pending supersession"));
        }
        self.staged_supersessions.push((successor, predecessor));
        Ok(())
    }

    /// Publish newly supplied, independently time-bound raw observations in
    /// one next immutable snapshot. Files written before pointer publication
    /// are not visible in the prior epoch or treated as receipts.
    pub fn advance_epoch(
        &mut self,
        next: neural_stream_memory_ir_store_core::store::Epoch,
        cutoff_minute: i64,
        additions: Vec<Source>,
    ) -> Result<(), Error> {
        let parent_epoch = self.state.active_epoch.identity();
        let before = self.transition_parent(&next, cutoff_minute, &additions)?;
        let mut records = before.records.clone();
        let edges = before.edges.clone();
        let declared = self.staged_supersessions.clone();
        let staged = self.stage_sources(additions, cutoff_minute)?;
        let edges = super::snapshot::append_supersessions(&staged.records, edges, &declared)?;
        let wall_unix_ns = super::super::clock::wall_unix_ns()
            .map_err(|_| Error::Invalid("transition wall clock unavailable"))?;
        if wall_unix_ns < self.last_wall_ns {
            return Err(Error::Invalid("transition wall clock reversed"));
        }
        let wire = super::snapshot::Transition {
            parent: parent_epoch.content_identity().digest_bytes(),
            epoch: next.identity().content_identity().digest_bytes(),
            artifact_set: next.artifact_set_identity().digest_bytes(),
            graph: next.graph_identity().digest_bytes(),
            statuses: next.status_set_identity().digest_bytes(),
            cutoff_minute,
            wall_unix_ns,
            additions: staged.additions,
            supersessions: declared
                .iter()
                .map(|(successor, predecessor)| {
                    (
                        successor.as_str().to_owned(),
                        predecessor.as_str().to_owned(),
                    )
                })
                .collect(),
        };
        let (filename, bytes) = super::snapshot::publish_transition(
            &mut self.store,
            next.identity(),
            &wire,
            &staged.entries,
        )?;
        self.record_effect_wall("e1-active-pointer", next.identity())?;
        records.extend(staged.records);
        self.epochs.push(EpochView {
            epoch: next,
            recorded_minute: cutoff_minute,
            records,
            edges,
            transition: Some((filename, bytes)),
        });
        self.state.retained_epochs.push(self.state.active_epoch);
        self.state.active_epoch = next;
        for (entry, _) in staged.entries {
            self.state
                .artifacts
                .push(neural_stream_memory_ir_store_core::store::ArtifactRecord {
                    artifact_id: entry.record.artifact_id.clone(),
                    content_identity: entry.record.content_identity,
                    is_evidence: true,
                });
            self.sources.push(entry);
        }
        self.staged_supersessions.clear();
        Ok(())
    }

    fn transition_parent(
        &self,
        next: &neural_stream_memory_ir_store_core::store::Epoch,
        cutoff_minute: i64,
        additions: &[Source],
    ) -> Result<&EpochView, Error> {
        let parent_epoch = self.state.active_epoch.identity();
        let before = self
            .view(parent_epoch)
            .ok_or(Error::Invalid("missing parent epoch"))?;
        let is_invalid_transition = self.reserved.is_some()
            || self.pending.is_some()
            || additions.is_empty()
            || additions.len().saturating_add(self.sources.len()) > 64
            || next.parent() != Some(parent_epoch)
            || next.identity().content_identity().digest_bytes() == [0; 32]
            || next.artifact_set_identity().digest_bytes() == [0; 32]
            || next.graph_identity().digest_bytes() == [0; 32]
            || next.status_set_identity().digest_bytes() == [0; 32]
            || self.view(next.identity()).is_some()
            || cutoff_minute <= before.recorded_minute
            || cutoff_minute > self.config.current_minute;
        if is_invalid_transition {
            return Err(Error::Invalid("synthetic epoch transition"));
        }
        Ok(before)
    }

    fn stage_sources(
        &self,
        additions: Vec<Source>,
        cutoff_minute: i64,
    ) -> Result<StagedSources, Error> {
        let mut records = Vec::with_capacity(additions.len());
        let mut entries = Vec::with_capacity(additions.len());
        let mut wire_additions = Vec::with_capacity(additions.len());
        for source in additions {
            authority::validate_source(&self.config, &source, cutoff_minute)?;
            if self
                .sources
                .iter()
                .any(|existing| existing.record.artifact_id == source.record.artifact_id)
                || records.iter().any(
                    |record: &neural_stream_memory_ir_query_core::query::Record| {
                        record.artifact_id == source.record.artifact_id
                    },
                )
            {
                return Err(Error::Invalid("duplicate epoch source"));
            }
            let digest = blake3::hash(source.record.artifact_id.as_str().as_bytes());
            let filename = format!(
                "source-{}-{}",
                storage::hex(source.record.content_identity),
                digest.to_hex()
            );
            wire_additions.push((
                source.record.artifact_id.as_str().to_owned(),
                source.record.content_identity.digest_bytes(),
            ));
            records.push(source.record.clone());
            entries.push((
                SourceEntry {
                    record: source.record,
                    recorded: source.recorded,
                    current: source.current,
                    filename,
                    withdrawal: None,
                },
                source.bytes,
            ));
        }
        Ok(StagedSources {
            records,
            entries,
            additions: wire_additions,
        })
    }

    /// Persist a verified E1 stale read; this grants no authority.
    pub fn record_stale_denial(
        &mut self,
        source_e0: neural_stream_memory_ir_store_core::store::EpochIdentity,
        candidate_artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
        active_e1: neural_stream_memory_ir_store_core::store::EpochIdentity,
        successor: &neural_stream_memory_ir_contracts_core::ArtifactId,
        predecessor: &neural_stream_memory_ir_contracts_core::ArtifactId,
    ) -> Result<(), Error> {
        custody::record_stale_denial(
            self,
            custody::StaleDenial {
                source_e0,
                candidate_artifact,
                active_e1,
                successor,
                predecessor,
            },
        )
    }
}
