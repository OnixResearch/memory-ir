use super::*;

type Identity = neural_stream_memory_ir_contracts_core::ContentIdentity;
type Epoch = neural_stream_memory_ir_store_core::store::EpochIdentity;
type Candidate = neural_stream_memory_ir_core::summary_zoom::Candidate;

fn id(byte: u8) -> Identity {
    Identity::from_digest([byte; 32])
}

fn epoch(byte: u8) -> Epoch {
    Epoch::from_content(id(byte))
}

fn candidate() -> Candidate {
    Candidate {
        epoch: epoch(2),
        content: id(3),
        manifest: id(4),
        children: vec![id(5)],
        leaves: vec![neural_stream_memory_ir_core::summary_zoom::RawLeaf {
            child: id(5),
            source: id(6),
            start_bytes: 0,
            end_bytes: 1,
            chronology: 10,
        }],
        from: 10,
        until: 10,
        compiler_version: id(7),
        compiler_config: id(8),
        policy: id(9),
        authority: id(10),
        tests: vec![id(11)],
        known_loss: "known loss".to_owned(),
        uncertainty: "uncertainty remains".to_owned(),
        generation: None,
    }
}

fn intent(candidate: &Candidate) -> AdmissionIntent {
    let authority = neural_stream_memory_ir_core::admission::AuthorityFacts {
        decision_identity: candidate.authority,
        allowed_roles: vec![
            neural_stream_memory_ir_core::admission::EvidenceInputRole::DerivedSummary,
        ],
        can_admit: true,
        can_persist: true,
        observed_at: 100,
        valid_until: 200,
    };
    let context = crate::ingestion::AdmissionContext {
        authority,
        repository_parent: epoch(2),
        policy_identity: candidate.policy,
        prior_admissions: Vec::new(),
    };
    let repository = RepositoryIntent {
        transaction_identity:
            neural_stream_memory_ir_store_core::store::TransactionIdentity::from_content(id(20)),
        request_identity: neural_stream_memory_ir_store_core::store::RequestIdentity::from_content(
            id(21),
        ),
        new_epoch_identity: epoch(22),
        next_artifact_set_identity: id(23),
        next_graph_identity: id(24),
        next_status_set_identity: id(25),
        event_identity: id(26),
        authority: neural_stream_memory_ir_store_core::store::AuthorityFacts {
            decision_identity: candidate.authority,
            can_commit: true,
            can_publish: true,
            can_rollback: false,
            observed_at: 100,
            valid_until: 200,
        },
        current_time: 110,
        policy: neural_stream_memory_ir_store_core::store::RepositoryPolicy {
            policy_identity: candidate.policy,
            max_artifact_writes: 8,
            max_edge_changes: 8,
            max_status_changes: 8,
            max_events: 8,
            max_retained_epochs: 8,
            max_artifacts: 32,
            max_prior_outcomes: 8,
        },
    };
    AdmissionIntent {
        artifact_id: "generated-a".to_owned(),
        admission_nonce: [1; 32],
        idempotency_nonce: [2; 32],
        authenticated: true,
        authentication_digest: Some([3; 32]),
        valid_from: Some(90),
        valid_until: Some(300),
        captured_at: Some(100),
        recorded_at: Some(110),
        temporal_digest: [4; 32],
        sensitivity: crate::ingestion::DecodedSensitivity::Public,
        context,
        policy: neural_stream_memory_ir_core::admission::Policy {
            policy_identity: candidate.policy,
            max_provenance: 8,
            max_prior_admissions: 16,
            max_input_age_seconds: 1_000,
            max_future_skew_seconds: 10,
            quarantine_restricted: true,
            allow_redacted: true,
        },
        repository,
        inbound_adapter: "fixture".to_owned(),
    }
}

fn assert_binding(result: Result<(), crate::summary_zoom::lineage::Error>) {
    assert_eq!(format!("{result:?}"), "Err(Binding)");
}

fn assert_ok(result: Result<(), crate::summary_zoom::lineage::Error>) {
    assert_eq!(format!("{result:?}"), "Ok(())");
}

// Pins the artifact spelling and both independent nonzero request nonces.
#[test]
fn validate_intent_rejects_malformed_identity_and_zero_nonces() {
    let candidate = candidate();
    let mut invalid_artifact = intent(&candidate);
    invalid_artifact.artifact_id.clear();
    assert_binding(super::validate_intent(
        &invalid_artifact,
        epoch(2),
        &candidate,
    ));

    let mut missing_admission_nonce = intent(&candidate);
    missing_admission_nonce.admission_nonce = [0; 32];
    assert_binding(super::validate_intent(
        &missing_admission_nonce,
        epoch(2),
        &candidate,
    ));

    let mut missing_idempotency_nonce = intent(&candidate);
    missing_idempotency_nonce.idempotency_nonce = [0; 32];
    assert_binding(super::validate_intent(
        &missing_idempotency_nonce,
        epoch(2),
        &candidate,
    ));
}

// Pins agreement between the planned parent and both reviewed policy identities.
#[test]
fn validate_intent_rejects_parent_or_policy_mismatch() {
    let candidate = candidate();
    let mut wrong_parent = intent(&candidate);
    wrong_parent.context.repository_parent = epoch(3);
    assert_binding(super::validate_intent(&wrong_parent, epoch(2), &candidate));

    let mut wrong_context_policy = intent(&candidate);
    wrong_context_policy.context.policy_identity = id(13);
    assert_binding(super::validate_intent(
        &wrong_context_policy,
        epoch(2),
        &candidate,
    ));

    let mut wrong_admission_policy = intent(&candidate);
    wrong_admission_policy.policy.policy_identity = id(14);
    assert_binding(super::validate_intent(
        &wrong_admission_policy,
        epoch(2),
        &candidate,
    ));
}

// Pins matching current decision identities and positive admission authority.
#[test]
fn validate_intent_rejects_wrong_authority_or_missing_admit_permission() {
    let candidate = candidate();
    let mut wrong_context_authority = intent(&candidate);
    wrong_context_authority.context.authority.decision_identity = id(13);
    assert_binding(super::validate_intent(
        &wrong_context_authority,
        epoch(2),
        &candidate,
    ));

    let mut wrong_repository_authority = intent(&candidate);
    wrong_repository_authority
        .repository
        .authority
        .decision_identity = id(14);
    assert_binding(super::validate_intent(
        &wrong_repository_authority,
        epoch(2),
        &candidate,
    ));

    let mut denied_admission = intent(&candidate);
    denied_admission.context.authority.can_admit = false;
    assert_binding(super::validate_intent(
        &denied_admission,
        epoch(2),
        &candidate,
    ));
}

// Pins persistence authority independently from admission authority.
#[test]
fn validate_intent_rejects_missing_persist_permission() {
    let candidate = candidate();
    let mut intent = intent(&candidate);
    intent.context.authority.can_persist = false;
    assert_binding(super::validate_intent(&intent, epoch(2), &candidate));
}

// Pins future, expired, and non-committable authority as independent denials.
#[test]
fn validate_intent_rejects_invalid_creation_authority() {
    let candidate = candidate();
    let mut future_context = intent(&candidate);
    future_context.context.authority.observed_at = 111;
    assert_binding(super::validate_intent(
        &future_context,
        epoch(2),
        &candidate,
    ));

    let mut expired_context = intent(&candidate);
    expired_context.context.authority.valid_until = 109;
    assert_binding(super::validate_intent(
        &expired_context,
        epoch(2),
        &candidate,
    ));

    let mut no_commit = intent(&candidate);
    no_commit.repository.authority.can_commit = false;
    assert_binding(super::validate_intent(&no_commit, epoch(2), &candidate));
}

// Pins exclusive expiry for the context authority at the repository time.
#[test]
fn validate_intent_rejects_context_authority_expiring_at_current_time() {
    let candidate = candidate();
    let mut admission = intent(&candidate);
    admission.context.authority.valid_until = admission.repository.current_time;
    assert_binding(super::validate_intent(&admission, epoch(2), &candidate));

    admission.context.authority.valid_until = admission.repository.current_time + 1;
    assert_ok(super::validate_intent(&admission, epoch(2), &candidate));
}

// Pins equality as allowed for observed-at, independently of exclusive expiry.
#[test]
fn validate_intent_accepts_observation_at_current_time() {
    let candidate = candidate();
    let mut context_equal = intent(&candidate);
    context_equal.context.authority.observed_at = context_equal.repository.current_time;
    context_equal.context.authority.valid_until = context_equal.repository.current_time + 1;
    assert_ok(super::validate_intent(&context_equal, epoch(2), &candidate));

    let mut repository_equal = intent(&candidate);
    repository_equal.repository.authority.observed_at = repository_equal.repository.current_time;
    repository_equal.repository.authority.valid_until =
        repository_equal.repository.current_time + 1;
    assert_ok(super::validate_intent(
        &repository_equal,
        epoch(2),
        &candidate,
    ));
}

// Pins the distinct publication capability after commit authority is present.
#[test]
fn validate_intent_rejects_missing_publish_permission() {
    let candidate = candidate();
    let mut intent = intent(&candidate);
    intent.repository.authority.can_publish = false;
    assert_binding(super::validate_intent(&intent, epoch(2), &candidate));
}

// Pins current repository authority time checks independently of context facts.
#[test]
fn validate_intent_rejects_invalid_repository_authority_time() {
    let candidate = candidate();
    let mut future_repository = intent(&candidate);
    future_repository.repository.authority.observed_at = 111;
    assert_binding(super::validate_intent(
        &future_repository,
        epoch(2),
        &candidate,
    ));

    let mut expired_repository = intent(&candidate);
    expired_repository.repository.authority.valid_until = 109;
    assert_binding(super::validate_intent(
        &expired_repository,
        epoch(2),
        &candidate,
    ));
}

// Pins exclusive expiry for the repository authority at the repository time.
#[test]
fn validate_intent_rejects_repository_authority_expiring_at_current_time() {
    let candidate = candidate();
    let mut admission = intent(&candidate);
    admission.repository.authority.valid_until = admission.repository.current_time;
    assert_binding(super::validate_intent(&admission, epoch(2), &candidate));

    admission.repository.authority.valid_until = admission.repository.current_time + 1;
    assert_ok(super::validate_intent(&admission, epoch(2), &candidate));
}
