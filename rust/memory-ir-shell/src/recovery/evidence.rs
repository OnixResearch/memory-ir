//! BLAKE3-bound recovery receipts.
//!
//! A receipt binds the operation, exact request and retry identities, backup,
//! restore, replica, authority, fencing, failover, retention, and fault
//! bindings, bounded measurements, observed outcomes, and explicit non-claims.
//! It never contains key material, provider objects, or payload bytes, and it
//! claims no availability, durability, or multi-writer guarantee.

pub(in crate::recovery) mod binding;

/// Terminal observed status of one recovery operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// The adapter request was planned. No durable copy is claimed.
    Planned,
    /// The adapter observed a complete, verified copy.
    BackupObserved,
    /// The request was refused under explicit policy, facts, or authority.
    Refused,
    /// The restore was admitted into isolated staging without publication.
    Staged,
    /// The restored epoch was published to the active pointer.
    RestorePublished,
    /// The restore was staged, but active publication was not observed.
    PublicationStopped,
    /// The replica served an epoch-bound read.
    ReplicaServed,
    /// A replica write attempt was denied before any write.
    ReplicaWriteDenied,
    /// The replica observation was stale or incomplete.
    ReplicaStale,
    /// A role transition was observed complete.
    FailedOver,
    /// No new writer became active.
    FailoverStopped,
    /// Every in-scope copy reported the requested observed outcome.
    CopiesComplete,
    /// At least one in-scope copy has no observed outcome.
    CopiesIncomplete,
    /// An active hold retained the payload. When the hold was known before
    /// any copy operation, no destructive effect was applied; when a copy
    /// reported it in its observed outcome, the recorded effects name the
    /// operations already applied.
    CopiesWithheld,
}

/// One planned or observed effect recorded in a receipt.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Effect {
    /// Effect class: a copy, a copy role, or a staged target.
    pub class: &'static str,
    /// Stable subject label including the class prefix.
    pub subject: String,
    /// Planned operation label.
    pub action: &'static str,
    /// Observed adapter identity, when an adapter ran.
    pub adapter_identity: Option<String>,
    /// Observed outcome label.
    pub outcome: &'static str,
    /// Whether an adapter observed this subject.
    pub is_observed: bool,
}

/// BLAKE3-bound receipt for one recovery operation.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Receipt {
    /// Receipt schema.
    pub schema: &'static str,
    /// Operation label: backup, restore, replica, failover, or propagation.
    pub operation: &'static str,
    /// Content identity of the complete request.
    pub request_blake3: String,
    /// Retry-coalescing identity of this operation.
    pub idempotency_blake3: String,
    /// Exact inbound or outbound adapter identity.
    pub adapter_identity: String,
    /// Terminal observed status.
    pub status: Status,
    /// Core decision label.
    pub decision: &'static str,
    /// Refusal or stop label, when the core refused or stopped.
    pub refusal: Option<&'static str>,
    /// Exact backup binding identity.
    pub backup_blake3: Option<String>,
    /// Source repository identity.
    pub repository_blake3: Option<String>,
    /// Exact epoch identity.
    pub epoch_blake3: Option<String>,
    /// Canonical artifact-set identity.
    pub content_blake3: Option<String>,
    /// Canonical graph identity.
    pub graph_blake3: Option<String>,
    /// Retained transaction-history identity.
    pub history_blake3: Option<String>,
    /// Reviewed policy identity.
    pub policy_blake3: Option<String>,
    /// Observed encryption-key identity. Never key material.
    pub key_blake3: Option<String>,
    /// Reviewed retention class label.
    pub retention: Option<&'static str>,
    /// Exclusive expiry of a scheduled retention class.
    pub retention_expires_at: Option<i64>,
    /// Adapter creation observation, when one exists.
    pub created_at: Option<i64>,
    /// Whether a complete copy was observed.
    pub is_observed: bool,
    /// Whether adapter integrity verification was observed.
    pub is_integrity_verified: bool,
    /// Observed copy byte count, when an adapter reported one.
    pub observed_bytes: Option<u64>,
    /// Identity of this isolated restore attempt.
    pub restore_blake3: Option<String>,
    /// Whether the staged copy was observed isolated.
    pub is_staging_isolated: Option<bool>,
    /// Publication epoch requested by an admitted restore.
    pub publication_epoch_blake3: Option<String>,
    /// Observed terminal publication phase label, when publication ran.
    pub publication_phase: Option<&'static str>,
    /// Observed replica identity.
    pub replica_blake3: Option<String>,
    /// Writer the replica replicated from.
    pub source_writer_blake3: Option<String>,
    /// Observed replica lag in epochs, when the replica reported any.
    pub lag_epochs: Option<u64>,
    /// Current authority decision identity, when one was observed.
    pub authority_blake3: Option<String>,
    /// Time at which the supplied authority was observed.
    pub authority_observed_at: Option<i64>,
    /// Exclusive expiry of the supplied authority.
    pub authority_valid_until: Option<i64>,
    /// Observed fencing result identity, when one was obtained.
    pub fencing_blake3: Option<String>,
    /// Writer the fencing result applies to.
    pub fenced_writer_blake3: Option<String>,
    /// Role-transition identity of one failover.
    pub failover_blake3: Option<String>,
    /// Writer that became active, when a transition was observed.
    pub active_writer_blake3: Option<String>,
    /// Number of enumerated in-scope copies.
    pub copies_in_scope: u32,
    /// Copies with no observed requested outcome, named by role and identity.
    pub pending_copies: Vec<String>,
    /// Hold that retains the payload, when one applies: the hold of a held
    /// retention class, or the active hold that withheld a propagation.
    pub hold_blake3: Option<String>,
    /// Recovery-point transactions, derived from explicit epoch positions.
    pub recovery_point_transactions: Option<u64>,
    /// Recovery time, absent when no clock window was observed.
    pub recovery_time_seconds: Option<i64>,
    /// Injected fault label of the bounded drill, when one applies.
    pub fault: Option<&'static str>,
    /// Ordered planned and observed effects.
    pub effects: Vec<Effect>,
    /// Whether the operation claims a durable copy exists.
    pub durable_copy_claimed: bool,
    /// Whether the operation claims write authority for a replica.
    pub write_authority_claimed: bool,
    /// Whether the operation claims availability or an SLO.
    pub availability_claimed: bool,
    /// Whether the operation claims multi-writer consensus support.
    pub multi_writer_claimed: bool,
    /// Explicit limits on this receipt.
    pub non_claims: Vec<&'static str>,
    /// BLAKE3 of this receipt with this field empty.
    pub receipt_blake3: String,
}

/// Exact identities and labels that open one receipt.
pub(super) struct Header<'a> {
    pub operation: &'static str,
    pub request_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub idempotency_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub adapter_identity: &'a str,
}

/// Open a receipt with every optional binding unset.
pub(super) fn blank(header: Header<'_>) -> Receipt {
    let receipt = Receipt {
        schema: SCHEMA,
        operation: header.operation,
        request_blake3: identity_hex(header.request_identity),
        idempotency_blake3: identity_hex(header.idempotency_identity),
        adapter_identity: header.adapter_identity.to_string(),
        status: Status::Refused,
        decision: "deny",
        refusal: None,
        backup_blake3: None,
        repository_blake3: None,
        epoch_blake3: None,
        content_blake3: None,
        graph_blake3: None,
        history_blake3: None,
        policy_blake3: None,
        key_blake3: None,
        retention: None,
        retention_expires_at: None,
        created_at: None,
        is_observed: false,
        is_integrity_verified: false,
        observed_bytes: None,
        restore_blake3: None,
        is_staging_isolated: None,
        publication_epoch_blake3: None,
        publication_phase: None,
        replica_blake3: None,
        source_writer_blake3: None,
        lag_epochs: None,
        authority_blake3: None,
        authority_observed_at: None,
        authority_valid_until: None,
        fencing_blake3: None,
        fenced_writer_blake3: None,
        failover_blake3: None,
        active_writer_blake3: None,
        copies_in_scope: 0,
        pending_copies: Vec::new(),
        hold_blake3: None,
        recovery_point_transactions: None,
        recovery_time_seconds: None,
        fault: None,
        effects: Vec::new(),
        durable_copy_claimed: false,
        write_authority_claimed: false,
        availability_claimed: false,
        multi_writer_claimed: false,
        non_claims: NON_CLAIMS.to_vec(),
        receipt_blake3: String::new(),
    };
    debug_assert!(!receipt.durable_copy_claimed);
    debug_assert!(!receipt.availability_claimed);
    receipt
}

const SCHEMA: &str = "neural-stream.memory-recovery-receipt.v1";

const NON_CLAIMS: [&str; 5] = [
    "a backup plan or replica observation is not a durable copy",
    "the receipt proves no cross-region availability, service level, or durability",
    "one bounded campaign is not production disaster recovery",
    "the contract covers one fenced writer and no multi-writer consensus",
    "the receipt grants no signing publication or promotion authority",
];

/// Seal one receipt with its own BLAKE3 identity.
pub(super) fn seal(receipt: &mut Receipt) -> Result<(), super::Failure> {
    let bytes = serde_json::to_vec(receipt).map_err(|_error| super::Failure::Fixture)?;
    receipt.receipt_blake3 = blake3::hash(&bytes).to_hex().to_string();
    debug_assert!(!receipt.receipt_blake3.is_empty());
    debug_assert!(!receipt.availability_claimed);
    Ok(())
}

/// Return the lowercase hexadecimal text of one content identity.
pub(super) fn identity_hex(
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> String {
    blake3::Hash::from_bytes(identity.digest_bytes())
        .to_hex()
        .to_string()
}

#[cfg(test)]
mod tests {
    use neural_stream_memory_ir_contracts_core::ContentIdentity;

    // Pin the no-claim defaults on every newly opened recovery receipt.
    #[test]
    fn blank_receipt_never_claims_verified_integrity_or_multi_writer_support() {
        const NO_CLAIM: bool = false;

        let receipt = super::blank(super::Header {
            operation: "recovery-test",
            request_identity: ContentIdentity::from_digest([1; 32]),
            idempotency_identity: ContentIdentity::from_digest([2; 32]),
            adapter_identity: "fixture.recovery-test",
        });

        assert_eq!(receipt.is_integrity_verified, NO_CLAIM);
        assert_eq!(receipt.multi_writer_claimed, NO_CLAIM);
    }
}
