//! Bind stored canonical bytes to an accepted, published original admission.

pub(super) fn validate(
    observed: &super::model::ContentObservation<'_>,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> Result<(), super::model::Error> {
    let admission = observed.admission;
    let repository = observed.repository;
    let admission_hex =
        blake3::Hash::from_bytes(observed.admission_identity.digest_bytes()).to_hex();
    let content_hex = blake3::Hash::from_bytes(observed.content_identity.digest_bytes()).to_hex();
    // A later read epoch may retain the same immutable candidate. The original
    // publication receipt must still bind the epoch containing its canonical
    // bytes; the read-epoch query and graph are checked independently.
    let epoch_hex =
        blake3::Hash::from_bytes(observed.epoch.content_identity().digest_bytes()).to_hex();
    let parent = candidate
        .generation
        .as_ref()
        .map_or(candidate.epoch, |record| record.repository_parent);
    let parent_hex = blake3::Hash::from_bytes(parent.content_identity().digest_bytes()).to_hex();
    let policy_hex = blake3::Hash::from_bytes(candidate.policy.digest_bytes()).to_hex();
    let authority_hex = blake3::Hash::from_bytes(candidate.authority.digest_bytes()).to_hex();
    if !admission.persisted
        || admission.status != crate::ingestion::AdmissionStatus::Published
        || admission.decision != "accept"
    {
        return Err(super::model::Error::Binding);
    }
    if admission.admission_blake3 != admission_hex.as_str()
        || admission.input_blake3 != content_hex.as_str()
        || admission.policy_blake3 != policy_hex.as_str()
    {
        return Err(super::model::Error::Binding);
    }
    if admission.authority_decision_blake3 != authority_hex.as_str()
        || admission.repository_receipt_blake3.as_deref()
            != Some(repository.receipt_blake3.as_str())
    {
        return Err(super::model::Error::Binding);
    }
    if repository.status != crate::commit::ExecutionStatus::Published
        || repository.transition_epoch_blake3 != epoch_hex.as_str()
        || repository.parent_epoch_blake3 != parent_hex.as_str()
    {
        return Err(super::model::Error::Binding);
    }
    debug_assert_eq!(admission.admission_blake3, admission_hex.as_str());
    debug_assert_eq!(repository.parent_epoch_blake3, parent_hex.as_str());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::test_support as support;
    use super::super::test_support::ErrorKind;

    fn hex(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> String {
        blake3::Hash::from_bytes(identity.digest_bytes())
            .to_hex()
            .to_string()
    }

    fn valid_receipts(
        candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    ) -> (
        crate::ingestion::AdmissionReceipt,
        crate::commit::RepositoryReceipt,
    ) {
        let read_epoch = support::epoch(7);
        let repository = crate::commit::RepositoryReceipt {
            schema: "neural-stream.memory-repository-receipt.v1",
            transaction_blake3: "transaction".to_string(),
            parent_epoch_blake3: hex(candidate.epoch.content_identity()),
            transition_epoch_blake3: hex(read_epoch.content_identity()),
            publication_epoch_blake3: hex(read_epoch.content_identity()),
            policy_blake3: hex(candidate.policy),
            authority_decision_blake3: hex(candidate.authority),
            authority_binding: None,
            transaction_adapter: "fixture".to_string(),
            publication_adapter: Some("fixture".to_string()),
            observed_phases: vec!["published"],
            status: crate::commit::ExecutionStatus::Published,
            rollback_transition: false,
            evidence_deleted: false,
            non_claims: vec!["fixture"],
            receipt_blake3: "repository-receipt".to_string(),
        };
        let admission = crate::ingestion::AdmissionReceipt {
            schema: "neural-stream.memory-evidence-admission-receipt.v1",
            admission_blake3: hex(support::identity(80)),
            input_blake3: hex(candidate.content),
            source_blake3: hex(support::identity(81)),
            inbound_adapter: "fixture".to_string(),
            policy_blake3: hex(candidate.policy),
            authority_decision_blake3: hex(candidate.authority),
            decision: "accept",
            rejection: None,
            redaction_adapter: None,
            redaction_blake3: None,
            information_loss: false,
            readmitted_admission_blake3: None,
            redacted_content_blake3: None,
            quarantine_adapter: None,
            quarantine_blake3: None,
            quarantine_stored: false,
            repository_receipt_blake3: Some(repository.receipt_blake3.clone()),
            repository_transaction_blake3: None,
            status: crate::ingestion::AdmissionStatus::Published,
            persisted: true,
            raw_retrieval_exposed: false,
            truth_verified: false,
            non_claims: vec!["fixture"],
            receipt_blake3: "admission-receipt".to_string(),
        };
        (admission, repository)
    }

    fn observed<'a>(
        admission: &'a crate::ingestion::AdmissionReceipt,
        repository: &'a crate::commit::RepositoryReceipt,
    ) -> super::super::model::ContentObservation<'a> {
        super::super::model::ContentObservation {
            epoch: support::epoch(7),
            artifact_id: support::artifact("candidate-a"),
            content_identity: support::identity(30),
            content: b"candidate bytes",
            manifest_identity: support::identity(31),
            manifest: b"manifest bytes",
            role: neural_stream_memory_ir_core::admission::EvidenceInputRole::DerivedSummary,
            source_role: neural_stream_memory_ir_core::admission::SourceRole::Model,
            admission_identity: support::identity(80),
            admission,
            repository,
        }
    }

    fn candidate() -> neural_stream_memory_ir_core::summary_zoom::Candidate {
        support::candidate(vec![])
    }

    fn assert_binding(
        admission: &crate::ingestion::AdmissionReceipt,
        repository: &crate::commit::RepositoryReceipt,
        candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    ) {
        support::assert_error(
            super::validate(&observed(admission, repository), candidate),
            ErrorKind::Binding,
        );
    }

    // Rule: canonical content is readable only after durable publication.
    #[test]
    fn rejects_unpersisted_admission() {
        let candidate = candidate();
        let (mut admission, repository) = valid_receipts(&candidate);
        admission.persisted = false;
        assert_binding(&admission, &repository, &candidate);
    }

    // Rule: the admission receipt must report a published status.
    #[test]
    fn rejects_nonpublished_admission_status() {
        let candidate = candidate();
        let (mut admission, repository) = valid_receipts(&candidate);
        admission.status = crate::ingestion::AdmissionStatus::AcceptedNotPersisted;
        assert_binding(&admission, &repository, &candidate);
    }

    // Rule: the admission receipt must report an accepted decision.
    #[test]
    fn rejects_nonaccept_admission_decision() {
        let candidate = candidate();
        let (mut admission, repository) = valid_receipts(&candidate);
        admission.decision = "reject";
        assert_binding(&admission, &repository, &candidate);
    }

    // Rule: the stored admission digest must bind the observed admission identity.
    #[test]
    fn rejects_wrong_admission_identity_digest() {
        let candidate = candidate();
        let (mut admission, repository) = valid_receipts(&candidate);
        admission.admission_blake3 = hex(support::identity(82));
        assert_binding(&admission, &repository, &candidate);
    }

    // Rule: the admission receipt must bind the exact stored candidate content.
    #[test]
    fn rejects_wrong_input_content_digest() {
        let candidate = candidate();
        let (mut admission, repository) = valid_receipts(&candidate);
        admission.input_blake3 = hex(support::identity(82));
        assert_binding(&admission, &repository, &candidate);
    }

    // Rule: the admission receipt must bind the candidate's reviewed policy.
    #[test]
    fn rejects_wrong_candidate_policy_digest() {
        let candidate = candidate();
        let (mut admission, repository) = valid_receipts(&candidate);
        admission.policy_blake3 = hex(support::identity(82));
        assert_binding(&admission, &repository, &candidate);
    }

    // Rule: the admission decision must bind the candidate authority.
    #[test]
    fn rejects_wrong_authority_decision_digest() {
        let candidate = candidate();
        let (mut admission, repository) = valid_receipts(&candidate);
        admission.authority_decision_blake3 = hex(support::identity(82));
        assert_binding(&admission, &repository, &candidate);
    }

    // Rule: the admission receipt must name the exact repository receipt.
    #[test]
    fn rejects_wrong_repository_receipt_reference() {
        let candidate = candidate();
        let (mut admission, repository) = valid_receipts(&candidate);
        admission.repository_receipt_blake3 = Some("different-receipt".to_string());
        assert_binding(&admission, &repository, &candidate);
    }

    // Rule: canonical content must have an actually published repository receipt.
    #[test]
    fn rejects_nonpublished_repository_status() {
        let candidate = candidate();
        let (admission, mut repository) = valid_receipts(&candidate);
        repository.status = crate::commit::ExecutionStatus::CommittedUnpublished;
        assert_binding(&admission, &repository, &candidate);
    }

    // Rule: the repository receipt must bind the candidate's original parent epoch.
    #[test]
    fn rejects_wrong_repository_parent_epoch() {
        let candidate = candidate();
        let (admission, mut repository) = valid_receipts(&candidate);
        repository.parent_epoch_blake3 = hex(support::identity(82));
        assert_binding(&admission, &repository, &candidate);
    }

    // Rule: the repository transition must match the epoch containing the bytes.
    #[test]
    fn rejects_wrong_repository_transition_epoch() {
        let candidate = candidate();
        let (admission, mut repository) = valid_receipts(&candidate);
        repository.transition_epoch_blake3 = hex(support::identity(82));
        assert_binding(&admission, &repository, &candidate);
    }
}
