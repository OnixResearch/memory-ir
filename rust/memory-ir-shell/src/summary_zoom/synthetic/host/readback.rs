use super::*;

impl Repository {
    /// Current epoch of the observed active pointer.
    pub fn active_epoch(&self) -> neural_stream_memory_ir_store_core::store::EpochIdentity {
        self.state.active_epoch.identity()
    }
    /// Recorded repository receipts, including original admission linkage.
    pub fn repository_receipts(&self) -> Vec<crate::commit::RepositoryReceipt> {
        self.nodes
            .iter()
            .filter_map(|node| node.repository_receipt.clone())
            .collect()
    }
    /// Recorded post-publication evidence-input receipts.
    pub fn admission_receipts(&self) -> Vec<crate::ingestion::AdmissionReceipt> {
        self.nodes
            .iter()
            .filter_map(|node| node.admission_receipt.clone())
            .collect()
    }

    /// Count repository receipts with original canonical bytes and file readback.
    pub fn repository_receipts_count(&self) -> u32 {
        self.nodes
            .iter()
            .filter(|node| {
                let Some(receipt) = node.repository_receipt.as_ref() else {
                    return false;
                };
                persistence::read(self, node).is_ok()
                    && persistence::repository_receipt_matches(self, node, receipt)
            })
            .count() as u32
    }

    /// Count admission receipts linked to observed published repository receipts.
    pub fn admission_receipts_count(&self) -> u32 {
        self.nodes
            .iter()
            .filter(|node| {
                persistence::read(self, node).is_ok() && persistence::receipts_match(self, node)
            })
            .count() as u32
    }

    pub(super) fn view(
        &self,
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    ) -> Option<&EpochView> {
        self.epochs
            .iter()
            .find(|item| item.epoch.identity() == epoch)
    }

    pub(super) fn source_withdrawal_verified(&self, source: &SourceEntry) -> bool {
        source
            .withdrawal
            .as_ref()
            .is_none_or(|(name, bytes)| self.store.matches(name, bytes).unwrap_or(false))
    }

    pub(super) fn epoch_chain_verified(
        &self,
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    ) -> bool {
        let Some(position) = self
            .epochs
            .iter()
            .position(|view| view.epoch.identity() == epoch)
        else {
            return false;
        };
        self.epochs[..=position].iter().all(|view| {
            view.transition
                .as_ref()
                .is_none_or(|(name, bytes)| self.store.matches(name, bytes).unwrap_or(false))
        })
    }

    pub(super) fn check_plan(
        &self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
    ) -> bool {
        plan.repository_identity == self.config.repository_identity
            && plan.principal_identity == self.config.principal_identity
            && plan.policy_identity == self.config.query_policy_identity
            && plan.authority_decision_identity == self.config.query_authority_identity
            && plan.filters.scope == self.config.scope
            && plan.filters.sensitivity_ceiling
                == neural_stream_memory_ir_contracts_core::Sensitivity::Public
            && self.view(plan.epoch).is_some_and(|view| {
                usize::try_from(plan.max_scan_items).is_ok_and(|bound| bound >= view.records.len())
            })
            && (self.config.current_minute == CURRENT_MINUTE
                || self.config.temporal_control && matches!(self.config.current_minute, 6 | 14))
            && self
                .store
                .matches(
                    "active",
                    &self
                        .state
                        .active_epoch
                        .identity()
                        .content_identity()
                        .digest_bytes(),
                )
                .unwrap_or(false)
            && self.epoch_chain_verified(plan.epoch)
            && self.initial_graph_verified()
    }
}
