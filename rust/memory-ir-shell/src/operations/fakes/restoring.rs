//! Controlled fakes behind the archived recovery contract's restore and fencing ports.

/// Fake isolated-restore host: staging, active-pointer publication, and receipts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Restorer {
    /// Whether isolated staging completes.
    pub is_staging_complete: bool,
    /// Recovery receipts recorded through the archived contract.
    pub receipts: Vec<crate::recovery::Receipt>,
    /// Receipt writes still to fail, recording nothing, before writes succeed.
    pub failing_record_count: u32,
    /// Active-pointer publications performed.
    pub publication_count: u32,
    /// Last published epoch, when one was published.
    pub active_epoch: Option<neural_stream_memory_ir_store_core::store::EpochIdentity>,
}

impl Restorer {
    /// Host whose isolated staging completes.
    #[must_use]
    pub const fn completing() -> Self {
        Self {
            is_staging_complete: true,
            receipts: Vec::new(),
            failing_record_count: 0,
            publication_count: 0,
            active_epoch: None,
        }
    }
}

/// Staged facts matching the frozen restore binding.
#[must_use]
pub const fn staged() -> neural_stream_memory_ir_core::recovery::StagedRestore {
    neural_stream_memory_ir_core::recovery::StagedRestore {
        content_identity: super::super::id(0x11),
        graph_identity: super::super::id(0x12),
        history_identity: super::super::id(0x13),
        policy_identity: super::super::id(0x41),
        is_isolated: true,
        targets_active_repository: false,
        retention: neural_stream_memory_ir_core::recovery::RetentionClass::Scheduled {
            expires_at: 8_000,
        },
        corruption: neural_stream_memory_ir_core::recovery::CorruptionControl {
            injected: 2,
            detected: 2,
            missing_edges: 0,
        },
    }
}

impl crate::recovery::RestorePort for Restorer {
    fn stage_restore(
        &mut self,
        _request: &crate::recovery::RestoreStageRequest,
    ) -> Result<crate::recovery::StagingObservation, crate::materialization::PortFailure> {
        Ok(crate::recovery::StagingObservation {
            staged: staged(),
            is_complete: self.is_staging_complete,
        })
    }
}

impl crate::commit::ActivePointerPort for Restorer {
    fn publish_active(
        &mut self,
        request: neural_stream_memory_ir_store_core::store::PublicationRequest,
    ) -> Result<crate::commit::PointerObservation, crate::commit::ExecutionFailure> {
        self.publication_count = self.publication_count.saturating_add(1);
        self.active_epoch = Some(request.epoch);
        Ok(crate::commit::PointerObservation {
            epoch: request.epoch,
            phase: neural_stream_memory_ir_store_core::store::ObservedPhase::Published,
            adapter_identity: "fake.operations.active-pointer".to_string(),
            durability_observed: true,
        })
    }
}

impl crate::recovery::ReceiptPort for Restorer {
    fn prior_receipt(
        &mut self,
        idempotency: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<Option<crate::recovery::Receipt>, crate::materialization::PortFailure> {
        let expected = super::super::hex(idempotency);
        Ok(self
            .receipts
            .iter()
            .find(|receipt| receipt.idempotency_blake3.eq(&expected))
            .cloned())
    }

    fn record_receipt(
        &mut self,
        receipt: &crate::recovery::Receipt,
    ) -> Result<(), crate::materialization::PortFailure> {
        if self.failing_record_count > 0 {
            self.failing_record_count = self.failing_record_count.saturating_sub(1);
            return Err(crate::materialization::PortFailure::Unavailable);
        }
        self.receipts.push(receipt.clone());
        Ok(())
    }
}

/// Fake writer-fencing adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Fencer {
    /// Whether the adapter observes the writer stop accepting writes.
    pub is_fence_observed: bool,
    /// Fencing requests received.
    pub request_count: u32,
}

impl crate::recovery::FencingPort for Fencer {
    fn fence_writer(
        &mut self,
        writer: neural_stream_memory_ir_core::recovery::WriterIdentity,
    ) -> Result<crate::recovery::FencingObservation, crate::materialization::PortFailure> {
        self.request_count = self.request_count.saturating_add(1);
        Ok(crate::recovery::FencingObservation {
            fencing_identity: neural_stream_memory_ir_core::recovery::FencingIdentity::from_content(
                super::super::id(0x64),
            ),
            writer,
            is_fenced: self.is_fence_observed,
            observed_at: 4_000,
            adapter_identity: "fake.operations.fencing".to_string(),
        })
    }
}
