//! Authoritative complete epoch scans; exact source and published-content readback.

fn read_plan_contains(
    repository: &super::Repository,
    plan: &neural_stream_memory_ir_query_core::query::Plan,
    record: &neural_stream_memory_ir_query_core::query::Record,
) -> bool {
    repository.check_plan(plan)
        && plan
            .filters
            .fields
            .contains(&neural_stream_memory_ir_query_core::query::Field::Content)
        && plan
            .filters
            .fields
            .contains(&neural_stream_memory_ir_query_core::query::Field::Provenance)
        && repository
            .view(plan.epoch)
            .is_some_and(|view| view.records.contains(record))
}

impl crate::query::RepositoryPort for super::Repository {
    fn authoritative_scan(
        &mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
    ) -> Result<crate::query::ScanObservation, crate::query::OperationFailure> {
        if !self.check_plan(plan) {
            return Err(crate::query::OperationFailure::RepositoryAdapter);
        }
        let view = self
            .view(plan.epoch)
            .ok_or(crate::query::OperationFailure::RepositoryAdapter)?;
        if !u32::try_from(view.records.len()).is_ok_and(|count| count <= plan.max_scan_items) {
            return Err(crate::query::OperationFailure::RepositoryAdapter);
        }
        let records = view.records.clone();
        for record in &records {
            if let Some(source) = self
                .sources
                .iter()
                .find(|source| source.record.artifact_id == record.artifact_id)
            {
                if source.record != *record {
                    return Err(crate::query::OperationFailure::RepositoryAdapter);
                }
                let bytes = self
                    .store
                    .read(&source.filename)
                    .map_err(|_| crate::query::OperationFailure::RepositoryAdapter)?;
                if super::super::super::lineage::codec::digest(&bytes) != record.content_identity {
                    return Err(crate::query::OperationFailure::RepositoryAdapter);
                }
            } else if let Some(node) = self
                .nodes
                .iter()
                .find(|node| node.record.artifact_id == record.artifact_id)
            {
                if node.record != *record {
                    return Err(crate::query::OperationFailure::RepositoryAdapter);
                }
                if !super::authority::valid_read(&self.config, &node.current, record) {
                    return Err(crate::query::OperationFailure::RepositoryAdapter);
                }
                if super::persistence::read(self, node).is_err() {
                    return Err(crate::query::OperationFailure::RepositoryAdapter);
                }
                if !super::persistence::receipts_match(self, node) {
                    return Err(crate::query::OperationFailure::RepositoryAdapter);
                }
            } else {
                return Err(crate::query::OperationFailure::RepositoryAdapter);
            }
        }
        Ok(crate::query::ScanObservation {
            binding: neural_stream_memory_ir_query_core::query::Binding::from_plan(plan),
            records,
            adapter_identity: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                *blake3::hash(b"neural-stream.synthetic-private-complete-scan.v1").as_bytes(),
            ),
            complete: true,
        })
    }

    fn accelerated_scan(
        &mut self,
        _: &neural_stream_memory_ir_query_core::query::Plan,
        _: neural_stream_memory_ir_query_core::query::Kind,
    ) -> Result<Option<crate::query::ScanObservation>, crate::query::OperationFailure> {
        Ok(None)
    }
}

impl crate::query::ReceiptPort for super::Repository {
    fn record(
        &mut self,
        receipt: &crate::query::Receipt,
    ) -> Result<(), crate::query::OperationFailure> {
        if receipt.repository_blake3 != super::storage::hex(self.config.repository_identity) {
            return Err(crate::query::OperationFailure::Receipt);
        }
        if receipt.principal_blake3 != super::storage::hex(self.config.principal_identity) {
            return Err(crate::query::OperationFailure::Receipt);
        }
        if receipt.authority_decision_blake3
            != super::storage::hex(self.config.query_authority_identity)
        {
            return Err(crate::query::OperationFailure::Receipt);
        }
        if !receipt.complete {
            return Err(crate::query::OperationFailure::Receipt);
        }
        if receipt.truncated {
            return Err(crate::query::OperationFailure::Receipt);
        }
        let bytes =
            serde_json::to_vec(receipt).map_err(|_| crate::query::OperationFailure::Receipt)?;
        let mut unbound = receipt.clone();
        unbound.receipt_blake3.clear();
        if receipt.receipt_blake3
            != blake3::hash(
                &serde_json::to_vec(&unbound)
                    .map_err(|_| crate::query::OperationFailure::Receipt)?,
            )
            .to_hex()
            .as_str()
        {
            return Err(crate::query::OperationFailure::Receipt);
        }
        let next = self
            .query_count
            .checked_add(1)
            .ok_or(crate::query::OperationFailure::Receipt)?;
        if self
            .store
            .immutable(&format!("query-{next}"), &bytes)
            .is_err()
        {
            // The authoritative scan it records already ran; without this
            // receipt the arm's evidence of it is incomplete.
            self.mark_unwitnessed("query-receipt");
            return Err(crate::query::OperationFailure::Receipt);
        }
        self.query_count = next;
        Ok(())
    }
}

impl crate::summary_zoom::lineage::SourcePort for super::Repository {
    fn read_source<'a>(
        &'a mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
        record: &neural_stream_memory_ir_query_core::query::Record,
        max_bytes: u32,
    ) -> Result<crate::summary_zoom::SourceObservation<'a>, crate::summary_zoom::lineage::Error>
    {
        let unavailable = crate::summary_zoom::lineage::Error::Unavailable;
        if !read_plan_contains(self, plan, record) {
            return Err(unavailable);
        }
        let entry = self
            .sources
            .iter()
            .find(|entry| entry.record == *record)
            .ok_or(unavailable)?;
        if !super::authority::valid_read(&self.config, &entry.current, record) {
            return Err(crate::summary_zoom::lineage::Error::Unavailable);
        }
        if !self.source_withdrawal_verified(entry) {
            return Err(crate::summary_zoom::lineage::Error::Unavailable);
        }
        let bytes = self
            .store
            .read(&entry.filename)
            .map_err(|_| crate::summary_zoom::lineage::Error::Content)?;
        let is_within_limit = u64::try_from(bytes.len()).is_ok_and(|length| {
            length <= u64::from(max_bytes)
                && length
                    <= neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES
        });
        if !is_within_limit {
            return Err(crate::summary_zoom::lineage::Error::Content);
        }
        if super::super::super::lineage::codec::digest(&bytes) != record.content_identity {
            return Err(crate::summary_zoom::lineage::Error::Content);
        }
        self.source_readback = bytes;
        Ok(crate::summary_zoom::SourceObservation {
            epoch: plan.epoch,
            content_identity: record.content_identity,
            bytes: &self.source_readback,
        })
    }
}

impl crate::summary_zoom::lineage::ContentPort for super::Repository {
    fn read_content<'a>(
        &'a mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
        record: &neural_stream_memory_ir_query_core::query::Record,
    ) -> Result<crate::summary_zoom::ContentObservation<'a>, crate::summary_zoom::lineage::Error>
    {
        let unavailable = crate::summary_zoom::lineage::Error::Unavailable;
        if !read_plan_contains(self, plan, record) {
            return Err(unavailable);
        }
        let node = self
            .nodes
            .iter()
            .find(|node| node.record == *record)
            .ok_or(unavailable)?;
        if !super::authority::valid_read(&self.config, &node.current, record) {
            return Err(crate::summary_zoom::lineage::Error::Unavailable);
        }
        let batch = super::persistence::read(self, node)
            .map_err(|_| crate::summary_zoom::lineage::Error::Content)?;
        if !super::persistence::receipts_match(self, node) {
            return Err(crate::summary_zoom::lineage::Error::Content);
        }
        let repository = node
            .repository_receipt
            .as_ref()
            .ok_or(crate::summary_zoom::lineage::Error::Content)?;
        let admission = node
            .admission_receipt
            .as_ref()
            .ok_or(crate::summary_zoom::lineage::Error::Content)?;
        self.content_readback = batch.content;
        self.manifest_readback = batch.manifest;
        Ok(crate::summary_zoom::ContentObservation {
            epoch: node.original_epoch,
            artifact_id: record.artifact_id.clone(),
            content_identity: record.content_identity,
            content: &self.content_readback,
            manifest_identity: node.manifest_identity,
            manifest: &self.manifest_readback,
            role: neural_stream_memory_ir_core::admission::EvidenceInputRole::DerivedSummary,
            source_role: neural_stream_memory_ir_core::admission::SourceRole::Model,
            admission_identity: node.admission_identity,
            admission,
            repository,
        })
    }
}
