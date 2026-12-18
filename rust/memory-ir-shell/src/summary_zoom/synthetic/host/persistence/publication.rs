use super::*;

impl super::super::Repository {
    pub(super) fn is_current_grant_valid(
        &self,
        decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> bool {
        let facts = self.config.publication_authority;
        facts.decision_identity == decision
            && facts.observed_at <= self.config.current_minute
            && facts.valid_until > self.config.current_minute
            && facts.can_commit
            && facts.can_publish
    }

    pub(super) fn is_current_authority_valid(
        &self,
        plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
    ) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|node| node.original_epoch == plan.epoch.identity())
            && self.is_current_grant_valid(plan.authority_decision_identity)
    }
}

impl crate::commit::AuthorityPort for super::super::Repository {
    fn current_authority(
        &mut self,
        plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
    ) -> Result<crate::commit::AuthorityObservation, crate::commit::ExecutionFailure> {
        let facts = self.config.publication_authority;
        self.is_current_authority_valid(plan)
            .then_some(())
            .ok_or(crate::commit::ExecutionFailure::AuthorityAdapter)?;
        Ok(crate::commit::AuthorityObservation {
            facts,
            binding_identity: "neural-stream.synthetic-reviewed-public-grant.v1".to_owned(),
            current_time: self.config.current_minute,
        })
    }
}

impl crate::commit::ActivePointerPort for super::super::Repository {
    fn publish_active(
        &mut self,
        request: neural_stream_memory_ir_store_core::store::PublicationRequest,
    ) -> Result<crate::commit::PointerObservation, crate::commit::ExecutionFailure> {
        let node = self
            .pending
            .as_ref()
            .ok_or(crate::commit::ExecutionFailure::PublicationAdapter)?;
        if node.original_epoch != request.epoch {
            return Err(crate::commit::ExecutionFailure::PublicationAdapter);
        }
        if !self.is_current_grant_valid(request.authority_decision_identity) {
            return Err(crate::commit::ExecutionFailure::PublicationAdapter);
        }
        let next = self
            .state
            .retained_epochs
            .iter()
            .copied()
            .find(|epoch| epoch.identity() == request.epoch)
            .ok_or(crate::commit::ExecutionFailure::PublicationAdapter)?;
        if read(self, node).is_err() {
            return Err(crate::commit::ExecutionFailure::PublicationAdapter);
        }
        let pointer = request.epoch.content_identity().digest_bytes();
        self.store
            .replace("active", &pointer)
            .map_err(|_| crate::commit::ExecutionFailure::PublicationAdapter)?;
        if !self.store.matches("active", &pointer).unwrap_or(false) {
            return Err(crate::commit::ExecutionFailure::PublicationObservationMismatch);
        }
        // The pointer moved and reads back: in-memory state follows it at
        // once, so no later failure can leave the two disagreeing.
        let before = self.state.active_epoch;
        self.state
            .retained_epochs
            .retain(|epoch| epoch.identity() != request.epoch);
        self.state.retained_epochs.push(before);
        self.state.active_epoch = next;
        if let Some(published) = self.pending.take() {
            self.nodes.push(published);
        }
        self.witness_effect("active-pointer", request.epoch);
        Ok(crate::commit::PointerObservation {
            epoch: request.epoch,
            phase: neural_stream_memory_ir_store_core::store::ObservedPhase::Published,
            adapter_identity: "neural-stream.synthetic-private-pointer.v1".to_owned(),
            durability_observed: true,
        })
    }
}

impl crate::commit::ReceiptPort for super::super::Repository {
    fn record_receipt(
        &mut self,
        receipt: &crate::commit::RepositoryReceipt,
    ) -> Result<(), crate::commit::ExecutionFailure> {
        let node = self
            .nodes
            .last()
            .ok_or(crate::commit::ExecutionFailure::ReceiptAdapter)?;
        let original_epoch = node.original_epoch;
        let epoch = super::super::storage::hex(original_epoch.content_identity());
        if node.repository_receipt.is_some() {
            return Err(crate::commit::ExecutionFailure::ReceiptAdapter);
        }
        if !repository_binding_matches(self, node, receipt) {
            return Err(crate::commit::ExecutionFailure::ReceiptAdapter);
        }
        let bytes = serde_json::to_vec(receipt)
            .map_err(|_| crate::commit::ExecutionFailure::ReceiptProjection)?;
        if self
            .store
            .immutable(&format!("repository-{epoch}"), &bytes)
            .is_err()
        {
            // The publication it records happened; without this receipt
            // the arm's evidence of it is incomplete.
            self.mark_unwitnessed("repository-receipt");
            return Err(crate::commit::ExecutionFailure::ReceiptAdapter);
        }
        // Written and read back: the node holds its receipt before anything
        // else can fail.
        if let Some(node) = self.nodes.last_mut() {
            node.repository_receipt = Some(receipt.clone());
        }
        self.witness_effect("repository-receipt", original_epoch);
        Ok(())
    }
}
