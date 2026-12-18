/// Atomic adapter observation. It does not change the active pointer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AtomicObservation {
    /// Transaction identity observed by the adapter.
    pub transaction_identity: neural_stream_memory_ir_store_core::store::TransactionIdentity,
    /// Transition epoch observed by the adapter.
    pub transition_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Ordered durable phases observed by the adapter. The commit flow's
    /// `validate_atomic` refuses an atomic adapter's observation with a phase
    /// other than `Prepared`, `Committed` or `FailedBeforeCommit`, a repeated
    /// phase, or the outcome before `Prepared`. A publication resumed from a
    /// retained outcome builds its own observation, holding that outcome's
    /// phase.
    pub phases: Vec<neural_stream_memory_ir_store_core::store::ObservedPhase>,
    /// Adapter contract identity.
    pub adapter_identity: String,
    /// Exact canonical content identities whose bytes and manifests were
    /// atomically stored with artifact writes, in batch order.
    pub canonical_content: Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Exact canonical ordered manifest identities stored with those bytes.
    pub canonical_manifests: Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

/// Immutable canonical candidate and ordered lineage bytes for one artifact.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalWrite {
    /// Target artifact of the same atomic transaction.
    pub(crate) artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// BLAKE3 of candidate canonical packed Preserves bytes.
    pub(crate) content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact canonical packed candidate bytes.
    pub(crate) content: Vec<u8>,
    /// BLAKE3 of the ordered lineage manifest.
    pub(crate) manifest_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact canonical packed ordered lineage bytes.
    pub(crate) manifest: Vec<u8>,
    /// Accepted derived-summary role, not inferred from payload text.
    pub(crate) role: neural_stream_memory_ir_core::admission::EvidenceInputRole,
    /// Accepted authenticated source role.
    pub(crate) source_role: neural_stream_memory_ir_core::admission::SourceRole,
    /// Exact accepted admission command identity.
    pub(crate) admission_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

impl CanonicalWrite {
    /// Artifact bound by the atomic write.
    pub const fn artifact_id(&self) -> &neural_stream_memory_ir_contracts_core::ArtifactId {
        &self.artifact_id
    }
    /// Exact candidate digest.
    pub const fn content_identity(
        &self,
    ) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.content_identity
    }
    /// Exact packed candidate bytes.
    pub fn content(&self) -> &[u8] {
        &self.content
    }
    /// Exact packed ordered lineage bytes.
    pub fn manifest(&self) -> &[u8] {
        &self.manifest
    }
    /// Exact ordered lineage digest.
    pub const fn manifest_identity(
        &self,
    ) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.manifest_identity
    }
    /// Accepted evidence-input role.
    pub const fn role(&self) -> neural_stream_memory_ir_core::admission::EvidenceInputRole {
        self.role
    }
    /// Accepted source role.
    pub const fn source_role(&self) -> neural_stream_memory_ir_core::admission::SourceRole {
        self.source_role
    }
    /// Accepted command identity.
    pub const fn admission_identity(
        &self,
    ) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.admission_identity
    }
}

/// Current authority observation returned by an outbound port.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthorityObservation {
    /// Explicit facts passed into the deterministic core.
    pub facts: neural_stream_memory_ir_store_core::store::AuthorityFacts,
    /// Exact external authority binding identity.
    pub binding_identity: String,
    /// Shell-observed current time used for the publication recheck.
    pub current_time: i64,
}

/// Active-pointer publication observation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PointerObservation {
    /// Epoch requested for publication.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Exact observed terminal phase.
    pub phase: neural_stream_memory_ir_store_core::store::ObservedPhase,
    /// Publication adapter identity.
    pub adapter_identity: String,
    /// Whether parent synchronization completed.
    pub durability_observed: bool,
}

/// Load current repository facts through an external adapter.
pub trait StatePort {
    /// Load one current repository state snapshot.
    fn load_state(
        &mut self,
    ) -> Result<
        neural_stream_memory_ir_store_core::store::RepositoryState,
        super::issue::ExecutionFailure,
    >;
}

/// Apply one admitted multi-change transaction atomically.
pub trait AtomicCommitPort {
    /// Commit all plan changes and supplied canonical bytes, or leave none.
    fn commit_atomically(
        &mut self,
        plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
        canonical: &[CanonicalWrite],
    ) -> Result<AtomicObservation, super::issue::ExecutionFailure>;
}

/// Obtain current publication authority after durable commit.
pub trait AuthorityPort {
    /// Recheck the exact plan authority at publication time.
    fn current_authority(
        &mut self,
        plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
    ) -> Result<AuthorityObservation, super::issue::ExecutionFailure>;
}

/// Publish exactly one active epoch pointer.
pub trait ActivePointerPort {
    /// Publish the requested epoch after durable commit and current authority.
    fn publish_active(
        &mut self,
        request: neural_stream_memory_ir_store_core::store::PublicationRequest,
    ) -> Result<PointerObservation, super::issue::ExecutionFailure>;
}

/// Record one bounded receipt after represented observations occur.
pub trait ReceiptPort {
    /// Record the receipt and return only after the adapter observes completion.
    fn record_receipt(
        &mut self,
        receipt: &super::evidence::RepositoryReceipt,
    ) -> Result<(), super::issue::ExecutionFailure>;
}
