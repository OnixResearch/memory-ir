pub(super) fn validate_batch<'a>(
    host: &super::super::super::Repository,
    plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
    canonical: &'a [crate::commit::CanonicalWrite],
) -> Result<&'a crate::commit::CanonicalWrite, crate::commit::ExecutionFailure> {
    let write = canonical
        .first()
        .ok_or(crate::commit::ExecutionFailure::CanonicalMismatch)?;
    if canonical.len() != 1 {
        return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
    }
    if plan.artifact_writes.len() != 1 {
        return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
    }
    if !plan.edge_changes.is_empty() {
        return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
    }
    if plan.status_changes.len() != 1 {
        return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
    }
    host.validate_rights(plan, write)?;
    Ok(write)
}

impl super::super::super::Repository {
    fn validate_rights(
        &self,
        plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
        write: &crate::commit::CanonicalWrite,
    ) -> Result<(), crate::commit::ExecutionFailure> {
        if !self.is_current_grant_valid(plan.authority_decision_identity) {
            return Err(crate::commit::ExecutionFailure::AuthorityAdapter);
        }
        let rights = self
            .reserved
            .as_ref()
            .ok_or(crate::commit::ExecutionFailure::CanonicalMismatch)?;
        if plan.status_changes[0].artifact_id != rights.artifact {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        if plan.status_changes[0].status
            != neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate
        {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        if plan.epoch.parent() != Some(self.state.active_epoch.identity()) {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        if plan.epoch.identity() != rights.next_epoch {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        if rights.parent_epoch != self.state.active_epoch.identity() {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        if plan.publication.epoch != rights.next_epoch {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        if plan.artifact_writes[0].artifact_id != rights.artifact {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        if plan.artifact_writes[0].content_identity != write.content_identity() {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        if write.artifact_id() != &rights.artifact {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        if write.role()
            != neural_stream_memory_ir_core::admission::EvidenceInputRole::DerivedSummary
        {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        if write.source_role() != neural_stream_memory_ir_core::admission::SourceRole::Model {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        if plan.artifact_writes[0].is_evidence {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        if self.pending.is_some() {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        if self
            .nodes
            .iter()
            .any(|node| node.record.artifact_id == rights.artifact)
        {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        Ok(())
    }

    pub(super) fn validate_candidate(
        &self,
        write: &crate::commit::CanonicalWrite,
    ) -> Result<
        neural_stream_memory_ir_core::summary_zoom::Candidate,
        crate::commit::ExecutionFailure,
    > {
        let invalid = crate::commit::ExecutionFailure::CanonicalMismatch;
        let rights = self.reserved.as_ref().ok_or_else(|| invalid.clone())?;
        let candidate = super::super::super::super::super::lineage::codec::decode_manifest(
            write.manifest(),
            write.content_identity(),
        )
        .map_err(|_| invalid.clone())?;
        self.validate_lineage(rights, &candidate, write)?;
        if rights
            .published_recorded
            .valid_time
            .from
            .is_some_and(|from| candidate.from < from)
        {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        if rights
            .published_recorded
            .valid_time
            .until
            .is_some_and(|until| candidate.until >= until)
        {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        if candidate.policy.digest_bytes() == [0; 32] {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        if candidate.authority != self.config.query_authority_identity {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        super::super::super::super::super::generation::verify_record(
            &candidate,
            candidate
                .generation
                .as_ref()
                .ok_or_else(|| invalid.clone())?,
        )
        .map_err(|_| invalid)?;
        Ok(candidate)
    }

    fn validate_lineage(
        &self,
        rights: &super::super::super::NodeRights,
        candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
        write: &crate::commit::CanonicalWrite,
    ) -> Result<(), crate::commit::ExecutionFailure> {
        // Every merge binds the original immutable E0/E1 source epoch;
        // the repository parent instead advances after each atomic commit.
        let initial = self
            .epochs
            .first()
            .ok_or(crate::commit::ExecutionFailure::CanonicalMismatch)?;
        if candidate.epoch != initial.epoch.identity() {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        if candidate.content != write.content_identity() {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        if candidate.manifest != write.manifest_identity() {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        if candidate
            .generation
            .as_ref()
            .map(|record| record.repository_parent)
            != Some(rights.parent_epoch)
        {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        Ok(())
    }

    pub(super) fn validate_temporal_call(
        &self,
        wall_unix_ns: u128,
    ) -> Result<(), crate::commit::ExecutionFailure> {
        if self.config.temporal_control {
            let actual_call = self
                .model
                .as_ref()
                .and_then(|model| model.observations().last())
                .ok_or(crate::commit::ExecutionFailure::CanonicalMismatch)?;
            if actual_call.call_started_wall_unix_ns as u128 <= self.last_wall_ns {
                return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
            }
            if actual_call.call_completed_wall_unix_ns as u128 > wall_unix_ns {
                return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
            }
        }
        Ok(())
    }
}
