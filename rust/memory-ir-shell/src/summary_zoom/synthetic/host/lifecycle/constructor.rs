use super::*;

impl Repository {
    /// Create only a NEW, exclusive 0700 root outside the checkout. Source
    /// byte files are immutable 0600, fsynced and independently read back.
    /// The optional reviewed slot-4→slot-2 edge belongs to the initial E1
    /// source snapshot; it must be supplied before publishing that snapshot.
    pub fn new(
        root: std::path::PathBuf,
        config: Config,
        sources: Vec<Source>,
        initial_supersession: Option<(
            neural_stream_memory_ir_contracts_core::ArtifactId,
            neural_stream_memory_ir_contracts_core::ArtifactId,
        )>,
    ) -> Result<Self, Error> {
        authority::validate_config(&config)?;
        if sources.is_empty() || sources.len() > 64 {
            return Err(Error::Invalid("bounded source roster"));
        }
        let mut store = storage::Store::create(root)?;
        let (entries, records) = Self::stage_initial_sources(&mut store, &config, sources)?;
        // A stale E1 baseline starts from a complete, reviewed source graph,
        // not a later mutation of its immutable initial epoch. No E0 candidate
        // or model output is manufactured for either baseline.
        let (initial_edges, initial_graph_receipt) =
            Self::write_initial_graph(&mut store, &config, &entries, initial_supersession)?;
        let initial = config.initial_epoch;
        let initial_recorded_minute = config.initial_recorded_minute;
        store.replace(
            "active",
            &initial.identity().content_identity().digest_bytes(),
        )?;
        let wall_ns = Self::write_initial_clock(&mut store, &config)?;
        Ok(Self {
            store,
            config,
            state: neural_stream_memory_ir_store_core::store::RepositoryState {
                active_epoch: initial,
                retained_epochs: Vec::new(),
                artifacts: entries
                    .iter()
                    .map(
                        |source| neural_stream_memory_ir_store_core::store::ArtifactRecord {
                            artifact_id: source.record.artifact_id.clone(),
                            content_identity: source.record.content_identity,
                            is_evidence: true,
                        },
                    )
                    .collect(),
                prior_outcomes: Vec::new(),
            },
            sources: entries,
            nodes: Vec::new(),
            epochs: vec![EpochView {
                epoch: initial,
                recorded_minute: initial_recorded_minute,
                records,
                edges: initial_edges,
                transition: None,
            }],
            reserved: None,
            staged_supersessions: Vec::new(),
            pending: None,
            source_readback: Vec::new(),
            content_readback: Vec::new(),
            manifest_readback: Vec::new(),
            audit_count: 0,
            query_count: 0,
            last_wall_ns: wall_ns,
            admission_receipt_wall_ns: 0,
            unwitnessed_effect: None,
            initial_graph_receipt,
            model: None,
        })
    }

    /// Current observed synthetic clock minute used for temporal host checks.
    pub fn synthetic_minute(&self) -> i64 {
        self.config.current_minute
    }

    /// Read back the initial persisted graph and all original source bytes.
    pub fn initial_snapshot(
        &self,
    ) -> Option<(
        neural_stream_memory_ir_store_core::store::EpochIdentity,
        i64,
        u32,
    )> {
        let initial = self.epochs.first()?;
        if !self
            .store
            .matches(
                "active",
                &initial.epoch.identity().content_identity().digest_bytes(),
            )
            .ok()?
        {
            return None;
        }
        if !self.initial_graph_verified() {
            return None;
        }
        if !self.sources.iter().all(|source| {
            initial.records.contains(&source.record)
                && self.store.read(&source.filename).is_ok_and(|bytes| {
                    super::super::super::lineage::codec::digest(&bytes)
                        == source.record.content_identity
                })
        }) {
            return None;
        }
        let is_clock_bound = self.store.read("clock-initial").is_ok_and(|bytes| {
            let marker = format!(
                "synthetic-clock-v1\nminute={}\nwall_unix_ns={}\n",
                self.config.current_minute, self.last_wall_ns,
            );
            bytes == marker.as_bytes()
        });
        if !is_clock_bound {
            return None;
        }
        Some((
            initial.epoch.identity(),
            initial.recorded_minute,
            u32::try_from(initial.records.len()).ok()?,
        ))
    }

    /// E0 admission and E1 transition must precede the stale control's call.
    pub fn temporal_capable(config: &Config) -> bool {
        super::snapshot::is_temporally_capable(config)
    }

    pub(super) fn initial_graph_verified(&self) -> bool {
        super::snapshot::is_initial_graph_verified(self)
    }

    pub(super) fn record_effect_wall(
        &mut self,
        phase: &str,
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    ) -> Result<(), Error> {
        super::snapshot::write_effect_wall(self, phase, epoch)
    }

    /// Record the wall time of an effect that already happened. A failure
    /// cannot undo the effect, so it never fails the port call that made it:
    /// the arm is invalidated instead (see [`Self::unwitnessed_effect`]), and
    /// the absent marker stays visible to the final evaluator's roster.
    pub(super) fn witness_effect(
        &mut self,
        phase: &'static str,
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    ) {
        if self.record_effect_wall(phase, epoch).is_err() {
            self.mark_unwitnessed(phase);
        }
    }

    /// Keep the first effect whose receipt or wall-time witness is missing.
    pub(super) fn mark_unwitnessed(&mut self, phase: &'static str) {
        self.unwitnessed_effect.get_or_insert(phase);
    }

    /// Observe physical setup time after the initial active pointer is written
    /// and durably read back the separate synthetic-clock marker.
    fn write_initial_clock(store: &mut storage::Store, config: &Config) -> Result<u128, Error> {
        let wall_ns = super::super::clock::wall_unix_ns()
            .map_err(|_| Error::Invalid("wall clock unavailable"))?;
        let initial_clock = format!(
            "synthetic-clock-v1\nminute={}\nwall_unix_ns={wall_ns}\n",
            config.current_minute
        );
        store.immutable("clock-initial", initial_clock.as_bytes())?;
        if !store.matches("clock-initial", initial_clock.as_bytes())? {
            return Err(Error::Invalid("initial observed clock readback"));
        }
        Ok(wall_ns)
    }

    /// Admit the reviewed E1 graph before the initial pointer is published.
    fn write_initial_graph(
        store: &mut storage::Store,
        config: &Config,
        entries: &[SourceEntry],
        initial_supersession: Option<(
            neural_stream_memory_ir_contracts_core::ArtifactId,
            neural_stream_memory_ir_contracts_core::ArtifactId,
        )>,
    ) -> Result<
        (
            Vec<neural_stream_memory_ir_planner_core::DependencyEdge>,
            Option<Vec<u8>>,
        ),
        Error,
    > {
        let Some((successor, predecessor)) = initial_supersession else {
            return Ok((Vec::new(), None));
        };
        let family = predecessor
            .as_str()
            .strip_suffix("-s2")
            .ok_or(Error::Invalid("initial supersession predecessor"))?;
        let before = entries
            .iter()
            .find(|entry| entry.record.artifact_id == predecessor);
        let after = entries
            .iter()
            .find(|entry| entry.record.artifact_id == successor);
        let is_reviewed_layout =
            config.initial_recorded_minute == 14 && !config.temporal_control && entries.len() == 8;
        let is_reviewed_edge = successor.as_str().strip_suffix("-s4") == Some(family)
            && before.is_some_and(|entry| entry.recorded.recorded_at == 3)
            && after.is_some_and(|entry| entry.recorded.recorded_at == 8);
        if !is_reviewed_layout || !is_reviewed_edge {
            return Err(Error::Invalid("unreviewed initial supersession"));
        }
        let bytes = format!(
            "synthetic-initial-graph-v1\nepoch={}\nsuccessor={}\npredecessor={}\n",
            storage::hex(config.initial_epoch.identity().content_identity()),
            successor.as_str(),
            predecessor.as_str(),
        )
        .into_bytes();
        store.immutable("initial-graph", &bytes)?;
        if !store.matches("initial-graph", &bytes)? {
            return Err(Error::Invalid("initial supersession readback"));
        }
        Ok((
            vec![neural_stream_memory_ir_planner_core::DependencyEdge {
                source: successor,
                target: predecessor,
                relation: neural_stream_memory_ir_planner_core::RelationKind::Supersedes,
                provenance: neural_stream_memory_ir_planner_core::EdgeProvenance::Declared,
            }],
            Some(bytes),
        ))
    }

    fn stage_initial_sources(
        store: &mut storage::Store,
        config: &Config,
        sources: Vec<Source>,
    ) -> Result<
        (
            Vec<SourceEntry>,
            Vec<neural_stream_memory_ir_query_core::query::Record>,
        ),
        Error,
    > {
        let mut entries = Vec::with_capacity(sources.len());
        let mut records = Vec::with_capacity(sources.len());
        for source in sources {
            authority::validate_source(config, &source, config.initial_recorded_minute)?;
            if entries
                .iter()
                .any(|entry: &SourceEntry| entry.record.artifact_id == source.record.artifact_id)
            {
                return Err(Error::Invalid("duplicate source artifact"));
            }
            let artifact_hash = blake3::hash(source.record.artifact_id.as_str().as_bytes());
            let filename = format!(
                "source-{}-{}",
                storage::hex(source.record.content_identity),
                artifact_hash.to_hex()
            );
            store.immutable(&filename, &source.bytes)?;
            records.push(source.record.clone());
            entries.push(SourceEntry {
                record: source.record,
                recorded: source.recorded,
                current: source.current,
                filename,
                withdrawal: None,
            });
        }
        Ok((entries, records))
    }
}
