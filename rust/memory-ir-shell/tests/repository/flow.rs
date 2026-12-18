mod support;

type TestResult = Result<(), &'static str>;

fn observed(
    outcome: neural_stream_memory_ir_shell::commit::ExecutionOutcome,
) -> Result<neural_stream_memory_ir_shell::commit::RepositoryReceipt, &'static str> {
    if let neural_stream_memory_ir_shell::commit::ExecutionOutcome::Observed(receipt) = outcome {
        Ok(receipt)
    } else {
        Err("expected an observed receipt")
    }
}

fn transaction_plan()
-> Result<neural_stream_memory_ir_store_core::store::TransactionPlan, &'static str> {
    let state = support::state()?;
    let request = support::request()?;
    let decision = neural_stream_memory_ir_store_core::store::decide_transaction(
        &state,
        request,
        support::policy(),
    )
    .map_err(|_error| "repository request must produce a plan")?;
    if let neural_stream_memory_ir_store_core::store::TransactionDecision::Plan(plan) = decision {
        Ok(*plan)
    } else {
        Err("repository request must produce a plan")
    }
}

fn atomic_observation(
    transaction_identity: neural_stream_memory_ir_store_core::store::TransactionIdentity,
    transition_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> neural_stream_memory_ir_shell::commit::AtomicObservation {
    neural_stream_memory_ir_shell::commit::AtomicObservation {
        transaction_identity,
        transition_epoch,
        phases: vec![
            neural_stream_memory_ir_store_core::store::ObservedPhase::Prepared,
            neural_stream_memory_ir_store_core::store::ObservedPhase::Committed,
        ],
        adapter_identity: "controlled-atomic-adapter.v1".to_string(),
        canonical_content: Vec::new(),
        canonical_manifests: Vec::new(),
    }
}

#[test]
fn commit_precedes_current_authority_publication_and_receipt() -> TestResult {
    let mut host = support::FakeHost::healthy()?;
    let receipt = observed(
        neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            support::request()?,
            support::policy(),
            &[],
        )
        .map_err(|_error| "healthy transaction must execute")?,
    )?;
    assert_eq!(
        host.calls,
        ["load", "atomic", "authority", "publish", "receipt"]
    );
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::commit::ExecutionStatus::Published
    );
    assert_eq!(
        receipt.observed_phases,
        ["prepared", "committed", "published"]
    );
    assert_eq!(host.state.active_epoch.identity(), support::epoch(23));
    assert_eq!(host.receipts.len(), 1);
    assert!(!receipt.evidence_deleted);
    Ok(())
}

#[test]
fn failure_before_commit_leaves_no_partial_or_active_state() -> TestResult {
    let mut host = support::FakeHost::healthy()?;
    host.atomic_phases = vec![
        neural_stream_memory_ir_store_core::store::ObservedPhase::Prepared,
        neural_stream_memory_ir_store_core::store::ObservedPhase::FailedBeforeCommit,
    ];
    let receipt = observed(
        neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            support::request()?,
            support::policy(),
            &[],
        )
        .map_err(|_error| "pre-commit failure must produce a receipt")?,
    )?;
    assert_eq!(host.calls, ["load", "atomic", "receipt"]);
    assert_eq!(host.state.active_epoch.identity(), support::epoch(2));
    assert_eq!(host.state.artifacts.len(), 1);
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::commit::ExecutionStatus::FailedBeforeCommit
    );
    assert_eq!(
        receipt.observed_phases,
        ["prepared", "failed-before-commit"]
    );
    Ok(())
}

// Rule: an empty atomic phase observation is not a usable transaction result.
#[test]
fn empty_atomic_phases_are_rejected_before_receipt_recording() {
    let mut host = support::FakeHost::healthy().expect("healthy host fixture");
    host.atomic_phases.clear();
    assert_eq!(
        neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            support::request().expect("valid request fixture"),
            support::policy(),
            &[],
        ),
        Err(neural_stream_memory_ir_shell::commit::ExecutionFailure::AtomicObservationMismatch)
    );
    assert_eq!(host.calls, ["load", "atomic"]);
}

#[test]
fn expired_authority_leaves_committed_epoch_unpublished() -> TestResult {
    let mut host = support::FakeHost::healthy()?;
    host.authority.current_time = 250;
    let receipt = observed(
        neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            support::request()?,
            support::policy(),
            &[],
        )
        .map_err(|_error| "expired publication authority must stop safely")?,
    )?;
    assert_eq!(host.calls, ["load", "atomic", "authority", "receipt"]);
    assert_eq!(host.state.active_epoch.identity(), support::epoch(2));
    assert_eq!(host.state.retained_epochs.len(), 2);
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::commit::ExecutionStatus::CommittedUnpublished
    );
    assert_eq!(receipt.observed_phases, ["prepared", "committed"]);
    Ok(())
}

#[test]
fn publication_failure_is_not_reported_as_active() -> TestResult {
    let mut host = support::FakeHost::healthy()?;
    host.pointer_phase =
        neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationFailed;
    host.pointer_durable = false;
    let receipt = observed(
        neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            support::request()?,
            support::policy(),
            &[],
        )
        .map_err(|_error| "publication failure must produce a receipt")?,
    )?;
    assert_eq!(host.state.active_epoch.identity(), support::epoch(2));
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::commit::ExecutionStatus::CommittedUnpublished
    );
    assert_eq!(receipt.observed_phases.last(), Some(&"publication-failed"));
    assert!(matches!(
        receipt.publication_adapter.as_deref(),
        Some(value) if !value.is_empty()
    ));
    assert!(!receipt.evidence_deleted);
    Ok(())
}

// Rule: publication uncertainty remains explicit even if a durability signal is present.
#[test]
fn uncertain_publication_is_not_relabelled_published_by_durability_signal() -> TestResult {
    let mut host = support::FakeHost::healthy()?;
    host.pointer_phase =
        neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationUncertain;
    host.pointer_durable = true;
    let receipt = observed(
        neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            support::request()?,
            support::policy(),
            &[],
        )
        .map_err(|_error| "uncertain pointer observation must produce a receipt")?,
    )?;
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::commit::ExecutionStatus::PublicationUncertain
    );
    Ok(())
}

// Rule: a Published phase without observed durability cannot claim successful publication.
#[test]
fn published_pointer_without_durability_is_committed_unpublished() -> TestResult {
    let mut host = support::FakeHost::healthy()?;
    host.pointer_durable = false;
    let receipt = observed(
        neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            support::request()?,
            support::policy(),
            &[],
        )
        .map_err(|_error| "non-durable pointer observation must produce a receipt")?,
    )?;
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::commit::ExecutionStatus::CommittedUnpublished
    );
    Ok(())
}

// Rule: a PublicationUncertain pointer phase is valid and remains uncertain in the receipt.
#[test]
fn uncertain_pointer_phase_is_accepted_and_recorded() -> TestResult {
    let mut host = support::FakeHost::healthy()?;
    host.pointer_phase =
        neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationUncertain;
    host.pointer_durable = false;
    let receipt = observed(
        neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            support::request()?,
            support::policy(),
            &[],
        )
        .map_err(|_error| "uncertain pointer phase must produce a receipt")?,
    )?;
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::commit::ExecutionStatus::PublicationUncertain
    );
    assert_eq!(
        receipt.observed_phases.last(),
        Some(&"publication-uncertain")
    );
    Ok(())
}

// Rule: after a durable commit, a failed pointer port or a pointer
// observation that does not bind the request (another epoch, a
// non-terminal phase) is no observed publication, but the pointer may have
// moved: the publication is recorded as uncertain, with no publication
// adapter or phase, unlike a publication that was never attempted.
#[test]
fn unusable_pointer_observation_records_publication_uncertain() -> TestResult {
    enum Unusable {
        PortFails,
        OtherEpoch,
        NonterminalPhase,
    }

    for unusable in [
        Unusable::PortFails,
        Unusable::OtherEpoch,
        Unusable::NonterminalPhase,
    ] {
        let mut host = support::FakeHost::healthy()?;
        match unusable {
            Unusable::PortFails => host.pointer_fails = true,
            Unusable::OtherEpoch => host.pointer_epoch = Some(support::epoch(99)),
            Unusable::NonterminalPhase => {
                host.pointer_phase =
                    neural_stream_memory_ir_store_core::store::ObservedPhase::Prepared;
            }
        }
        let receipt = observed(
            neural_stream_memory_ir_shell::commit::execute_transaction(
                &mut host,
                support::request()?,
                support::policy(),
                &[],
            )
            .map_err(|_error| "an unusable pointer observation must still be receipted")?,
        )?;
        assert_eq!(
            (
                receipt.status,
                receipt.observed_phases.as_slice(),
                receipt.authority_binding.as_deref(),
                receipt.publication_adapter.as_deref()
            ),
            (
                neural_stream_memory_ir_shell::commit::ExecutionStatus::PublicationUncertain,
                ["prepared", "committed"].as_slice(),
                Some("animus-authority-binding"),
                None
            )
        );
        assert_eq!(
            host.calls,
            ["load", "atomic", "authority", "publish", "receipt"]
        );
        assert_eq!(host.receipts, [receipt]);
    }
    Ok(())
}

// Rule: the receipt of a failed pointer port records the commit once, and
// a retry resumes the publication without committing again.
#[test]
fn failed_pointer_port_is_recorded_then_resumed() -> TestResult {
    let mut host = support::FakeHost::healthy()?;
    host.retain_outcomes = true;
    host.pointer_fails = true;
    let uncertain = observed(
        neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            support::request()?,
            support::policy(),
            &[],
        )
        .map_err(|_error| "a failed pointer port after commit must be receipted")?,
    )?;
    assert_eq!(
        uncertain.status,
        neural_stream_memory_ir_shell::commit::ExecutionStatus::PublicationUncertain
    );
    assert_eq!(host.state.active_epoch.identity(), support::epoch(2));
    host.pointer_fails = false;
    let resumed = observed(
        neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            support::request()?,
            support::policy(),
            &[],
        )
        .map_err(|_error| "the retry must resume publication")?,
    )?;
    assert_eq!(
        resumed.status,
        neural_stream_memory_ir_shell::commit::ExecutionStatus::Published
    );
    assert_eq!(
        host.calls,
        [
            "load",
            "atomic",
            "authority",
            "publish",
            "receipt",
            "load",
            "authority",
            "publish",
            "receipt"
        ]
    );
    assert_eq!(host.receipts, [uncertain, resumed]);
    assert_eq!(host.state.active_epoch.identity(), support::epoch(23));
    Ok(())
}

// Rule: a failed receipt write returns the receipt of the effects that
// happened, never success, and the caller records it without a second effect.
#[test]
fn receipt_adapter_failure_returns_the_unrecorded_receipt() -> TestResult {
    let mut host = support::FakeHost::healthy()?;
    host.receipt_fails = true;
    let result = neural_stream_memory_ir_shell::commit::execute_transaction(
        &mut host,
        support::request()?,
        support::policy(),
        &[],
    );
    let Err(neural_stream_memory_ir_shell::commit::ExecutionFailure::ReceiptUnrecorded(receipt)) =
        result
    else {
        return Err("a failed receipt write must return the unrecorded receipt");
    };
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::commit::ExecutionStatus::Published
    );
    assert_eq!(
        host.calls,
        ["load", "atomic", "authority", "publish", "receipt"]
    );
    assert!(host.receipts.is_empty());
    host.receipt_fails = false;
    neural_stream_memory_ir_shell::commit::ReceiptPort::record_receipt(&mut host, &receipt)
        .map_err(|_error| "the carried receipt must record")?;
    assert_eq!(host.receipts, [*receipt]);
    assert_eq!(
        host.calls,
        [
            "load",
            "atomic",
            "authority",
            "publish",
            "receipt",
            "receipt"
        ]
    );
    assert_eq!(host.state.active_epoch.identity(), support::epoch(23));
    Ok(())
}

// Rule: when no current authority is observed after a durable commit, the
// commit is recorded as committed and unpublished, not dropped with an error.
#[test]
fn authority_failure_after_commit_records_committed_unpublished() -> TestResult {
    let mut host = support::FakeHost::healthy()?;
    host.authority_fails = true;
    let receipt = observed(
        neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            support::request()?,
            support::policy(),
            &[],
        )
        .map_err(|_error| "an authority failure after commit must still record a receipt")?,
    )?;
    assert_eq!(host.calls, ["load", "atomic", "authority", "receipt"]);
    assert_eq!(
        receipt.status,
        neural_stream_memory_ir_shell::commit::ExecutionStatus::CommittedUnpublished
    );
    assert_eq!(receipt.observed_phases, ["prepared", "committed"]);
    assert_eq!(receipt.authority_binding, None);
    assert_eq!(receipt.publication_adapter, None);
    assert_eq!(host.receipts, [receipt]);
    assert_eq!(host.state.active_epoch.identity(), support::epoch(2));
    assert_eq!(host.state.retained_epochs.len(), 2);
    Ok(())
}

fn replayed_phase(
    outcome: neural_stream_memory_ir_shell::commit::ExecutionOutcome,
) -> Option<neural_stream_memory_ir_store_core::store::ObservedPhase> {
    if let neural_stream_memory_ir_shell::commit::ExecutionOutcome::Replay(prior) = outcome {
        Some(prior.phase)
    } else {
        None
    }
}

// Rule: an exact replay of a committed transaction the pointer never
// published resumes publication under current authority, once.
#[test]
fn replay_of_committed_transaction_resumes_publication() -> TestResult {
    let mut host = support::FakeHost::healthy()?;
    host.retain_outcomes = true;
    host.authority.current_time = 250;
    let unpublished = observed(
        neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            support::request()?,
            support::policy(),
            &[],
        )
        .map_err(|_error| "expired authority must stop after commit")?,
    )?;
    assert_eq!(
        unpublished.status,
        neural_stream_memory_ir_shell::commit::ExecutionStatus::CommittedUnpublished
    );
    host.authority.current_time = 150;
    let resumed = observed(
        neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            support::request()?,
            support::policy(),
            &[],
        )
        .map_err(|_error| "a replayed commit must resume publication")?,
    )?;
    assert_eq!(
        resumed.status,
        neural_stream_memory_ir_shell::commit::ExecutionStatus::Published
    );
    assert_eq!(resumed.observed_phases, ["committed", "published"]);
    assert_eq!(
        resumed.transaction_adapter,
        "neural-stream.memory-repository-prior-outcome.v1"
    );
    assert_eq!(resumed.parent_epoch_blake3, unpublished.parent_epoch_blake3);
    assert_eq!(
        resumed.transition_epoch_blake3,
        unpublished.transition_epoch_blake3
    );
    assert!(!resumed.rollback_transition);
    assert_eq!(
        host.calls,
        [
            "load",
            "atomic",
            "authority",
            "receipt",
            "load",
            "authority",
            "publish",
            "receipt"
        ]
    );
    assert_eq!(host.receipts, [unpublished, resumed]);
    assert_eq!(host.state.active_epoch.identity(), support::epoch(23));
    let replay = neural_stream_memory_ir_shell::commit::execute_transaction(
        &mut host,
        support::request()?,
        support::policy(),
        &[],
    )
    .map_err(|_error| "a published replay must return its prior outcome")?;
    assert_eq!(
        replayed_phase(replay),
        Some(neural_stream_memory_ir_store_core::store::ObservedPhase::Published)
    );
    assert_eq!(host.calls.len(), 9);
    assert_eq!(host.receipts.len(), 2);
    Ok(())
}

// Rule: a replay resumes a publication that failed before the pointer moved.
#[test]
fn replay_of_failed_publication_resumes_publication() -> TestResult {
    let mut host = support::FakeHost::healthy()?;
    host.retain_outcomes = true;
    host.pointer_phase =
        neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationFailed;
    host.pointer_durable = false;
    let failed = observed(
        neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            support::request()?,
            support::policy(),
            &[],
        )
        .map_err(|_error| "a failed publication must produce a receipt")?,
    )?;
    assert_eq!(failed.observed_phases.last(), Some(&"publication-failed"));
    host.pointer_phase = neural_stream_memory_ir_store_core::store::ObservedPhase::Published;
    host.pointer_durable = true;
    let resumed = observed(
        neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            support::request()?,
            support::policy(),
            &[],
        )
        .map_err(|_error| "a replayed failed publication must resume")?,
    )?;
    assert_eq!(
        resumed.status,
        neural_stream_memory_ir_shell::commit::ExecutionStatus::Published
    );
    assert_eq!(resumed.observed_phases, ["publication-failed", "published"]);
    assert_eq!(
        host.calls.iter().filter(|call| **call == "atomic").count(),
        1
    );
    assert_eq!(host.state.active_epoch.identity(), support::epoch(23));
    Ok(())
}

// Rule: a replayed commit stays unpublished, with no new effect or receipt,
// while current authority is absent or does not permit publication.
#[test]
fn replay_of_committed_transaction_without_current_authority_is_returned() -> TestResult {
    let mut host = support::FakeHost::healthy()?;
    host.retain_outcomes = true;
    host.authority.current_time = 250;
    observed(
        neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            support::request()?,
            support::policy(),
            &[],
        )
        .map_err(|_error| "expired authority must stop after commit")?,
    )?;
    let expired = neural_stream_memory_ir_shell::commit::execute_transaction(
        &mut host,
        support::request()?,
        support::policy(),
        &[],
    )
    .map_err(|_error| "an unauthorized replay must return its prior outcome")?;
    host.authority_fails = true;
    let unobserved = neural_stream_memory_ir_shell::commit::execute_transaction(
        &mut host,
        support::request()?,
        support::policy(),
        &[],
    )
    .map_err(|_error| "a replay without authority must return its prior outcome")?;
    let committed = Some(neural_stream_memory_ir_store_core::store::ObservedPhase::Committed);
    assert_eq!(replayed_phase(expired), committed);
    assert_eq!(replayed_phase(unobserved), committed);
    assert_eq!(
        host.calls,
        [
            "load",
            "atomic",
            "authority",
            "receipt",
            "load",
            "authority",
            "load",
            "authority"
        ]
    );
    assert_eq!(host.receipts.len(), 1);
    assert_eq!(host.state.active_epoch.identity(), support::epoch(2));
    Ok(())
}

/// A second transaction on the same parent, with its own identities and
/// artifact.
fn other_request()
-> Result<neural_stream_memory_ir_store_core::store::TransactionRequest, &'static str> {
    let mut request = support::request()?;
    request.transaction_identity =
        neural_stream_memory_ir_store_core::store::TransactionIdentity::from_content(
            support::content(50),
        );
    request.idempotency_identity =
        neural_stream_memory_ir_store_core::store::IdempotencyIdentity::from_content(
            support::content(51),
        );
    request.request_identity =
        neural_stream_memory_ir_store_core::store::RequestIdentity::from_content(support::content(
            52,
        ));
    request.new_epoch_identity = support::epoch(53);
    request.next_artifact_set_identity = support::content(54);
    request.next_graph_identity = support::content(55);
    request.next_status_set_identity = support::content(56);
    request.artifact_writes = vec![support::artifact("other", 57, false)?];
    let other = neural_stream_memory_ir_contracts_core::ArtifactId::parse("other")
        .map_err(|_error| "other identity must validate")?;
    request.edge_changes[0].target = other.clone();
    request.status_changes[0].artifact_id = other;
    request.events[0].event_identity = support::content(58);
    Ok(request)
}

fn publishes(host: &support::FakeHost) -> usize {
    host.calls.iter().filter(|call| **call == "publish").count()
}

fn unpublished_commit() -> Result<support::FakeHost, &'static str> {
    let mut host = support::FakeHost::healthy()?;
    host.retain_outcomes = true;
    host.authority.current_time = 250;
    observed(
        neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            support::request()?,
            support::policy(),
            &[],
        )
        .map_err(|_error| "expired authority must stop after commit")?,
    )?;
    host.authority.current_time = 150;
    Ok(host)
}

// Rule: once another epoch is published over a replayed commit's parent, the
// replay publishes nothing, so a late retry cannot roll the pointer back.
#[test]
fn replay_after_a_newer_publication_is_returned_without_effect() -> TestResult {
    let mut host = unpublished_commit()?;
    let newer = observed(
        neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            other_request()?,
            support::policy(),
            &[],
        )
        .map_err(|_error| "a second transaction on the parent must publish")?,
    )?;
    assert_eq!(
        newer.status,
        neural_stream_memory_ir_shell::commit::ExecutionStatus::Published
    );
    let retry = neural_stream_memory_ir_shell::commit::execute_transaction(
        &mut host,
        support::request()?,
        support::policy(),
        &[],
    )
    .map_err(|_error| "a stale replay must return its prior outcome")?;
    assert_eq!(
        replayed_phase(retry),
        Some(neural_stream_memory_ir_store_core::store::ObservedPhase::Committed)
    );
    assert_eq!(host.state.active_epoch.identity(), support::epoch(53));
    assert_eq!(publishes(&host), 1);
    assert_eq!(host.receipts.len(), 2);
    Ok(())
}

// Rule: a host that keeps its outcome at Committed after the resumed
// publication does not get that publication again on the next retry.
#[test]
fn replay_after_its_resumed_publication_is_not_published_again() -> TestResult {
    let mut host = unpublished_commit()?;
    let resumed = observed(
        neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            support::request()?,
            support::policy(),
            &[],
        )
        .map_err(|_error| "a replayed commit must resume publication")?,
    )?;
    assert_eq!(
        resumed.status,
        neural_stream_memory_ir_shell::commit::ExecutionStatus::Published
    );
    for outcome in &mut host.state.prior_outcomes {
        outcome.phase = neural_stream_memory_ir_store_core::store::ObservedPhase::Committed;
    }
    let retry = neural_stream_memory_ir_shell::commit::execute_transaction(
        &mut host,
        support::request()?,
        support::policy(),
        &[],
    )
    .map_err(|_error| "a replay after publication must return its prior outcome")?;
    assert_eq!(
        replayed_phase(retry),
        Some(neural_stream_memory_ir_store_core::store::ObservedPhase::Committed)
    );
    assert_eq!(publishes(&host), 1);
    assert_eq!(host.receipts.len(), 2);
    assert_eq!(host.state.active_epoch.identity(), support::epoch(23));
    Ok(())
}

// Rule: the absent authority decision authorizes nothing, even when the
// authority port reports it, so such a replay publishes nothing.
#[test]
fn replay_naming_the_absent_authority_decision_is_returned_without_effect() -> TestResult {
    let mut host = unpublished_commit()?;
    let absent = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);
    host.authority.facts.decision_identity = absent;
    let mut replay = support::request()?;
    replay.authority.decision_identity = absent;
    let retry = neural_stream_memory_ir_shell::commit::execute_transaction(
        &mut host,
        replay,
        support::policy(),
        &[],
    )
    .map_err(|_error| "an unauthorized replay must return its prior outcome")?;
    assert_eq!(
        replayed_phase(retry),
        Some(neural_stream_memory_ir_store_core::store::ObservedPhase::Committed)
    );
    assert_eq!(publishes(&host), 0);
    assert_eq!(host.receipts.len(), 1);
    assert_eq!(host.state.active_epoch.identity(), support::epoch(2));
    Ok(())
}

// Rule: a resumed publication targets the request's own epoch, so a retained
// outcome naming another publication epoch is refused, not published.
#[test]
fn replay_of_an_outcome_bound_to_another_epoch_is_refused() -> TestResult {
    let mut host = support::FakeHost::healthy()?;
    let request = support::request()?;
    host.state
        .prior_outcomes
        .push(neural_stream_memory_ir_store_core::store::PriorOutcome {
            transaction_identity: request.transaction_identity,
            idempotency_identity: request.idempotency_identity,
            request_identity: request.request_identity,
            expected_parent: request.expected_parent,
            transition_epoch: request.new_epoch_identity,
            publication_epoch: support::epoch(1),
            phase: neural_stream_memory_ir_store_core::store::ObservedPhase::Committed,
        });
    assert_eq!(
        neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            request,
            support::policy(),
            &[],
        ),
        Err(neural_stream_memory_ir_shell::commit::ExecutionFailure::Domain(
            neural_stream_memory_ir_store_core::store::TransitionError::RecoveryIdentityMismatch
        ))
    );
    assert_eq!(publishes(&host), 0);
    assert!(host.receipts.is_empty());
    assert_eq!(host.state.active_epoch.identity(), support::epoch(2));
    Ok(())
}

// Rule: a retained outcome whose recovery can publish nothing is replayed
// from the loaded state alone, without asking for authority.
#[test]
fn replay_of_a_settled_outcome_only_loads_state() -> TestResult {
    for phase in [
        neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationUncertain,
        neural_stream_memory_ir_store_core::store::ObservedPhase::Prepared,
        neural_stream_memory_ir_store_core::store::ObservedPhase::FailedBeforeCommit,
    ] {
        let mut host = support::FakeHost::healthy()?;
        let request = support::request()?;
        host.state
            .prior_outcomes
            .push(neural_stream_memory_ir_store_core::store::PriorOutcome {
                transaction_identity: request.transaction_identity,
                idempotency_identity: request.idempotency_identity,
                request_identity: request.request_identity,
                expected_parent: request.expected_parent,
                transition_epoch: request.new_epoch_identity,
                publication_epoch: request.new_epoch_identity,
                phase,
            });
        let outcome = neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            request,
            support::policy(),
            &[],
        )
        .map_err(|_error| "a settled replay must return its prior outcome")?;
        assert_eq!(replayed_phase(outcome), Some(phase));
        assert_eq!(host.calls, ["load"]);
    }
    Ok(())
}

#[test]
fn authorized_rollback_republishes_retained_epoch_and_keeps_evidence() -> TestResult {
    let mut host = support::FakeHost::healthy()?;
    let mut request = support::request()?;
    request.mode = neural_stream_memory_ir_store_core::store::TransactionMode::Rollback {
        target: support::epoch(1),
    };
    request.artifact_writes.clear();
    request.edge_changes.clear();
    request.status_changes.clear();
    request.events[0].kind = neural_stream_memory_ir_store_core::store::EventKind::RollbackPlanned;
    let receipt = observed(
        neural_stream_memory_ir_shell::commit::execute_transaction(
            &mut host,
            request,
            support::policy(),
            &[],
        )
        .map_err(|_error| "authorized rollback must execute")?,
    )?;
    assert!(receipt.rollback_transition);
    assert!(!receipt.evidence_deleted);
    assert_eq!(host.state.active_epoch.identity(), support::epoch(1));
    assert_eq!(host.state.artifacts.len(), 1);
    assert!(host.state.artifacts[0].is_evidence);
    assert_eq!(host.state.retained_epochs.len(), 2);
    Ok(())
}

#[test]
fn exact_replay_returns_prior_outcome_without_an_effect() -> TestResult {
    let mut host = support::FakeHost::healthy()?;
    let request = support::request()?;
    host.state
        .prior_outcomes
        .push(neural_stream_memory_ir_store_core::store::PriorOutcome {
            transaction_identity: request.transaction_identity,
            idempotency_identity: request.idempotency_identity,
            request_identity: request.request_identity,
            expected_parent: request.expected_parent,
            transition_epoch: request.new_epoch_identity,
            publication_epoch: request.new_epoch_identity,
            phase: neural_stream_memory_ir_store_core::store::ObservedPhase::Published,
        });
    let outcome = neural_stream_memory_ir_shell::commit::execute_transaction(
        &mut host,
        request,
        support::policy(),
        &[],
    )
    .map_err(|_error| "exact replay must return its prior outcome")?;
    assert!(matches!(
        outcome,
        neural_stream_memory_ir_shell::commit::ExecutionOutcome::Replay(_)
    ));
    assert_eq!(host.calls, ["load"]);
    assert!(host.receipts.is_empty());
    assert_eq!(host.state.active_epoch.identity(), support::epoch(2));
    Ok(())
}

// Rule: a receipt must bind the transaction identity admitted by its plan.
#[test]
fn receipt_rejects_mismatched_transaction_identity() -> TestResult {
    let plan = transaction_plan()?;
    let atomic = atomic_observation(
        neural_stream_memory_ir_store_core::store::TransactionIdentity::from_content(
            support::content(99),
        ),
        plan.epoch.identity(),
    );
    let authority = neural_stream_memory_ir_shell::commit::AuthorityObservation {
        facts: support::authority(),
        binding_identity: "animus-authority-binding".to_string(),
        current_time: 150,
    };
    let pointer = neural_stream_memory_ir_shell::commit::PointerObservation {
        epoch: plan.publication.epoch,
        phase: neural_stream_memory_ir_store_core::store::ObservedPhase::Published,
        adapter_identity: "controlled-pointer-adapter.v1".to_string(),
        durability_observed: true,
    };
    assert_eq!(
        neural_stream_memory_ir_shell::commit::build_receipt(
            neural_stream_memory_ir_shell::commit::ReceiptInput {
                plan: &plan,
                parent: support::epoch(2),
                atomic: &atomic,
                authority: Some(&authority),
                pointer: Some(&pointer),
                status: neural_stream_memory_ir_shell::commit::ExecutionStatus::Published,
            },
        ),
        Err(neural_stream_memory_ir_shell::commit::ExecutionFailure::ReceiptProjection)
    );
    Ok(())
}

// Rule: a receipt must bind the transition epoch admitted by its plan.
#[test]
fn receipt_rejects_mismatched_transition_epoch() -> TestResult {
    let plan = transaction_plan()?;
    let atomic = atomic_observation(plan.transaction_identity, support::epoch(99));
    let authority = neural_stream_memory_ir_shell::commit::AuthorityObservation {
        facts: support::authority(),
        binding_identity: "animus-authority-binding".to_string(),
        current_time: 150,
    };
    let pointer = neural_stream_memory_ir_shell::commit::PointerObservation {
        epoch: plan.publication.epoch,
        phase: neural_stream_memory_ir_store_core::store::ObservedPhase::Published,
        adapter_identity: "controlled-pointer-adapter.v1".to_string(),
        durability_observed: true,
    };
    assert_eq!(
        neural_stream_memory_ir_shell::commit::build_receipt(
            neural_stream_memory_ir_shell::commit::ReceiptInput {
                plan: &plan,
                parent: support::epoch(2),
                atomic: &atomic,
                authority: Some(&authority),
                pointer: Some(&pointer),
                status: neural_stream_memory_ir_shell::commit::ExecutionStatus::Published,
            },
        ),
        Err(neural_stream_memory_ir_shell::commit::ExecutionFailure::ReceiptProjection)
    );
    Ok(())
}

fn identity_hex(byte: u8) -> String {
    blake3::Hash::from_bytes([byte; 32]).to_hex().to_string()
}

struct ExpectedScenario {
    id: &'static str,
    status: &'static str,
    phases: &'static [&'static str],
    active_epoch: u8,
    artifact_count: u16,
    evidence_retained: bool,
}

// Rule: the campaign exposes every exact scenario row, receipt, and recovery decision.
#[test]
fn campaign_reports_exact_scenario_rows_receipts_and_recovery() -> TestResult {
    let output = neural_stream_memory_ir_shell::commit::evaluate_campaign()
        .map_err(|_error| "deterministic commit campaign must complete")?;
    assert_eq!(output.schema, "neural-stream.memory-repository-campaign.v1");
    assert_eq!([output.all_passed], [true]);
    let expected_scenarios = [
        ExpectedScenario {
            id: "commit-success",
            status: "published",
            phases: &["prepared", "committed", "published"],
            active_epoch: 23,
            artifact_count: 2,
            evidence_retained: true,
        },
        ExpectedScenario {
            id: "crash-before-commit",
            status: "failed-before-commit",
            phases: &["prepared", "failed-before-commit"],
            active_epoch: 2,
            artifact_count: 1,
            evidence_retained: true,
        },
        ExpectedScenario {
            id: "crash-after-commit",
            status: "committed-unpublished",
            phases: &["prepared", "committed"],
            active_epoch: 2,
            artifact_count: 2,
            evidence_retained: true,
        },
        ExpectedScenario {
            id: "failure-during-publication",
            status: "committed-unpublished",
            phases: &["prepared", "committed", "publication-failed"],
            active_epoch: 2,
            artifact_count: 2,
            evidence_retained: true,
        },
        ExpectedScenario {
            id: "uncertain-after-rename",
            status: "publication-uncertain",
            phases: &["prepared", "committed", "publication-uncertain"],
            active_epoch: 2,
            artifact_count: 2,
            evidence_retained: true,
        },
        ExpectedScenario {
            id: "authorized-rollback",
            status: "published",
            phases: &["prepared", "committed", "published"],
            active_epoch: 1,
            artifact_count: 1,
            evidence_retained: true,
        },
    ];
    assert_eq!(output.scenarios.len(), expected_scenarios.len());
    for (scenario, expected) in output.scenarios.iter().zip(expected_scenarios) {
        assert_eq!(scenario.id, expected.id);
        assert_eq!(scenario.status, expected.status);
        assert_eq!(scenario.observed_phases.as_slice(), expected.phases);
        assert_eq!(
            scenario.active_epoch_blake3,
            identity_hex(expected.active_epoch)
        );
        assert_eq!(scenario.artifact_count, expected.artifact_count);
        assert_eq!(scenario.evidence_retained, expected.evidence_retained);
        assert_eq!(scenario.receipt_blake3.len(), 64);
        let receipt_is_lower_hex = scenario
            .receipt_blake3
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase());
        assert_eq!([receipt_is_lower_hex], [true]);
    }
    let expected_recovery = [
        ("prepared", "abort-prepared"),
        ("committed", "publish"),
        ("publication-failed", "publish"),
        ("publication-uncertain", "committed-unpublished"),
        ("published", "acknowledge"),
        ("acknowledged", "complete"),
        ("failed-before-commit", "stop-before-commit"),
    ];
    assert_eq!(output.recovery.len(), expected_recovery.len());
    for (row, (phase, decision)) in output.recovery.iter().zip(expected_recovery) {
        assert_eq!(row.phase, phase);
        assert_eq!(row.decision, decision);
    }
    Ok(())
}
