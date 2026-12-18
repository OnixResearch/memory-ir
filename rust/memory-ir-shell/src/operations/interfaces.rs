//! Application-owned operations ports.
//!
//! Adapters map their provider objects into domain facts before returning.
//! Every observation carries its [`FactClass`]; the shell refuses an unmapped
//! infrastructure object before any fact reaches the policy core. Ports report
//! observations only, and a port failure never becomes a successful effect.

/// Whether an adapter returned a mapped domain fact or an unmapped provider object.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FactClass {
    /// A fact already mapped into domain identities.
    Domain,
    /// An unmapped deployment or provider object, such as a cluster manifest.
    InfrastructureObject,
}

impl FactClass {
    /// Return whether the fact may enter policy.
    #[must_use]
    pub const fn is_domain(self) -> bool {
        matches!(self, Self::Domain)
    }
}

/// Authenticated actor and external key facts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CredentialObservation {
    /// Fact class.
    pub class: FactClass,
    /// Authenticated actor facts.
    pub credential: neural_stream_memory_ir_core::operations::Credential,
    /// External key-status facts. Never key material.
    pub key: neural_stream_memory_ir_core::operations::KeyFacts,
}

/// Observe authenticated actor, capability, and key-status facts.
pub trait CredentialFactPort {
    /// Return current facts for one actor.
    fn credential(
        &mut self,
        actor: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<CredentialObservation, crate::materialization::PortFailure>;
}

/// Observed revocation-feed facts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RevocationObservation {
    /// Fact class.
    pub class: FactClass,
    /// Revocation facts.
    pub revocation: neural_stream_memory_ir_core::operations::Revocation,
}

/// Observe revocation facts for one key.
pub trait RevocationFactPort {
    /// Return the latest delivered revocation facts, or `Unknown`.
    fn revocation(
        &mut self,
        key: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<RevocationObservation, crate::materialization::PortFailure>;
}

/// Signature identity returned by the external custodian.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Signature {
    /// Key identity the custodian used.
    pub key: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Signed subject.
    pub subject: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Signature identity.
    pub signature: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Request one signature from external custody.
pub trait SignerPort {
    /// Sign exactly the permitted subject. Only a core permit can call this.
    fn sign(
        &mut self,
        permit: &neural_stream_memory_ir_core::operations::Permit,
    ) -> Result<Signature, crate::materialization::PortFailure>;
}

/// Execute one admitted incident plan.
pub trait OperatorActionPort {
    /// Return the observed execution, or `None` when no execution was observed.
    fn execute(
        &mut self,
        plan: &neural_stream_memory_ir_core::operations::ActionPlan,
    ) -> Result<
        Option<neural_stream_memory_ir_core::operations::Execution>,
        crate::materialization::PortFailure,
    >;
}

/// Observe canaries and apply route changes.
pub trait RolloutPort {
    /// Return observed canary facts for one release.
    fn canary(
        &mut self,
        release: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<neural_stream_memory_ir_core::operations::Canary, crate::materialization::PortFailure>;

    /// Request an active-pointer switch; return the observed active release,
    /// or `None` when the switch was interrupted before an observation.
    fn switch_active(
        &mut self,
        target: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<
        Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
        crate::materialization::PortFailure,
    >;

    /// Apply route state and return the observed routes.
    fn apply_routes(
        &mut self,
        routes: neural_stream_memory_ir_core::operations::Routes,
    ) -> Result<neural_stream_memory_ir_core::operations::Routes, crate::materialization::PortFailure>;
}

/// Export one admitted, redacted observability record.
pub trait ObservationPort {
    /// Export exactly the admitted record.
    fn export(
        &mut self,
        export: &neural_stream_memory_ir_core::operations::Export,
    ) -> Result<(), crate::materialization::PortFailure>;
}

/// Operator receipt for one incident action.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct ActionReceipt {
    /// Action label.
    pub action: String,
    /// Operator role label.
    pub role: String,
    /// Subject identity.
    pub subject_blake3: String,
    /// Operator identity.
    pub operator_blake3: String,
    /// Reason identity.
    pub reason_blake3: String,
    /// Idempotency identity.
    pub idempotency_blake3: String,
    /// Authority epoch identity.
    pub authority_epoch_blake3: String,
    /// Settled standing label.
    pub standing: String,
    /// Whether the request replayed an admitted identical request.
    pub is_replay: bool,
    /// BLAKE3 of this receipt with this field empty.
    pub receipt_blake3: String,
}

/// Read admitted requests and record operator receipts.
pub trait ReceiptPort {
    /// Return every previously admitted request.
    fn admitted(
        &mut self,
    ) -> Result<
        Vec<neural_stream_memory_ir_core::operations::ActionRequest>,
        crate::materialization::PortFailure,
    >;

    /// Record one admitted request and its receipt.
    ///
    /// An incident action records its request with the `Planned` receipt
    /// before its port runs, and again with an `Executed` or `Failed`
    /// receipt once it observes that execution.
    fn record(
        &mut self,
        request: &neural_stream_memory_ir_core::operations::ActionRequest,
        receipt: &ActionReceipt,
    ) -> Result<(), crate::materialization::PortFailure>;
}
