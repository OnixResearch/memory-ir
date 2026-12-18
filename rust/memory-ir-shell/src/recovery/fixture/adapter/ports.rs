//! Port implementations of the deterministic recovery adapter harness.
//!
//! Every method below is a simulation. It counts its own calls, returns only
//! configured observations, and never claims a real backup, fence, or
//! failover. All state stays inside the harness owned by the caller.

use crate::commit::ActivePointerPort;
use crate::recovery::ports::{
    BackupPort, CopyPort, FailoverPort, FencingPort, ReceiptPort, ReplicaPort, RestorePort,
};

/// Simulated result of one adapter call.
type PortResult<T> = Result<T, crate::materialization::PortFailure>;

impl BackupPort for super::Harness {
    fn create_backup(
        &mut self,
        _plan: &neural_stream_memory_ir_core::recovery::BackupPlan,
    ) -> PortResult<Option<crate::recovery::ports::BackupObservation>> {
        self.count();
        if matches!(self.config.backup, super::super::sample::Backup::Unobserved) {
            return Ok(None);
        }
        if matches!(self.config.backup, super::super::sample::Backup::Complete) {
            return Ok(Some(self.observation(
                crate::recovery::ports::ObservationClass::DomainStore,
                super::super::sample::verified(2),
            )));
        }
        if matches!(self.config.backup, super::super::sample::Backup::Partial) {
            return Ok(Some(self.observation(
                crate::recovery::ports::ObservationClass::DomainObjectStore,
                super::super::sample::incomplete(),
            )));
        }
        if matches!(
            self.config.backup,
            super::super::sample::Backup::ProviderSnapshot
        ) {
            return Ok(Some(self.observation(
                crate::recovery::ports::ObservationClass::ProviderSnapshot,
                super::super::sample::verified(2),
            )));
        }
        Err(crate::materialization::PortFailure::Unavailable)
    }
}

impl RestorePort for super::Harness {
    fn stage_restore(
        &mut self,
        _request: &crate::recovery::ports::RestoreStageRequest,
    ) -> PortResult<crate::recovery::ports::StagingObservation> {
        self.count();
        if matches!(self.config.staging, super::super::sample::Staging::Failed) {
            return Err(crate::materialization::PortFailure::Unavailable);
        }
        let staged = self.config.staged.unwrap_or_else(super::staged_facts);
        Ok(crate::recovery::ports::StagingObservation {
            staged,
            is_complete: matches!(self.config.staging, super::super::sample::Staging::Complete),
        })
    }
}

impl ReplicaPort for super::Harness {
    fn observe_replica(
        &mut self,
        _replica: neural_stream_memory_ir_core::recovery::ReplicaIdentity,
    ) -> PortResult<neural_stream_memory_ir_core::recovery::ReplicaFacts> {
        self.count();
        Ok(super::super::sample::observation::replica_facts(
            self.config.replica,
        ))
    }
}

impl FencingPort for super::Harness {
    fn fence_writer(
        &mut self,
        writer: neural_stream_memory_ir_core::recovery::WriterIdentity,
    ) -> PortResult<crate::recovery::ports::FencingObservation> {
        self.count();
        if matches!(
            self.config.fencing,
            super::super::sample::Fencing::Unobserved
        ) {
            return Err(crate::materialization::PortFailure::Timeout);
        }
        Ok(crate::recovery::ports::FencingObservation {
            fencing_identity: neural_stream_memory_ir_core::recovery::FencingIdentity::from_content(
                super::super::sample::identity(0x64),
            ),
            writer,
            is_fenced: matches!(self.config.fencing, super::super::sample::Fencing::Fenced),
            observed_at: super::super::sample::now().saturating_sub(100),
            adapter_identity: "fixture.fencing".to_string(),
        })
    }
}

impl FailoverPort for super::Harness {
    fn transition_role(
        &mut self,
        plan: &neural_stream_memory_ir_core::recovery::FailoverPlan,
    ) -> PortResult<crate::recovery::ports::RoleObservation> {
        self.count();
        self.transition_calls = self.transition_calls.saturating_add(1);
        if matches!(
            self.config.transition,
            super::super::sample::Transition::Failed
        ) {
            return Err(crate::materialization::PortFailure::AuthorityRevoked);
        }
        let active_writer = if matches!(
            self.config.transition,
            super::super::sample::Transition::Mismatched
        ) {
            neural_stream_memory_ir_core::recovery::ReplicaIdentity::from_content(
                super::super::sample::identity(0x65),
            )
        } else {
            plan.active_writer
        };
        Ok(crate::recovery::ports::RoleObservation {
            active_writer,
            epoch: plan.epoch,
            is_transitioned: true,
            adapter_identity: "fixture.failover".to_string(),
        })
    }
}

impl CopyPort for super::Harness {
    fn enumerate_copies(
        &mut self,
        _payload: neural_stream_memory_ir_core::recovery::CopyIdentity,
    ) -> PortResult<crate::recovery::ports::CopyEnumeration> {
        self.count();
        Ok(crate::recovery::ports::CopyEnumeration {
            copies: self
                .config
                .copies
                .iter()
                .map(|(facts, _behaviour)| *facts)
                .collect(),
            is_complete: self.config.is_enumeration_complete,
        })
    }

    fn apply_copy(
        &mut self,
        operation: neural_stream_memory_ir_core::recovery::CopyOperation,
        copy: neural_stream_memory_ir_core::recovery::CopyIdentity,
    ) -> PortResult<neural_stream_memory_ir_core::recovery::CopyOutcome> {
        self.count();
        let behaviour = self
            .config
            .copies
            .iter()
            .find(|(facts, _behaviour)| facts.copy_identity.eq(&copy))
            .map(|(_facts, behaviour)| *behaviour)
            .unwrap_or(super::super::sample::CopyBehaviour::Uncertain);
        if matches!(behaviour, super::super::sample::CopyBehaviour::Uncertain) {
            return Ok(neural_stream_memory_ir_core::recovery::CopyOutcome::Uncertain);
        }
        if matches!(behaviour, super::super::sample::CopyBehaviour::Retains) {
            return Ok(
                neural_stream_memory_ir_core::recovery::CopyOutcome::Retained {
                    retention: super::super::sample::schedule(),
                },
            );
        }
        if matches!(
            operation,
            neural_stream_memory_ir_core::recovery::CopyOperation::Purge
        ) {
            return Ok(neural_stream_memory_ir_core::recovery::CopyOutcome::Purged);
        }
        if matches!(
            operation,
            neural_stream_memory_ir_core::recovery::CopyOperation::Withdraw
        ) {
            return Ok(neural_stream_memory_ir_core::recovery::CopyOutcome::Withdrawn);
        }
        debug_assert!(matches!(
            operation,
            neural_stream_memory_ir_core::recovery::CopyOperation::EnforceRetention
        ));
        Ok(
            neural_stream_memory_ir_core::recovery::CopyOutcome::Retained {
                retention: super::super::sample::schedule(),
            },
        )
    }
}

impl ActivePointerPort for super::Harness {
    fn publish_active(
        &mut self,
        request: neural_stream_memory_ir_store_core::store::PublicationRequest,
    ) -> Result<crate::commit::PointerObservation, crate::commit::ExecutionFailure> {
        self.count();
        self.publication_calls = self.publication_calls.saturating_add(1);
        let is_published = matches!(
            self.config.publication,
            super::super::sample::Publication::Published
        );
        let phase = if is_published {
            neural_stream_memory_ir_store_core::store::ObservedPhase::Published
        } else {
            neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationUncertain
        };
        Ok(crate::commit::PointerObservation {
            epoch: request.epoch,
            phase,
            adapter_identity: "fixture.active-pointer".to_string(),
            durability_observed: is_published,
        })
    }
}

impl ReceiptPort for super::Harness {
    fn prior_receipt(
        &mut self,
        idempotency: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> PortResult<Option<crate::recovery::evidence::Receipt>> {
        self.count();
        let expected = crate::recovery::evidence::identity_hex(idempotency);
        Ok(self
            .receipts
            .iter()
            .find(|receipt| receipt.idempotency_blake3.eq(&expected))
            .cloned())
    }

    fn record_receipt(&mut self, receipt: &crate::recovery::evidence::Receipt) -> PortResult<()> {
        self.count();
        self.receipts.push(receipt.clone());
        Ok(())
    }
}
