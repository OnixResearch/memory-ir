use super::*;

impl crate::ingestion::QuarantinePort for super::super::Repository {
    fn quarantine(
        &mut self,
        _: &neural_stream_memory_ir_core::admission::QuarantinePlan,
    ) -> Result<crate::ingestion::QuarantineObservation, crate::ingestion::OperationFailure> {
        Err(crate::ingestion::OperationFailure::QuarantineAdapter)
    }
}

impl crate::ingestion::RedactionPort for super::super::Repository {
    fn redact(
        &mut self,
        _: &neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
        _: &crate::ingestion::QuarantineObservation,
    ) -> Result<crate::ingestion::RedactionObservation, crate::ingestion::OperationFailure> {
        Err(crate::ingestion::OperationFailure::RedactionAdapter)
    }
}

impl crate::ingestion::AdmissionReceiptPort for super::super::Repository {
    fn record_admission_receipt(
        &mut self,
        receipt: &crate::ingestion::AdmissionReceipt,
    ) -> Result<(), crate::ingestion::OperationFailure> {
        let node = self
            .nodes
            .last()
            .ok_or(crate::ingestion::OperationFailure::ReceiptAdapter)?;
        let repository = node
            .repository_receipt
            .as_ref()
            .ok_or(crate::ingestion::OperationFailure::ReceiptAdapter)?;
        if !repository_receipt_matches(self, node, repository) {
            return Err(crate::ingestion::OperationFailure::ReceiptAdapter);
        }
        if node.admission_receipt.is_some() {
            return Err(crate::ingestion::OperationFailure::ReceiptAdapter);
        }
        if !admission_binding_matches(node, repository, receipt) {
            return Err(crate::ingestion::OperationFailure::ReceiptAdapter);
        }
        let original_epoch = node.original_epoch;
        let filename = format!(
            "admission-{}",
            super::super::storage::hex(original_epoch.content_identity())
        );
        let started = crate::summary_zoom::synthetic::clock::monotonic_now()
            .map_err(|_| crate::ingestion::OperationFailure::ReceiptAdapter)?;
        let bytes = serde_json::to_vec(receipt)
            .map_err(|_| crate::ingestion::OperationFailure::ReceiptAdapter)?;
        if self.store.immutable(&filename, &bytes).is_err() {
            // The admission it records happened; without this receipt the
            // arm's evidence of it is incomplete.
            self.mark_unwitnessed("admission-receipt");
            return Err(crate::ingestion::OperationFailure::ReceiptAdapter);
        }
        // Written and read back: the node holds its receipt before anything
        // else can fail.
        if let Some(node) = self.nodes.last_mut() {
            node.admission_receipt = Some(receipt.clone());
        }
        self.witness_effect("admission-receipt", original_epoch);
        // The write's duration witnesses it too; if it cannot be measured,
        // the arm is invalid rather than the recorded receipt reported failed.
        match crate::summary_zoom::synthetic::clock::elapsed_since(started)
            .ok()
            .and_then(|elapsed| {
                self.admission_receipt_wall_ns
                    .checked_add(elapsed.as_nanos())
            }) {
            Some(total) => self.admission_receipt_wall_ns = total,
            None => self.mark_unwitnessed("admission-receipt"),
        }
        Ok(())
    }
}
