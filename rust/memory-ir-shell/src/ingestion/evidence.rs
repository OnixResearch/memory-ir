/// Terminal admission status represented by one observed receipt.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AdmissionStatus {
    /// Deterministic policy rejected the input, or on re-admission its
    /// redacted replacement, and nothing was published. A quarantine and
    /// redaction that the receipt names ran before that rejection.
    Rejected,
    /// The core decided quarantine and nothing was published. Storage outside
    /// retrieval was observed only when `quarantine_stored` is true: a
    /// quarantine observation the shell refused is not named.
    Quarantined,
    /// Redacted replacement was durably published.
    RedactedAndPublished,
    /// Accepted input was durably published without a redaction by this
    /// flow: it was public, or it arrived already redacted, and then
    /// `redaction_blake3` and `information_loss` bind the redaction it
    /// declares.
    Published,
    /// Core accepted the input, but durable publication was not observed.
    AcceptedNotPersisted,
}

/// BLAKE3-bound receipt containing admission and adapter observations.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct AdmissionReceipt {
    /// Receipt schema.
    pub schema: &'static str,
    /// Complete admission command identity.
    pub admission_blake3: String,
    /// Canonical input content identity.
    pub input_blake3: String,
    /// Observed source identity.
    pub source_blake3: String,
    /// Exact inbound adapter identity.
    pub inbound_adapter: String,
    /// Reviewed admission policy identity.
    pub policy_blake3: String,
    /// External authority decision identity.
    pub authority_decision_blake3: String,
    /// Core decision label. When `readmitted_admission_blake3` is set,
    /// `accept` and `reject` are the decisions on that redacted replacement;
    /// `quarantine` always means the input stayed quarantined.
    pub decision: &'static str,
    /// Rejection reason, when the core rejected the input or its re-admitted
    /// replacement.
    pub rejection: Option<&'static str>,
    /// Redaction adapter identity, when its observation was accepted.
    pub redaction_adapter: Option<String>,
    /// Redaction identity: of the redaction observation this flow accepted,
    /// or else, unless the core rejected the input, of the redaction that an
    /// input admitted already redacted declares and the core checked.
    pub redaction_blake3: Option<String>,
    /// Whether that redaction records information loss.
    pub information_loss: bool,
    /// Admission identity of the redacted replacement that was re-admitted,
    /// when this flow accepted a redaction observation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub readmitted_admission_blake3: Option<String>,
    /// Content identity of that redacted replacement: the published content
    /// when the status is redacted-and-published.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub redacted_content_blake3: Option<String>,
    /// Quarantine adapter identity, when its observation was accepted.
    pub quarantine_adapter: Option<String>,
    /// Quarantine record identity, when its observation was accepted.
    pub quarantine_blake3: Option<String>,
    /// Whether an accepted observation stored the input outside retrieval.
    pub quarantine_stored: bool,
    /// Nested versioned-repository receipt identity, when available.
    pub repository_receipt_blake3: Option<String>,
    /// Repository transaction of a repository step that links no repository
    /// receipt: an exact repository replay, or a failure after the commit
    /// may have happened.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repository_transaction_blake3: Option<String>,
    /// Terminal observed admission status.
    pub status: AdmissionStatus,
    /// Whether durable active publication was observed.
    pub persisted: bool,
    /// Whether an adapter reported raw restricted input retrieval-visible,
    /// including in an observation the shell refused.
    pub raw_retrieval_exposed: bool,
    /// Always false: admission does not prove source or payload truth.
    pub truth_verified: bool,
    /// Explicit limits on this receipt.
    pub non_claims: Vec<&'static str>,
    /// BLAKE3 of this receipt with this field empty.
    pub receipt_blake3: String,
}

pub(super) struct ReceiptFacts<'a> {
    pub command: &'a neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
    pub inbound_adapter: &'a str,
    pub status: AdmissionStatus,
    pub decision: &'static str,
    pub rejection: Option<neural_stream_memory_ir_core::admission::Rejection>,
    pub quarantine: Option<&'a super::ports::QuarantineObservation>,
    pub redaction: Option<&'a super::ports::RedactionObservation>,
    /// Whether an observation the shell refused, and so does not name,
    /// reported raw input retrieval-visible.
    pub refused_exposure: bool,
    pub repository: Option<&'a crate::commit::RepositoryReceipt>,
    /// Transaction of a repository step that links no repository receipt.
    pub unlinked_transaction:
        Option<neural_stream_memory_ir_store_core::store::TransactionIdentity>,
}

pub(super) fn build_receipt(
    facts: ReceiptFacts<'_>,
) -> Result<AdmissionReceipt, super::issue::OperationFailure> {
    let is_persisted = matches!(
        facts.status,
        AdmissionStatus::Published | AdmissionStatus::RedactedAndPublished
    );
    let declared = declared_redaction(&facts);
    let mut receipt = AdmissionReceipt {
        schema: "neural-stream.memory-evidence-admission-receipt.v1",
        admission_blake3: identity_hex(facts.command.admission_identity),
        input_blake3: identity_hex(facts.command.content_identity),
        source_blake3: identity_hex(facts.command.source.source_identity),
        inbound_adapter: facts.inbound_adapter.to_string(),
        policy_blake3: identity_hex(facts.command.policy_identity),
        authority_decision_blake3: identity_hex(facts.command.authority.decision_identity),
        decision: facts.decision,
        rejection: facts.rejection.map(rejection_label),
        redaction_adapter: facts.redaction.map(|value| value.adapter_identity.clone()),
        redaction_blake3: facts
            .redaction
            .map(|value| value.redaction_identity)
            .or(declared.map(|(identity, _)| identity))
            .map(identity_hex),
        information_loss: facts
            .redaction
            .map(|value| value.information_loss)
            .or(declared.map(|(_, is_lossy)| is_lossy))
            .unwrap_or(false),
        readmitted_admission_blake3: facts
            .redaction
            .map(|value| identity_hex(value.redacted_admission_identity)),
        redacted_content_blake3: facts
            .redaction
            .map(|value| identity_hex(value.redacted_content_identity)),
        quarantine_adapter: facts.quarantine.map(|value| value.adapter_identity.clone()),
        quarantine_blake3: facts
            .quarantine
            .map(|value| identity_hex(value.quarantine_identity)),
        quarantine_stored: facts.quarantine.is_some_and(|value| value.stored),
        repository_receipt_blake3: facts.repository.map(|value| value.receipt_blake3.clone()),
        repository_transaction_blake3: facts
            .unlinked_transaction
            .map(|value| identity_hex(value.content_identity())),
        status: facts.status,
        persisted: is_persisted,
        raw_retrieval_exposed: facts.refused_exposure
            || facts
                .quarantine
                .is_some_and(|value| value.retrieval_exposed)
            || facts
                .redaction
                .is_some_and(|value| value.raw_retrieval_exposed),
        truth_verified: false,
        non_claims: vec![
            "admission does not prove source or payload truth",
            "successful decoding or hashing does not authenticate a source",
            "redaction records information loss and does not restore omitted content",
            "the receipt grants no signing execution or promotion authority",
        ],
        receipt_blake3: String::new(),
    };
    let bytes =
        serde_json::to_vec(&receipt).map_err(|_error| super::issue::OperationFailure::Fixture)?;
    receipt.receipt_blake3 = blake3::hash(&bytes).to_hex().to_string();
    debug_assert!(!receipt.receipt_blake3.is_empty());
    debug_assert!(!receipt.truth_verified);
    Ok(receipt)
}

/// The redaction that an input admitted already redacted declares, bound
/// when this flow observed none. The core checked it unless it rejected the
/// input, so a rejection binds none.
fn declared_redaction(
    facts: &ReceiptFacts<'_>,
) -> Option<(
    neural_stream_memory_ir_contracts_core::ContentIdentity,
    bool,
)> {
    let neural_stream_memory_ir_core::admission::SensitivityFacts::Redacted {
        redaction_identity,
        information_loss,
        ..
    } = facts.command.sensitivity
    else {
        return None;
    };
    facts
        .rejection
        .is_none()
        .then_some((redaction_identity, information_loss))
}

pub(super) fn repository_status(
    outcome: &crate::commit::ExecutionOutcome,
    redacted: bool,
) -> (AdmissionStatus, Option<&crate::commit::RepositoryReceipt>) {
    match outcome {
        crate::commit::ExecutionOutcome::Observed(receipt) => {
            (receipt_status(receipt, redacted), Some(receipt))
        }
        // Acknowledgement follows an observed publication, so a replayed
        // commit in either phase is published.
        crate::commit::ExecutionOutcome::Replay(prior)
            if matches!(
                prior.phase,
                neural_stream_memory_ir_store_core::store::ObservedPhase::Published
                    | neural_stream_memory_ir_store_core::store::ObservedPhase::Acknowledged
            ) =>
        {
            (published_status(redacted), None)
        }
        crate::commit::ExecutionOutcome::Replay(_) => (AdmissionStatus::AcceptedNotPersisted, None),
    }
}

/// Transaction of an exact repository replay: it records no new repository
/// receipt, so the admission receipt binds the replayed transaction.
pub(super) const fn replayed_transaction(
    outcome: &crate::commit::ExecutionOutcome,
) -> Option<neural_stream_memory_ir_store_core::store::TransactionIdentity> {
    match outcome {
        crate::commit::ExecutionOutcome::Replay(prior) => Some(prior.transaction_identity),
        crate::commit::ExecutionOutcome::Observed(_) => None,
    }
}

/// Status of an accepted input whose repository observations are `receipt`.
pub(super) fn receipt_status(
    receipt: &crate::commit::RepositoryReceipt,
    redacted: bool,
) -> AdmissionStatus {
    if receipt.status == crate::commit::ExecutionStatus::Published {
        published_status(redacted)
    } else {
        AdmissionStatus::AcceptedNotPersisted
    }
}

const fn published_status(redacted: bool) -> AdmissionStatus {
    if redacted {
        AdmissionStatus::RedactedAndPublished
    } else {
        AdmissionStatus::Published
    }
}

const fn rejection_label(
    value: neural_stream_memory_ir_core::admission::Rejection,
) -> &'static str {
    match value {
        neural_stream_memory_ir_core::admission::Rejection::MissingIdentity => "missing-identity",
        neural_stream_memory_ir_core::admission::Rejection::PolicyIdentityMismatch => {
            "policy-identity-mismatch"
        }
        neural_stream_memory_ir_core::admission::Rejection::InvalidPolicy => "invalid-policy",
        neural_stream_memory_ir_core::admission::Rejection::InputLimitExceeded => {
            "input-limit-exceeded"
        }
        neural_stream_memory_ir_core::admission::Rejection::DuplicateProvenance => {
            "duplicate-provenance"
        }
        neural_stream_memory_ir_core::admission::Rejection::PayloadRoleMismatch => {
            "payload-role-mismatch"
        }
        neural_stream_memory_ir_core::admission::Rejection::MissingDerivedProvenance => {
            "missing-derived-provenance"
        }
        neural_stream_memory_ir_core::admission::Rejection::MissingTime => "missing-time",
        neural_stream_memory_ir_core::admission::Rejection::InvalidTime => "invalid-time",
        neural_stream_memory_ir_core::admission::Rejection::SourceRoleMismatch => {
            "source-role-mismatch"
        }
        neural_stream_memory_ir_core::admission::Rejection::SourceUnauthenticated => {
            "source-unauthenticated"
        }
        neural_stream_memory_ir_core::admission::Rejection::AuthorityDenied => "authority-denied",
        neural_stream_memory_ir_core::admission::Rejection::AuthorityExpired => "authority-expired",
        neural_stream_memory_ir_core::admission::Rejection::ConflictingReplay => {
            "conflicting-replay"
        }
        neural_stream_memory_ir_core::admission::Rejection::DuplicateContent => "duplicate-content",
        neural_stream_memory_ir_core::admission::Rejection::InvalidRedaction => "invalid-redaction",
    }
}

pub(super) fn identity_hex(
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> String {
    blake3::Hash::from_bytes(identity.digest_bytes())
        .to_hex()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::rejection_label;

    type Rejection = neural_stream_memory_ir_core::admission::Rejection;

    // Pins distinct receipt labels for adjacent rejection reasons.
    #[test]
    fn rejection_labels_preserve_time_authority_and_content_reasons() {
        assert_eq!(rejection_label(Rejection::MissingTime), "missing-time");
        assert_eq!(rejection_label(Rejection::InvalidTime), "invalid-time");
        assert_eq!(
            rejection_label(Rejection::AuthorityDenied),
            "authority-denied"
        );
        assert_eq!(
            rejection_label(Rejection::AuthorityExpired),
            "authority-expired"
        );
        assert_eq!(
            rejection_label(Rejection::DuplicateContent),
            "duplicate-content"
        );
        assert_eq!(
            rejection_label(Rejection::InvalidRedaction),
            "invalid-redaction"
        );
    }
}
