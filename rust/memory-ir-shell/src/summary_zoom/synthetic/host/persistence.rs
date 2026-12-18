//! Commit a bounded canonical batch as one fsynced file, then publish a pointer.

mod admission;
mod atomic;
mod publication;

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct StoredWrite {
    pub(super) parent: [u8; 32],
    pub(super) epoch: [u8; 32],
    pub(super) artifact: String,
    pub(super) admission: [u8; 32],
    pub(super) transaction: [u8; 32],
    pub(super) role: String,
    pub(super) source_role: String,
    pub(super) synthetic_minute: i64,
    pub(super) wall_unix_ns: u128,
    pub(super) content: Vec<u8>,
    pub(super) manifest: Vec<u8>,
}

#[derive(serde::Serialize)]
struct StoredWriteRef<'a> {
    parent: [u8; 32],
    epoch: [u8; 32],
    artifact: &'a str,
    admission: [u8; 32],
    transaction: [u8; 32],
    role: &'static str,
    source_role: &'static str,
    synthetic_minute: i64,
    wall_unix_ns: u128,
    content: &'a [u8],
    manifest: &'a [u8],
}

pub(super) fn filename(epoch: neural_stream_memory_ir_store_core::store::EpochIdentity) -> String {
    format!("commit-{}", super::storage::hex(epoch.content_identity()))
}

pub(super) fn repository_receipt_valid(receipt: &crate::commit::RepositoryReceipt) -> bool {
    let mut unbound = receipt.clone();
    unbound.receipt_blake3.clear();
    serde_json::to_vec(&unbound)
        .is_ok_and(|bytes| receipt.receipt_blake3 == blake3::hash(&bytes).to_hex().as_str())
}

pub(super) fn admission_receipt_valid(receipt: &crate::ingestion::AdmissionReceipt) -> bool {
    let mut unbound = receipt.clone();
    unbound.receipt_blake3.clear();
    serde_json::to_vec(&unbound)
        .is_ok_and(|bytes| receipt.receipt_blake3 == blake3::hash(&bytes).to_hex().as_str())
}

pub(super) fn receipts_match(host: &super::Repository, node: &super::NodeEntry) -> bool {
    let (Some(repository), Some(admission)) = (
        node.repository_receipt.as_ref(),
        node.admission_receipt.as_ref(),
    ) else {
        return false;
    };
    if !repository_receipt_matches(host, node, repository) {
        return false;
    }
    if !admission_binding_matches(node, repository, admission) {
        return false;
    }
    let epoch = super::storage::hex(node.original_epoch.content_identity());
    let admission_file = format!("admission-{epoch}");
    serde_json::to_vec(admission)
        .is_ok_and(|bytes| host.store.matches(&admission_file, &bytes).unwrap_or(false))
}

pub(super) fn repository_receipt_matches(
    host: &super::Repository,
    node: &super::NodeEntry,
    receipt: &crate::commit::RepositoryReceipt,
) -> bool {
    if !repository_binding_matches(host, node, receipt) {
        return false;
    }
    let filename = format!(
        "repository-{}",
        super::storage::hex(node.original_epoch.content_identity())
    );
    serde_json::to_vec(receipt)
        .is_ok_and(|bytes| host.store.matches(&filename, &bytes).unwrap_or(false))
}

pub(super) fn repository_binding_matches(
    host: &super::Repository,
    node: &super::NodeEntry,
    receipt: &crate::commit::RepositoryReceipt,
) -> bool {
    receipt.status == crate::commit::ExecutionStatus::Published
        && receipt.transition_epoch_blake3
            == super::storage::hex(node.original_epoch.content_identity())
        && receipt.parent_epoch_blake3 == super::storage::hex(node.parent_epoch.content_identity())
        && receipt.transaction_blake3
            == super::storage::hex(node.transaction_identity.content_identity())
        && receipt.authority_decision_blake3
            == super::storage::hex(host.config.publication_authority.decision_identity)
        && receipt.transaction_adapter == "neural-stream.synthetic-private-atomic.v1"
        && receipt.publication_adapter.as_deref()
            == Some("neural-stream.synthetic-private-pointer.v1")
        && repository_receipt_valid(receipt)
}

pub(super) fn admission_binding_matches(
    node: &super::NodeEntry,
    repository: &crate::commit::RepositoryReceipt,
    receipt: &crate::ingestion::AdmissionReceipt,
) -> bool {
    receipt.status == crate::ingestion::AdmissionStatus::Published
        && receipt.persisted
        && receipt.admission_blake3 == super::storage::hex(node.admission_identity)
        && receipt.input_blake3 == super::storage::hex(node.record.content_identity)
        && receipt.policy_blake3 == super::storage::hex(node.policy_identity)
        && receipt.authority_decision_blake3 == super::storage::hex(node.authority_identity)
        && receipt.decision == "accept"
        && receipt.repository_receipt_blake3.as_deref() == Some(repository.receipt_blake3.as_str())
        && admission_receipt_valid(receipt)
}

pub(super) fn is_metadata_exact(stored: &StoredWrite, node: &super::NodeEntry) -> bool {
    [
        stored.epoch == node.original_epoch.content_identity().digest_bytes(),
        stored.parent == node.parent_epoch.content_identity().digest_bytes(),
        stored.artifact == node.record.artifact_id.as_str(),
        stored.admission == node.admission_identity.digest_bytes(),
        stored.transaction == node.transaction_identity.content_identity().digest_bytes(),
        stored.role == "derived-summary",
        stored.source_role == "model",
        stored.synthetic_minute == node.recorded.recorded_at,
        stored.wall_unix_ns != 0,
    ]
    .into_iter()
    .all(|is_match| is_match)
}

pub(super) fn is_payload_exact(stored: &StoredWrite, node: &super::NodeEntry) -> bool {
    super::super::super::lineage::codec::digest(&stored.content) == node.record.content_identity
        && super::super::super::lineage::codec::digest(&stored.manifest) == node.manifest_identity
}

pub(super) fn read(
    host: &super::Repository,
    node: &super::NodeEntry,
) -> Result<StoredWrite, super::Error> {
    let bytes = host.store.read(&node.filename)?;
    let stored: StoredWrite = serde_json::from_slice(&bytes)
        .map_err(|_| super::Error::Invalid("canonical batch decode"))?;
    let roundtrip = serde_json::to_vec(&stored)
        .map_err(|_| super::Error::Invalid("canonical batch encoding"))?;
    if roundtrip != bytes {
        return Err(super::Error::Invalid("canonical batch readback mismatch"));
    }
    if !is_metadata_exact(&stored, node) {
        return Err(super::Error::Invalid("canonical batch readback mismatch"));
    }
    if !is_payload_exact(&stored, node) {
        return Err(super::Error::Invalid("canonical batch readback mismatch"));
    }
    Ok(stored)
}

impl super::Repository {
    pub(super) fn verified_state(
        &self,
    ) -> Result<
        neural_stream_memory_ir_store_core::store::RepositoryState,
        crate::commit::ExecutionFailure,
    > {
        if !self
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
            || self.sources.iter().any(|source| {
                !self.source_withdrawal_verified(source)
                    || !self.store.read(&source.filename).is_ok_and(|bytes| {
                        super::super::super::lineage::codec::digest(&bytes)
                            == source.record.content_identity
                    })
            })
            || self
                .nodes
                .iter()
                .any(|node| read(self, node).is_err() || !receipts_match(self, node))
        {
            return Err(crate::commit::ExecutionFailure::LoadState);
        }
        Ok(self.state.clone())
    }
}

impl crate::commit::StatePort for super::Repository {
    fn load_state(
        &mut self,
    ) -> Result<
        neural_stream_memory_ir_store_core::store::RepositoryState,
        crate::commit::ExecutionFailure,
    > {
        self.verified_state()
    }
}
