mod checks;

impl crate::commit::AtomicCommitPort for super::super::Repository {
    fn commit_atomically(
        &mut self,
        plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
        canonical: &[crate::commit::CanonicalWrite],
    ) -> Result<crate::commit::AtomicObservation, crate::commit::ExecutionFailure> {
        let write = checks::validate_batch(self, plan, canonical)?;
        let candidate = self.validate_candidate(write)?;
        let wall_unix_ns = crate::summary_zoom::synthetic::clock::wall_unix_ns()
            .map_err(|_| crate::commit::ExecutionFailure::CanonicalMismatch)?;
        self.validate_temporal_call(wall_unix_ns)?;
        let filename = self.persist_batch(plan, write, wall_unix_ns)?;
        self.stage_candidate(
            plan,
            write,
            CommittedBatch {
                candidate,
                filename,
            },
        )?;
        // The batch is durable and staged; its wall marker only witnesses
        // that, so a failed marker cannot report the commit as absent.
        self.witness_effect("canonical-fsync", plan.epoch.identity());
        let content = write.content_identity();
        Ok(crate::commit::AtomicObservation {
            transaction_identity: plan.transaction_identity,
            transition_epoch: plan.epoch.identity(),
            phases: vec![
                neural_stream_memory_ir_store_core::store::ObservedPhase::Prepared,
                neural_stream_memory_ir_store_core::store::ObservedPhase::Committed,
            ],
            adapter_identity: "neural-stream.synthetic-private-atomic.v1".to_owned(),
            canonical_content: vec![content],
            canonical_manifests: vec![write.manifest_identity()],
        })
    }
}

struct CommittedBatch {
    candidate: neural_stream_memory_ir_core::summary_zoom::Candidate,
    filename: String,
}

impl super::super::Repository {
    fn persist_batch(
        &mut self,
        plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
        write: &crate::commit::CanonicalWrite,
        wall_unix_ns: u128,
    ) -> Result<String, crate::commit::ExecutionFailure> {
        let rights = self
            .reserved
            .as_ref()
            .ok_or(crate::commit::ExecutionFailure::CanonicalMismatch)?;
        let filename = super::filename(plan.epoch.identity());
        let stored = super::StoredWriteRef {
            parent: rights.parent_epoch.content_identity().digest_bytes(),
            epoch: rights.next_epoch.content_identity().digest_bytes(),
            artifact: rights.artifact.as_str(),
            admission: write.admission_identity().digest_bytes(),
            transaction: plan.transaction_identity.content_identity().digest_bytes(),
            role: "derived-summary",
            source_role: "model",
            synthetic_minute: self.config.current_minute,
            wall_unix_ns,
            content: write.content(),
            manifest: write.manifest(),
        };
        let bytes = serde_json::to_vec(&stored)
            .map_err(|_| crate::commit::ExecutionFailure::CanonicalMismatch)?;
        self.store
            .immutable(&filename, &bytes)
            .map_err(|_| crate::commit::ExecutionFailure::AtomicAdapter)?;
        if !self.store.matches(&filename, &bytes).unwrap_or(false) {
            return Err(crate::commit::ExecutionFailure::AtomicAdapter);
        }
        Ok(filename)
    }

    fn stage_candidate(
        &mut self,
        plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
        write: &crate::commit::CanonicalWrite,
        committed: CommittedBatch,
    ) -> Result<(), crate::commit::ExecutionFailure> {
        let rights = self
            .reserved
            .take()
            .ok_or(crate::commit::ExecutionFailure::CanonicalMismatch)?;
        let parent_epoch = rights.parent_epoch;
        let recorded_minute = rights.next_recorded_minute;
        let content = write.content_identity();
        let mut recorded = rights.published_recorded;
        let mut current = rights.published_current;
        recorded.content = content;
        current.content = content;
        let record = neural_stream_memory_ir_query_core::query::Record {
            artifact_id: rights.artifact.clone(),
            content_identity: content,
            family:
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim,
            scope: self.config.scope.clone(),
            valid_time: recorded.valid_time,
            status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate,
            sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
            available_fields: vec![
                neural_stream_memory_ir_query_core::query::Field::Identity,
                neural_stream_memory_ir_query_core::query::Field::Metadata,
                neural_stream_memory_ir_query_core::query::Field::Content,
                neural_stream_memory_ir_query_core::query::Field::Provenance,
                neural_stream_memory_ir_query_core::query::Field::Authority,
            ],
        };
        self.pending = Some(super::super::NodeEntry {
            record: record.clone(),
            original_epoch: rights.next_epoch,
            parent_epoch: rights.parent_epoch,
            admission_identity: write.admission_identity(),
            manifest_identity: write.manifest_identity(),
            transaction_identity: plan.transaction_identity,
            policy_identity: committed.candidate.policy,
            authority_identity: committed.candidate.authority,
            recorded,
            current,
            filename: committed.filename,
            repository_receipt: None,
            admission_receipt: None,
        });
        self.append_epoch(plan, parent_epoch, recorded_minute, record)
    }

    fn append_epoch(
        &mut self,
        plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
        parent_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
        recorded_minute: i64,
        record: neural_stream_memory_ir_query_core::query::Record,
    ) -> Result<(), crate::commit::ExecutionFailure> {
        let parent = self
            .view(parent_epoch)
            .ok_or(crate::commit::ExecutionFailure::CanonicalMismatch)?;
        let mut next_records = parent.records.clone();
        let edges = parent.edges.clone();
        next_records.push(record);
        self.epochs.push(super::super::EpochView {
            epoch: plan.epoch,
            recorded_minute,
            records: next_records,
            edges,
            transition: None,
        });
        self.state.retained_epochs.push(plan.epoch);
        self.state.artifacts.extend(plan.artifact_writes.clone());
        Ok(())
    }
}
