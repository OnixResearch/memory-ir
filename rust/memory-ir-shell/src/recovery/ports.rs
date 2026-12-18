//! Shell-owned recovery ports and observed adapter results.
//!
//! Ports return observations only. A port failure can leave an unknown
//! outcome, so the shell never converts one into a successful copy, a fenced
//! writer, or a deleted payload. Storage, cloud, protocol, key-provider, and
//! snapshot types stay outside this crate's domain boundary: an adapter must
//! map its own object into the domain identities below before the shell will
//! use it.

/// Observed class of one backup adapter completion.
///
/// Only domain classes may enter recovery policy. A provider snapshot object
/// must be mapped by its adapter first and never reaches the domain core.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ObservationClass {
    /// A repository-owned durable store.
    DomainStore,
    /// A repository-owned object store.
    DomainObjectStore,
    /// An unmapped infrastructure snapshot object.
    ProviderSnapshot,
}

impl ObservationClass {
    /// Return whether this observation class is a mapped domain class.
    #[must_use]
    pub const fn is_domain(&self) -> bool {
        !matches!(self, Self::ProviderSnapshot)
    }

    /// Return the stable label of this observation class.
    #[must_use]
    pub const fn label(&self) -> &'static str {
        match self {
            Self::DomainStore => "domain-store",
            Self::DomainObjectStore => "domain-object-store",
            Self::ProviderSnapshot => "provider-snapshot",
        }
    }
}

/// Observed completion of one backup adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BackupObservation {
    /// Backup identity observed by the adapter.
    pub backup_identity: neural_stream_memory_ir_core::recovery::BackupIdentity,
    /// Exact adapter identity.
    pub adapter_identity: String,
    /// Observed class of the completion.
    pub observation_class: ObservationClass,
    /// Instant at which the adapter observed completion.
    pub created_at: i64,
    /// Observed integrity results.
    pub integrity: neural_stream_memory_ir_core::recovery::IntegrityFacts,
    /// Observed stored byte count.
    pub observed_bytes: u64,
}

/// Exact request for one isolated staging restore.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RestoreStageRequest {
    /// Backup whose payload is staged.
    pub backup_identity: neural_stream_memory_ir_core::recovery::BackupIdentity,
    /// Epoch the backup binds.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Exact adapter identity.
    pub adapter_identity: String,
    /// Reviewed staging policy identity.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Observed terminal result of one staging restore.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StagingObservation {
    /// Observed facts of the staged copy.
    pub staged: neural_stream_memory_ir_core::recovery::StagedRestore,
    /// Whether the adapter observed the staging complete.
    pub is_complete: bool,
}

/// Observed fencing result for one writer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FencingObservation {
    /// Exact observed fencing identity.
    pub fencing_identity: neural_stream_memory_ir_core::recovery::FencingIdentity,
    /// Writer the adapter attempted to fence.
    pub writer: neural_stream_memory_ir_core::recovery::WriterIdentity,
    /// Whether the adapter observed the writer stop accepting writes.
    pub is_fenced: bool,
    /// Instant at which the adapter observed the result.
    pub observed_at: i64,
    /// Exact adapter identity.
    pub adapter_identity: String,
}

/// Observed enumeration of the in-scope copies of one payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CopyEnumeration {
    /// Enumerated in-scope copies, without any observed outcome. An
    /// enumeration that reports an outcome is refused.
    pub copies: Vec<neural_stream_memory_ir_core::recovery::CopyFacts>,
    /// Whether the adapter independently observed that `copies` names every
    /// in-scope copy. A listing that merely returned entries is not this
    /// observation, and no complete-deletion claim is made without it.
    pub is_complete: bool,
}

/// Observed result of one role transition.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoleObservation {
    /// Replica that became the single writer.
    pub active_writer: neural_stream_memory_ir_core::recovery::ReplicaIdentity,
    /// Epoch the new writer holds.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Whether the adapter observed the transition complete.
    pub is_transitioned: bool,
    /// Exact adapter identity.
    pub adapter_identity: String,
}

/// Create one backup copy through an owned adapter.
pub trait BackupPort {
    /// Report only observed completion facts. Absent completion returns `None`.
    fn create_backup(
        &mut self,
        plan: &neural_stream_memory_ir_core::recovery::BackupPlan,
    ) -> Result<Option<BackupObservation>, crate::materialization::PortFailure>;
}

/// Restore one backup into isolated staging through an owned adapter.
pub trait RestorePort {
    /// Stage the copy in isolation. This call never publishes an epoch.
    fn stage_restore(
        &mut self,
        request: &RestoreStageRequest,
    ) -> Result<StagingObservation, crate::materialization::PortFailure>;
}

/// Read the observed facts of one replica through an owned adapter.
pub trait ReplicaPort {
    /// Return only observed replica facts.
    fn observe_replica(
        &mut self,
        replica: neural_stream_memory_ir_core::recovery::ReplicaIdentity,
    ) -> Result<
        neural_stream_memory_ir_core::recovery::ReplicaFacts,
        crate::materialization::PortFailure,
    >;
}

/// Fence one prior writer through an owned adapter.
pub trait FencingPort {
    /// Report the observed fencing result for exactly this writer.
    fn fence_writer(
        &mut self,
        writer: neural_stream_memory_ir_core::recovery::WriterIdentity,
    ) -> Result<FencingObservation, crate::materialization::PortFailure>;
}

/// Perform one idempotent role transition through an owned adapter.
pub trait FailoverPort {
    /// Report the observed role transition. A failure is never a new writer.
    fn transition_role(
        &mut self,
        plan: &neural_stream_memory_ir_core::recovery::FailoverPlan,
    ) -> Result<RoleObservation, crate::materialization::PortFailure>;
}

/// Enumerate and act on every in-scope backup and replica copy.
pub trait CopyPort {
    /// Enumerate in-scope copies without observing any outcome, and report
    /// whether that enumeration was observed complete.
    fn enumerate_copies(
        &mut self,
        payload: neural_stream_memory_ir_core::recovery::CopyIdentity,
    ) -> Result<CopyEnumeration, crate::materialization::PortFailure>;

    /// Apply one operation to one enumerated copy and report the observation.
    fn apply_copy(
        &mut self,
        operation: neural_stream_memory_ir_core::recovery::CopyOperation,
        copy: neural_stream_memory_ir_core::recovery::CopyIdentity,
    ) -> Result<
        neural_stream_memory_ir_core::recovery::CopyOutcome,
        crate::materialization::PortFailure,
    >;
}

/// Read prior receipts and persist one new receipt.
pub trait ReceiptPort {
    /// Return the exact prior receipt for this retry identity, when one exists.
    fn prior_receipt(
        &mut self,
        idempotency: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<Option<super::evidence::Receipt>, crate::materialization::PortFailure>;

    /// Persist exactly one recovery receipt.
    fn record_receipt(
        &mut self,
        receipt: &super::evidence::Receipt,
    ) -> Result<(), crate::materialization::PortFailure>;
}

#[cfg(test)]
mod tests {
    // Pin the distinction between both mapped domain adapter classes and provider snapshots.
    #[test]
    fn observation_classes_keep_their_domain_labels() {
        let cases = [
            (super::ObservationClass::DomainStore, "domain-store", true),
            (
                super::ObservationClass::DomainObjectStore,
                "domain-object-store",
                true,
            ),
            (
                super::ObservationClass::ProviderSnapshot,
                "provider-snapshot",
                false,
            ),
        ];
        for (class, expected_label, expected_domain) in cases {
            assert_eq!(class.label(), expected_label);
            assert_eq!(class.is_domain(), expected_domain);
        }
    }
}
