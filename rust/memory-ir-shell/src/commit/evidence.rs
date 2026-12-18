const RECEIPT_SCHEMA: &str = "neural-stream.memory-repository-receipt.v1";

/// Terminal shell status represented by one receipt.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExecutionStatus {
    /// No durable commit occurred.
    FailedBeforeCommit,
    /// Durable commit occurred, but active publication did not.
    CommittedUnpublished,
    /// Active-pointer visibility may have committed, but durability is uncertain.
    PublicationUncertain,
    /// Durable commit and active-pointer publication were observed.
    Published,
}

/// BLAKE3-bound receipt containing observed facts only.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct RepositoryReceipt {
    /// Receipt schema.
    pub schema: &'static str,
    /// Transaction identity.
    pub transaction_blake3: String,
    /// Expected active parent.
    pub parent_epoch_blake3: String,
    /// Immutable transition epoch.
    pub transition_epoch_blake3: String,
    /// Requested active epoch.
    pub publication_epoch_blake3: String,
    /// Repository policy identity.
    pub policy_blake3: String,
    /// Authority decision identity used by the plan.
    pub authority_decision_blake3: String,
    /// External authority binding observed after commit, when any.
    pub authority_binding: Option<String>,
    /// Atomic adapter identity.
    pub transaction_adapter: String,
    /// Active-pointer adapter identity, when it returned an observation
    /// bound to the request.
    pub publication_adapter: Option<String>,
    /// Ordered phases observed by adapters.
    pub observed_phases: Vec<&'static str>,
    /// Terminal status.
    pub status: ExecutionStatus,
    /// Whether this was a rollback transition.
    pub rollback_transition: bool,
    /// Always false: rollback retains evidence and does not reverse external effects.
    pub evidence_deleted: bool,
    /// Explicit receipt limits.
    pub non_claims: Vec<&'static str>,
    /// BLAKE3 of this receipt with this field empty.
    pub receipt_blake3: String,
}

/// Complete observations used to render one receipt.
pub struct ReceiptInput<'a> {
    /// Admitted plan.
    pub plan: &'a neural_stream_memory_ir_store_core::store::TransactionPlan,
    /// Expected parent captured before execution.
    pub parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Atomic transaction observation.
    pub atomic: &'a super::ports::AtomicObservation,
    /// Current authority observation, when obtained.
    pub authority: Option<&'a super::ports::AuthorityObservation>,
    /// Active-pointer observation, when one bound to the request was
    /// returned.
    pub pointer: Option<&'a super::ports::PointerObservation>,
    /// Terminal shell status.
    pub status: ExecutionStatus,
}

/// Build a receipt from exact post-effect observations.
pub fn build_receipt(
    input: ReceiptInput<'_>,
) -> Result<RepositoryReceipt, super::issue::ExecutionFailure> {
    let is_bound = input.atomic.transaction_identity == input.plan.transaction_identity
        && input.atomic.transition_epoch == input.plan.epoch.identity();
    if !is_bound {
        return Err(super::issue::ExecutionFailure::ReceiptProjection);
    }
    debug_assert_eq!(
        input.atomic.transaction_identity,
        input.plan.transaction_identity
    );
    debug_assert_eq!(input.atomic.transition_epoch, input.plan.epoch.identity());
    let mut phases: Vec<&'static str> = input
        .atomic
        .phases
        .iter()
        .copied()
        .map(phase_label)
        .collect();
    if let Some(pointer) = input.pointer {
        phases.push(phase_label(pointer.phase));
    }
    let mut receipt = RepositoryReceipt {
        schema: RECEIPT_SCHEMA,
        transaction_blake3: identity_hex(input.plan.transaction_identity.content_identity()),
        parent_epoch_blake3: identity_hex(input.parent.content_identity()),
        transition_epoch_blake3: identity_hex(input.plan.epoch.identity().content_identity()),
        publication_epoch_blake3: identity_hex(input.plan.publication.epoch.content_identity()),
        policy_blake3: identity_hex(input.plan.policy_identity),
        authority_decision_blake3: identity_hex(input.plan.authority_decision_identity),
        authority_binding: input.authority.map(|value| value.binding_identity.clone()),
        transaction_adapter: input.atomic.adapter_identity.clone(),
        publication_adapter: input.pointer.map(|value| value.adapter_identity.clone()),
        observed_phases: phases,
        status: input.status,
        rollback_transition: input.plan.is_rollback,
        evidence_deleted: false,
        non_claims: vec![
            "a transaction plan is not an observed effect",
            "the receipt does not prove artifact truth or usefulness",
            "rollback does not erase evidence or reverse external effects",
            "the receipt grants no signing publication or promotion authority",
        ],
        receipt_blake3: String::new(),
    };
    let bytes = serde_json::to_vec(&receipt)
        .map_err(|_error| super::issue::ExecutionFailure::ReceiptProjection)?;
    receipt.receipt_blake3 = blake3::hash(&bytes).to_hex().to_string();
    Ok(receipt)
}

pub(crate) fn identity_hex(
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> String {
    blake3::Hash::from_bytes(identity.digest_bytes())
        .to_hex()
        .to_string()
}

pub(crate) const fn phase_label(
    phase: neural_stream_memory_ir_store_core::store::ObservedPhase,
) -> &'static str {
    match phase {
        neural_stream_memory_ir_store_core::store::ObservedPhase::Prepared => "prepared",
        neural_stream_memory_ir_store_core::store::ObservedPhase::Committed => "committed",
        neural_stream_memory_ir_store_core::store::ObservedPhase::Published => "published",
        neural_stream_memory_ir_store_core::store::ObservedPhase::Acknowledged => "acknowledged",
        neural_stream_memory_ir_store_core::store::ObservedPhase::FailedBeforeCommit => {
            "failed-before-commit"
        }
        neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationFailed => {
            "publication-failed"
        }
        neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationUncertain => {
            "publication-uncertain"
        }
    }
}
