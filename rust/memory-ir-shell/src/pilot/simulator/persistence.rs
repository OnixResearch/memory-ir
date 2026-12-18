//! Repository, publication, and admission-receipt ports on the shared host.

/// Frozen repository authority used by admission persistence, commit, and rollback.
pub const fn repository_authority() -> neural_stream_memory_ir_store_core::store::AuthorityFacts {
    neural_stream_memory_ir_store_core::store::AuthorityFacts {
        decision_identity: super::super::id(0x48),
        can_commit: true,
        can_publish: true,
        can_rollback: true,
        observed_at: 100,
        valid_until: 200,
    }
}

/// Frozen repository policy.
pub const fn repository_policy() -> neural_stream_memory_ir_store_core::store::RepositoryPolicy {
    neural_stream_memory_ir_store_core::store::RepositoryPolicy {
        policy_identity: super::super::id(0x40),
        max_artifact_writes: 8,
        max_edge_changes: 8,
        max_status_changes: 8,
        max_events: 8,
        max_retained_epochs: 16,
        max_artifacts: 32,
        max_prior_outcomes: 8,
    }
}

pub(super) fn artifact(
    name: &str,
    byte: u8,
    is_evidence: bool,
) -> Result<neural_stream_memory_ir_store_core::store::ArtifactRecord, super::super::Error> {
    Ok(neural_stream_memory_ir_store_core::store::ArtifactRecord {
        artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(name)
            .map_err(|_error| super::super::Error::Fixture("artifact identity"))?,
        content_identity: super::super::id(byte),
        is_evidence,
    })
}

pub(super) fn initial_state(
    artifacts: Vec<neural_stream_memory_ir_store_core::store::ArtifactRecord>,
) -> neural_stream_memory_ir_store_core::store::RepositoryState {
    neural_stream_memory_ir_store_core::store::RepositoryState {
        active_epoch: neural_stream_memory_ir_store_core::store::Epoch::bind(
            super::super::epoch(2),
            Some(super::super::epoch(1)),
            super::super::id(3),
            super::super::id(4),
            super::super::id(5),
        ),
        retained_epochs: vec![neural_stream_memory_ir_store_core::store::Epoch::bind(
            super::super::epoch(1),
            None,
            super::super::id(6),
            super::super::id(7),
            super::super::id(8),
        )],
        artifacts,
        prior_outcomes: Vec::new(),
    }
}

impl crate::commit::StatePort for super::Host {
    fn load_state(
        &mut self,
    ) -> Result<
        neural_stream_memory_ir_store_core::store::RepositoryState,
        crate::commit::ExecutionFailure,
    > {
        Ok(self.state.clone())
    }
}

impl crate::commit::AtomicCommitPort for super::Host {
    fn commit_atomically(
        &mut self,
        plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
        canonical: &[crate::commit::CanonicalWrite],
    ) -> Result<crate::commit::AtomicObservation, crate::commit::ExecutionFailure> {
        if !canonical.is_empty() {
            return Err(crate::commit::ExecutionFailure::CanonicalMismatch);
        }
        Ok(self.observe_commit(plan))
    }
}

impl crate::commit::AuthorityPort for super::Host {
    fn current_authority(
        &mut self,
        _plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
    ) -> Result<crate::commit::AuthorityObservation, crate::commit::ExecutionFailure> {
        Ok(self.observe_authority())
    }
}

impl crate::commit::ActivePointerPort for super::Host {
    fn publish_active(
        &mut self,
        request: neural_stream_memory_ir_store_core::store::PublicationRequest,
    ) -> Result<crate::commit::PointerObservation, crate::commit::ExecutionFailure> {
        Ok(self.observe_publication(request))
    }
}

impl super::Host {
    /// Apply one planned transaction unless the atomic adapter is faulted.
    pub(super) fn observe_commit(
        &mut self,
        plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
    ) -> crate::commit::AtomicObservation {
        let mut phases = vec![neural_stream_memory_ir_store_core::store::ObservedPhase::Prepared];
        if self.fault == super::Fault::AtomicFails {
            phases
                .push(neural_stream_memory_ir_store_core::store::ObservedPhase::FailedBeforeCommit);
        } else {
            phases.push(neural_stream_memory_ir_store_core::store::ObservedPhase::Committed);
            let mut visible = self.active_artifacts();
            visible.extend(plan.artifact_writes.clone());
            self.visible.push((plan.epoch.identity(), visible));
            self.state.artifacts.extend(plan.artifact_writes.clone());
            self.state.retained_epochs.push(plan.epoch);
            debug_assert!(
                self.visible
                    .iter()
                    .any(|entry| entry.0 == plan.epoch.identity())
            );
            debug_assert_eq!(
                self.state
                    .retained_epochs
                    .last()
                    .map(|retained| retained.identity()),
                Some(plan.epoch.identity())
            );
            self.effects.memory_write_count = self.effects.memory_write_count.saturating_add(1);
            self.charge();
        }
        crate::commit::AtomicObservation {
            transaction_identity: plan.transaction_identity,
            transition_epoch: plan.epoch.identity(),
            phases,
            adapter_identity: super::super::wiring::ADAPTERS[0].1.to_string(),
            canonical_content: Vec::new(),
            canonical_manifests: Vec::new(),
        }
    }

    /// Current repository authority; publication authority has lapsed under its fault.
    pub(super) fn observe_authority(&self) -> crate::commit::AuthorityObservation {
        let current_time = if self.fault == super::Fault::PublicationAuthorityExpired {
            250
        } else {
            150
        };
        crate::commit::AuthorityObservation {
            facts: repository_authority(),
            binding_identity: super::super::wiring::ADAPTERS[4].1.to_string(),
            current_time,
        }
    }

    /// Publish one retained epoch unless the pointer rename is observed without durability.
    pub(super) fn observe_publication(
        &mut self,
        request: neural_stream_memory_ir_store_core::store::PublicationRequest,
    ) -> crate::commit::PointerObservation {
        let is_durable = self.fault != super::Fault::PublicationUncertain;
        let phase = if is_durable {
            neural_stream_memory_ir_store_core::store::ObservedPhase::Published
        } else {
            neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationUncertain
        };
        let target = self
            .state
            .retained_epochs
            .iter()
            .copied()
            .find(|epoch| epoch.identity() == request.epoch);
        if let (true, Some(epoch)) = (is_durable, target) {
            let previous = self.state.active_epoch;
            self.state
                .retained_epochs
                .retain(|retained| retained.identity() != epoch.identity());
            self.state.retained_epochs.push(previous);
            self.state.active_epoch = epoch;
            debug_assert!(
                self.state
                    .retained_epochs
                    .iter()
                    .all(|kept| kept.identity() != epoch.identity())
            );
            debug_assert_eq!(self.state.active_epoch.identity(), request.epoch);
            self.effects.publication_count = self.effects.publication_count.saturating_add(1);
            self.charge();
        }
        crate::commit::PointerObservation {
            epoch: request.epoch,
            phase,
            adapter_identity: super::super::wiring::ADAPTERS[7].1.to_string(),
            durability_observed: is_durable,
        }
    }
}

impl crate::commit::ReceiptPort for super::Host {
    fn record_receipt(
        &mut self,
        receipt: &crate::commit::RepositoryReceipt,
    ) -> Result<(), crate::commit::ExecutionFailure> {
        self.repository_receipts.push(receipt.clone());
        Ok(())
    }
}

impl crate::ingestion::QuarantinePort for super::Host {
    fn quarantine(
        &mut self,
        plan: &neural_stream_memory_ir_core::admission::QuarantinePlan,
    ) -> Result<crate::ingestion::QuarantineObservation, crate::ingestion::OperationFailure> {
        Ok(crate::ingestion::QuarantineObservation {
            admission_identity: plan.admission_identity,
            content_identity: plan.content_identity,
            quarantine_identity: super::super::bind(
                "neural-stream.pilot-quarantine.v1",
                &[plan.admission_identity],
            ),
            adapter_identity: super::super::wiring::ADAPTERS[0].1.to_string(),
            stored: true,
            retrieval_exposed: false,
        })
    }
}

impl crate::ingestion::RedactionPort for super::Host {
    fn redact(
        &mut self,
        _command: &neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
        _quarantine: &crate::ingestion::QuarantineObservation,
    ) -> Result<crate::ingestion::RedactionObservation, crate::ingestion::OperationFailure> {
        Err(crate::ingestion::OperationFailure::Fixture)
    }
}

impl crate::ingestion::AdmissionReceiptPort for super::Host {
    fn record_admission_receipt(
        &mut self,
        receipt: &crate::ingestion::AdmissionReceipt,
    ) -> Result<(), crate::ingestion::OperationFailure> {
        self.admission_receipts.push(receipt.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    // Publication authority is rechecked at the fault's expired time.
    fn expired_publication_authority_reports_expiry_time() -> Result<(), crate::pilot::Error> {
        let root = crate::pilot::compose(&crate::pilot::declaration())?;
        let mut host = super::super::Host::new(root.composition())?;
        host.fault = super::super::Fault::PublicationAuthorityExpired;
        assert_eq!(host.observe_authority().current_time, 250);
        Ok(())
    }

    #[test]
    // A published repository receipt corresponds to one observed publication.
    fn successful_path_counts_published_receipts() -> Result<(), crate::pilot::Error> {
        let mut root = crate::pilot::compose(&crate::pilot::declaration())?;
        let _run = crate::pilot::run_path(&mut root, crate::pilot::Control::None)?;
        let published = root
            .host
            .repository_receipts
            .iter()
            .filter(|receipt| receipt.status == crate::commit::ExecutionStatus::Published)
            .count();
        assert_eq!(root.host.effects.publication_count as usize, published);
        Ok(())
    }

    #[test]
    // Quarantined evidence is stored without exposing it to retrieval.
    fn quarantine_observation_withholds_retrieval() -> Result<(), crate::pilot::Error> {
        let root = crate::pilot::compose(&crate::pilot::declaration())?;
        let mut host = super::super::Host::new(root.composition())?;
        let plan = neural_stream_memory_ir_core::admission::QuarantinePlan {
            admission_identity: crate::pilot::id(1),
            content_identity: crate::pilot::id(2),
            source_identity: crate::pilot::id(3),
            action: neural_stream_memory_ir_core::admission::QuarantineAction::QuarantineOnly,
            event: neural_stream_memory_ir_core::admission::Event::Quarantined,
        };
        let observed = crate::ingestion::QuarantinePort::quarantine(&mut host, &plan)
            .map_err(|_error| crate::pilot::Error::Fixture("quarantine observation"))?;
        assert!(!observed.retrieval_exposed);
        Ok(())
    }

    #[test]
    // Every accepted evidence item retains its admission receipt.
    fn successful_path_records_all_admission_receipts() -> Result<(), crate::pilot::Error> {
        let mut root = crate::pilot::compose(&crate::pilot::declaration())?;
        let _run = crate::pilot::run_path(&mut root, crate::pilot::Control::None)?;
        assert_eq!(root.host.admission_receipts.len(), 3);
        Ok(())
    }
}
