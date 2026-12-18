/// Result of one shell operation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ExecutionOutcome {
    /// Exact replay returned a prior observed outcome without another effect.
    Replay(neural_stream_memory_ir_store_core::store::PriorOutcome),
    /// New adapter observations produced a bounded receipt.
    Observed(super::evidence::RepositoryReceipt),
}

/// Execute an admitted repository request through narrow outbound ports.
pub fn execute_transaction<Host>(
    host: &mut Host,
    request: neural_stream_memory_ir_store_core::store::TransactionRequest,
    policy: neural_stream_memory_ir_store_core::store::RepositoryPolicy,
    canonical: &[super::ports::CanonicalWrite],
) -> Result<ExecutionOutcome, super::issue::ExecutionFailure>
where
    Host: super::ports::StatePort
        + super::ports::AtomicCommitPort
        + super::ports::AuthorityPort
        + super::ports::ActivePointerPort
        + super::ports::ReceiptPort,
{
    validate_canonical(&request.artifact_writes, canonical)?;
    let state = host.load_state()?;
    let parent = state.active_epoch.identity();
    // Resuming a retained, unpublished commit needs the plan admitted for this
    // request, rebuilt from the request itself; keep a copy only in that case.
    let retained = state
        .prior_outcomes
        .iter()
        .any(|outcome| {
            outcome.transaction_identity == request.transaction_identity
                && is_publication_pending(outcome.phase)
        })
        .then(|| request.clone());
    let decision =
        neural_stream_memory_ir_store_core::store::decide_transaction(&state, request, policy)?;
    if let neural_stream_memory_ir_store_core::store::TransactionDecision::Replay(outcome) =
        decision
    {
        // Resume only from the parent the commit was planned on: once the
        // pointer has moved on, publishing would roll back a newer epoch or
        // repeat this one. The absent decision authorizes nothing.
        return match retained {
            Some(request)
                if is_publication_pending(outcome.phase)
                    && outcome.expected_parent == parent
                    && request.authority.decision_identity.digest_bytes() != [0; 32] =>
            {
                resume_publication(host, &retained_plan(request, policy), outcome)
            }
            _ => Ok(ExecutionOutcome::Replay(outcome)),
        };
    }
    let neural_stream_memory_ir_store_core::store::TransactionDecision::Plan(plan) = decision
    else {
        return Err(super::issue::ExecutionFailure::Domain(
            neural_stream_memory_ir_store_core::store::TransitionError::TransactionReplayConflict,
        ));
    };
    execute_plan(host, &plan, parent, canonical)
}

fn validate_canonical(
    records: &[neural_stream_memory_ir_store_core::store::ArtifactRecord],
    canonical: &[super::ports::CanonicalWrite],
) -> Result<(), super::issue::ExecutionFailure> {
    for (index, write) in canonical.iter().enumerate() {
        let is_bound = records.get(index).is_some_and(|record| {
            record.artifact_id == write.artifact_id
                && record.content_identity == write.content_identity
                && !record.is_evidence
        });
        if !is_bound {
            return Err(super::issue::ExecutionFailure::CanonicalMismatch);
        }
        if write.content.is_empty() {
            return Err(super::issue::ExecutionFailure::CanonicalMismatch);
        }
        if write.manifest.is_empty() {
            return Err(super::issue::ExecutionFailure::CanonicalMismatch);
        }
        if write.content_identity.digest_bytes() != *blake3::hash(&write.content).as_bytes() {
            return Err(super::issue::ExecutionFailure::CanonicalMismatch);
        }
        if write.manifest_identity.digest_bytes() != *blake3::hash(&write.manifest).as_bytes() {
            return Err(super::issue::ExecutionFailure::CanonicalMismatch);
        }
        debug_assert!(!write.content.is_empty());
        debug_assert!(!write.manifest.is_empty());
    }
    Ok(())
}

pub(crate) fn execute_plan<Host>(
    host: &mut Host,
    plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
    parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    canonical: &[super::ports::CanonicalWrite],
) -> Result<ExecutionOutcome, super::issue::ExecutionFailure>
where
    Host: super::ports::AtomicCommitPort
        + super::ports::AuthorityPort
        + super::ports::ActivePointerPort
        + super::ports::ReceiptPort,
{
    let atomic = host.commit_atomically(plan, canonical)?;
    validate_atomic(plan, &atomic, canonical)?;
    debug_assert_eq!(atomic.transaction_identity, plan.transaction_identity);
    debug_assert_eq!(atomic.transition_epoch, plan.epoch.identity());
    if !atomic
        .phases
        .contains(&neural_stream_memory_ir_store_core::store::ObservedPhase::Committed)
    {
        return record_observations(
            host,
            super::evidence::ReceiptInput {
                plan,
                parent,
                atomic: &atomic,
                authority: None,
                pointer: None,
                status: super::evidence::ExecutionStatus::FailedBeforeCommit,
            },
        );
    }
    continue_publication(host, plan, parent, &atomic)
}

pub(crate) fn validate_atomic(
    plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
    observation: &super::ports::AtomicObservation,
    canonical: &[super::ports::CanonicalWrite],
) -> Result<(), super::issue::ExecutionFailure> {
    let is_bound = observation.transaction_identity == plan.transaction_identity
        && observation.transition_epoch == plan.epoch.identity();
    let has_commit = observation
        .phases
        .contains(&neural_stream_memory_ir_store_core::store::ObservedPhase::Committed);
    let has_failure = observation
        .phases
        .contains(&neural_stream_memory_ir_store_core::store::ObservedPhase::FailedBeforeCommit);
    // The atomic adapter observes only its own phases, Prepared and then the
    // commit outcome, each once and in the store's phase order; publication
    // phases come from the pointer port alone.
    let is_atomic = observation.phases.iter().all(|phase| {
        matches!(
            phase,
            neural_stream_memory_ir_store_core::store::ObservedPhase::Prepared
                | neural_stream_memory_ir_store_core::store::ObservedPhase::Committed
                | neural_stream_memory_ir_store_core::store::ObservedPhase::FailedBeforeCommit
        )
    });
    let is_ordered = observation
        .phases
        .is_sorted_by(|earlier, later| earlier < later);
    if !is_bound
        || observation.phases.is_empty()
        || !is_atomic
        || !is_ordered
        || (has_commit && has_failure)
    {
        return Err(super::issue::ExecutionFailure::AtomicObservationMismatch);
    }
    debug_assert_eq!(observation.transaction_identity, plan.transaction_identity);
    debug_assert_eq!(observation.transition_epoch, plan.epoch.identity());
    if !has_commit {
        if !observation.canonical_content.is_empty() || !observation.canonical_manifests.is_empty()
        {
            return Err(super::issue::ExecutionFailure::CanonicalMismatch);
        }
        debug_assert!(observation.canonical_content.is_empty());
        debug_assert!(observation.canonical_manifests.is_empty());
        return Ok(());
    }
    if observation.canonical_content.len() != canonical.len()
        || observation.canonical_manifests.len() != canonical.len()
    {
        return Err(super::issue::ExecutionFailure::CanonicalMismatch);
    }
    if !observation
        .canonical_content
        .iter()
        .zip(canonical)
        .all(|(id, write)| *id == write.content_identity)
    {
        return Err(super::issue::ExecutionFailure::CanonicalMismatch);
    }
    if !observation
        .canonical_manifests
        .iter()
        .zip(canonical)
        .all(|(id, write)| *id == write.manifest_identity)
    {
        return Err(super::issue::ExecutionFailure::CanonicalMismatch);
    }
    debug_assert_eq!(observation.canonical_content.len(), canonical.len());
    debug_assert_eq!(observation.canonical_manifests.len(), canonical.len());
    Ok(())
}

pub(crate) fn continue_publication<Host>(
    host: &mut Host,
    plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
    parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    atomic: &super::ports::AtomicObservation,
) -> Result<ExecutionOutcome, super::issue::ExecutionFailure>
where
    Host: super::ports::AuthorityPort + super::ports::ActivePointerPort + super::ports::ReceiptPort,
{
    debug_assert!(
        atomic
            .phases
            .contains(&neural_stream_memory_ir_store_core::store::ObservedPhase::Committed)
    );
    debug_assert_eq!(
        plan.publication.authority_decision_identity,
        plan.authority_decision_identity
    );
    let Ok(authority) = host.current_authority(plan) else {
        // The commit is durable but no current authority was observed, so
        // nothing authorizes publication: record the committed, unpublished
        // epoch rather than return an error that drops the commit's receipt.
        return record_observations(
            host,
            super::evidence::ReceiptInput {
                plan,
                parent,
                atomic,
                authority: None,
                pointer: None,
                status: super::evidence::ExecutionStatus::CommittedUnpublished,
            },
        );
    };
    let recovery = neural_stream_memory_ir_store_core::store::decide_recovery(
        neural_stream_memory_ir_store_core::store::RecoveryRequest {
            plan,
            observed_phase: neural_stream_memory_ir_store_core::store::ObservedPhase::Committed,
            observed_transaction: plan.transaction_identity,
            observed_transition_epoch: plan.epoch.identity(),
            observed_publication_epoch: plan.publication.epoch,
            current_authority: authority.facts,
            current_time: Some(authority.current_time),
        },
    )?;
    let neural_stream_memory_ir_store_core::store::RecoveryDecision::Publish(request) = recovery
    else {
        return record_observations(
            host,
            super::evidence::ReceiptInput {
                plan,
                parent,
                atomic,
                authority: Some(&authority),
                pointer: None,
                status: super::evidence::ExecutionStatus::CommittedUnpublished,
            },
        );
    };
    publish_and_record(
        host,
        Publication {
            plan,
            parent,
            atomic,
            authority: &authority,
        },
        request,
    )
}

/// Committed facts under which one active-pointer publication is attempted.
struct Publication<'a> {
    plan: &'a neural_stream_memory_ir_store_core::store::TransactionPlan,
    parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    atomic: &'a super::ports::AtomicObservation,
    authority: &'a super::ports::AuthorityObservation,
}

fn publish_and_record<Host>(
    host: &mut Host,
    publication: Publication<'_>,
    request: neural_stream_memory_ir_store_core::store::PublicationRequest,
) -> Result<ExecutionOutcome, super::issue::ExecutionFailure>
where
    Host: super::ports::ActivePointerPort + super::ports::ReceiptPort,
{
    let Publication {
        plan,
        parent,
        atomic,
        authority,
    } = publication;
    // The commit is durable, so a failed pointer port, or an observation
    // that does not bind this request, must not drop its receipt. The
    // pointer may have moved, so the publication is recorded as uncertain.
    let observed = host
        .publish_active(request)
        .ok()
        .filter(|pointer| validate_pointer(plan, pointer).is_ok());
    let Some(pointer) = observed else {
        return record_observations(
            host,
            super::evidence::ReceiptInput {
                plan,
                parent,
                atomic,
                authority: Some(authority),
                pointer: None,
                status: super::evidence::ExecutionStatus::PublicationUncertain,
            },
        );
    };
    let status = if pointer.phase
        == neural_stream_memory_ir_store_core::store::ObservedPhase::Published
        && pointer.durability_observed
    {
        super::evidence::ExecutionStatus::Published
    } else if pointer.phase
        == neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationUncertain
    {
        super::evidence::ExecutionStatus::PublicationUncertain
    } else {
        super::evidence::ExecutionStatus::CommittedUnpublished
    };
    record_observations(
        host,
        super::evidence::ReceiptInput {
            plan,
            parent,
            atomic,
            authority: Some(authority),
            pointer: Some(&pointer),
            status,
        },
    )
}

/// Receipt `transaction_adapter` of a publication resumed from a retained
/// prior outcome: the durable commit was observed in repository state, not
/// through another atomic adapter call.
const PRIOR_OUTCOME_ADAPTER: &str = "neural-stream.memory-repository-prior-outcome.v1";

/// Retained phases of a durable commit whose pointer was not published; for
/// these alone `decide_recovery` consults current authority and may publish.
const fn is_publication_pending(
    phase: neural_stream_memory_ir_store_core::store::ObservedPhase,
) -> bool {
    matches!(
        phase,
        neural_stream_memory_ir_store_core::store::ObservedPhase::Committed
            | neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationFailed
    )
}

/// Rebuild, from `request` alone, the plan the core admitted for it, so that
/// `decide_recovery` refuses a retained outcome that does not bind it.
fn retained_plan(
    request: neural_stream_memory_ir_store_core::store::TransactionRequest,
    policy: neural_stream_memory_ir_store_core::store::RepositoryPolicy,
) -> neural_stream_memory_ir_store_core::store::TransactionPlan {
    let (is_rollback, publication_epoch) = match request.mode {
        neural_stream_memory_ir_store_core::store::TransactionMode::Rollback { target } => {
            (true, target)
        }
        neural_stream_memory_ir_store_core::store::TransactionMode::Commit => {
            (false, request.new_epoch_identity)
        }
    };
    neural_stream_memory_ir_store_core::store::TransactionPlan {
        epoch: neural_stream_memory_ir_store_core::store::Epoch::bind(
            request.new_epoch_identity,
            Some(request.expected_parent),
            request.next_artifact_set_identity,
            request.next_graph_identity,
            request.next_status_set_identity,
        ),
        artifact_writes: request.artifact_writes,
        edge_changes: request.edge_changes,
        status_changes: request.status_changes,
        events: request.events,
        publication: neural_stream_memory_ir_store_core::store::PublicationRequest {
            epoch: publication_epoch,
            authority_decision_identity: request.authority.decision_identity,
        },
        transaction_identity: request.transaction_identity,
        idempotency_identity: request.idempotency_identity,
        request_identity: request.request_identity,
        policy_identity: policy.policy_identity,
        authority_decision_identity: request.authority.decision_identity,
        is_rollback,
    }
}

/// Resume the publication of a replayed commit when current authority allows
/// it. No authority, or authority that does not allow publication, returns
/// the replayed outcome with no effect; a resumed publication is receipted.
fn resume_publication<Host>(
    host: &mut Host,
    plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
    outcome: neural_stream_memory_ir_store_core::store::PriorOutcome,
) -> Result<ExecutionOutcome, super::issue::ExecutionFailure>
where
    Host: super::ports::AuthorityPort + super::ports::ActivePointerPort + super::ports::ReceiptPort,
{
    debug_assert!(is_publication_pending(outcome.phase));
    let Ok(authority) = host.current_authority(plan) else {
        return Ok(ExecutionOutcome::Replay(outcome));
    };
    let recovery = neural_stream_memory_ir_store_core::store::decide_recovery(
        neural_stream_memory_ir_store_core::store::RecoveryRequest {
            plan,
            observed_phase: outcome.phase,
            observed_transaction: outcome.transaction_identity,
            observed_transition_epoch: outcome.transition_epoch,
            observed_publication_epoch: outcome.publication_epoch,
            current_authority: authority.facts,
            current_time: Some(authority.current_time),
        },
    )?;
    let neural_stream_memory_ir_store_core::store::RecoveryDecision::Publish(request) = recovery
    else {
        return Ok(ExecutionOutcome::Replay(outcome));
    };
    let atomic = super::ports::AtomicObservation {
        transaction_identity: outcome.transaction_identity,
        transition_epoch: outcome.transition_epoch,
        phases: vec![outcome.phase],
        adapter_identity: PRIOR_OUTCOME_ADAPTER.to_string(),
        canonical_content: Vec::new(),
        canonical_manifests: Vec::new(),
    };
    publish_and_record(
        host,
        Publication {
            plan,
            parent: outcome.expected_parent,
            atomic: &atomic,
            authority: &authority,
        },
        request,
    )
}

pub(crate) fn validate_pointer(
    plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
    observation: &super::ports::PointerObservation,
) -> Result<(), super::issue::ExecutionFailure> {
    let is_phase_valid = observation.phase
        == neural_stream_memory_ir_store_core::store::ObservedPhase::Published
        || observation.phase
            == neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationFailed
        || observation.phase
            == neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationUncertain;
    if observation.epoch != plan.publication.epoch || !is_phase_valid {
        return Err(super::issue::ExecutionFailure::PublicationObservationMismatch);
    }
    Ok(())
}

pub(crate) fn record_observations<Host>(
    host: &mut Host,
    input: super::evidence::ReceiptInput<'_>,
) -> Result<ExecutionOutcome, super::issue::ExecutionFailure>
where
    Host: super::ports::ReceiptPort,
{
    let receipt = super::evidence::build_receipt(input)?;
    // The observations this receipt represents already happened: a failed
    // write hands it back, since a retry cannot rebuild it without them.
    match host.record_receipt(&receipt) {
        Ok(()) => Ok(ExecutionOutcome::Observed(receipt)),
        Err(_unrecorded) => Err(super::issue::ExecutionFailure::ReceiptUnrecorded(Box::new(
            receipt,
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commit::issue::ExecutionFailure;
    use crate::commit::ports::{
        ActivePointerPort, AtomicCommitPort, AtomicObservation, AuthorityObservation,
        AuthorityPort, CanonicalWrite, PointerObservation, ReceiptPort, StatePort,
    };
    use neural_stream_memory_ir_contracts_core::{ArtifactId, ContentIdentity};
    use neural_stream_memory_ir_store_core::store::{
        ArtifactRecord, AuthorityFacts, Epoch, EpochIdentity, ObservedPhase, PublicationRequest,
        RepositoryPolicy, RepositoryState, TransactionDecision, TransactionIdentity,
        TransactionMode, TransactionPlan, TransactionRequest,
    };

    fn content(byte: u8) -> ContentIdentity {
        ContentIdentity::from_digest([byte; 32])
    }

    fn epoch(byte: u8) -> EpochIdentity {
        EpochIdentity::from_content(content(byte))
    }

    fn digest(bytes: &[u8]) -> ContentIdentity {
        ContentIdentity::from_digest(*blake3::hash(bytes).as_bytes())
    }

    fn artifact_id(value: &str) -> ArtifactId {
        ArtifactId::parse(value).expect("fixed artifact identity is valid")
    }

    fn canonical_write(
        content_bytes: Vec<u8>,
        manifest_bytes: Vec<u8>,
        content_identity: ContentIdentity,
        manifest_identity: ContentIdentity,
    ) -> CanonicalWrite {
        CanonicalWrite {
            artifact_id: artifact_id("candidate"),
            content_identity,
            content: content_bytes,
            manifest_identity,
            manifest: manifest_bytes,
            role: neural_stream_memory_ir_core::admission::EvidenceInputRole::DerivedSummary,
            source_role: neural_stream_memory_ir_core::admission::SourceRole::Model,
            admission_identity: content(90),
        }
    }

    fn valid_canonical_write() -> CanonicalWrite {
        let content_bytes = b"canonical candidate".to_vec();
        let manifest_bytes = b"canonical lineage".to_vec();
        canonical_write(
            content_bytes.clone(),
            manifest_bytes.clone(),
            digest(&content_bytes),
            digest(&manifest_bytes),
        )
    }

    fn record_for(write: &CanonicalWrite, record_id: &str, is_evidence: bool) -> ArtifactRecord {
        ArtifactRecord {
            artifact_id: artifact_id(record_id),
            content_identity: write.content_identity,
            is_evidence,
        }
    }

    fn plan() -> TransactionPlan {
        TransactionPlan {
            epoch: Epoch::bind(
                epoch(23),
                Some(epoch(2)),
                content(24),
                content(25),
                content(26),
            ),
            artifact_writes: Vec::new(),
            edge_changes: Vec::new(),
            status_changes: Vec::new(),
            events: Vec::new(),
            publication: PublicationRequest {
                epoch: epoch(23),
                authority_decision_identity: content(40),
            },
            transaction_identity: TransactionIdentity::from_content(content(20)),
            idempotency_identity:
                neural_stream_memory_ir_store_core::store::IdempotencyIdentity::from_content(
                    content(21),
                ),
            request_identity:
                neural_stream_memory_ir_store_core::store::RequestIdentity::from_content(content(
                    22,
                )),
            policy_identity: content(41),
            authority_decision_identity: content(40),
            is_rollback: false,
        }
    }

    fn atomic_observation(
        plan: &TransactionPlan,
        phases: Vec<ObservedPhase>,
        canonical_content: Vec<ContentIdentity>,
        canonical_manifests: Vec<ContentIdentity>,
    ) -> AtomicObservation {
        AtomicObservation {
            transaction_identity: plan.transaction_identity,
            transition_epoch: plan.epoch.identity(),
            phases,
            adapter_identity: "test-atomic-adapter.v1".to_string(),
            canonical_content,
            canonical_manifests,
        }
    }

    // Rule: canonical bytes must be bound to the same non-evidence artifact record.
    #[test]
    fn canonical_rejects_an_unbound_artifact_record() {
        let write = valid_canonical_write();
        assert_eq!(
            validate_canonical(&[record_for(&write, "other", false)], &[write]),
            Err(ExecutionFailure::CanonicalMismatch)
        );
    }

    // Rule: canonical writes cannot overwrite an evidence record.
    #[test]
    fn canonical_rejects_an_evidence_artifact_record() {
        let write = valid_canonical_write();
        assert_eq!(
            validate_canonical(&[record_for(&write, "candidate", true)], &[write]),
            Err(ExecutionFailure::CanonicalMismatch)
        );
    }

    // Rule: canonical candidate bytes must be non-empty.
    #[test]
    fn canonical_rejects_empty_content_bytes() {
        let mut write = valid_canonical_write();
        write.content.clear();
        write.content_identity = digest(&write.content);
        assert_eq!(
            validate_canonical(&[record_for(&write, "candidate", false)], &[write]),
            Err(ExecutionFailure::CanonicalMismatch)
        );
    }

    // Rule: ordered lineage manifest bytes must be non-empty.
    #[test]
    fn canonical_rejects_empty_manifest_bytes() {
        let mut write = valid_canonical_write();
        write.manifest.clear();
        write.manifest_identity = digest(&write.manifest);
        assert_eq!(
            validate_canonical(&[record_for(&write, "candidate", false)], &[write]),
            Err(ExecutionFailure::CanonicalMismatch)
        );
    }

    // Rule: a canonical content identity must digest its exact candidate bytes.
    #[test]
    fn canonical_rejects_a_content_digest_mismatch() {
        let mut write = valid_canonical_write();
        write.content_identity = content(80);
        assert_eq!(
            validate_canonical(&[record_for(&write, "candidate", false)], &[write]),
            Err(ExecutionFailure::CanonicalMismatch)
        );
    }

    // Rule: a canonical manifest identity must digest its exact lineage bytes.
    #[test]
    fn canonical_rejects_a_manifest_digest_mismatch() {
        let mut write = valid_canonical_write();
        write.manifest_identity = content(81);
        assert_eq!(
            validate_canonical(&[record_for(&write, "candidate", false)], &[write]),
            Err(ExecutionFailure::CanonicalMismatch)
        );
    }

    // Rule: canonical validation must fail before asking the repository adapter for state.
    #[test]
    fn canonical_validation_failure_precedes_state_loading() {
        let mut write = valid_canonical_write();
        write.content_identity = content(82);
        let request = request_with_write(&write);
        let mut host = LoadFailureHost { loads: 0 };
        assert_eq!(
            execute_transaction(&mut host, request, policy(), &[write]),
            Err(ExecutionFailure::CanonicalMismatch)
        );
        assert_eq!(host.loads, 0);
    }

    // Rule: atomic observations must bind the admitted transaction identity.
    #[test]
    fn atomic_rejects_a_different_transaction_identity() {
        let plan = plan();
        let mut observation =
            atomic_observation(&plan, vec![ObservedPhase::Committed], vec![], vec![]);
        observation.transaction_identity = TransactionIdentity::from_content(content(83));
        assert_eq!(
            validate_atomic(&plan, &observation, &[]),
            Err(ExecutionFailure::AtomicObservationMismatch)
        );
    }

    // Rule: atomic observations must bind the admitted transition epoch.
    #[test]
    fn atomic_rejects_a_different_transition_epoch() {
        let plan = plan();
        let mut observation =
            atomic_observation(&plan, vec![ObservedPhase::Committed], vec![], vec![]);
        observation.transition_epoch = epoch(84);
        assert_eq!(
            validate_atomic(&plan, &observation, &[]),
            Err(ExecutionFailure::AtomicObservationMismatch)
        );
    }

    // Rule: an atomic observation must contain at least one observed phase.
    #[test]
    fn atomic_rejects_an_empty_phase_list() {
        let plan = plan();
        let observation = atomic_observation(&plan, vec![], vec![], vec![]);
        assert_eq!(
            validate_atomic(&plan, &observation, &[]),
            Err(ExecutionFailure::AtomicObservationMismatch)
        );
    }

    // Rule: committed and failed-before-commit are mutually exclusive outcomes.
    #[test]
    fn atomic_rejects_conflicting_terminal_phases() {
        let plan = plan();
        let observation = atomic_observation(
            &plan,
            vec![ObservedPhase::Committed, ObservedPhase::FailedBeforeCommit],
            vec![],
            vec![],
        );
        assert_eq!(
            validate_atomic(&plan, &observation, &[]),
            Err(ExecutionFailure::AtomicObservationMismatch)
        );
    }

    // Rule: an atomic observation reports only atomic phases; each
    // publication phase belongs to the pointer port.
    #[test]
    fn atomic_rejects_a_publication_phase() {
        let plan = plan();
        for phase in [
            ObservedPhase::Published,
            ObservedPhase::Acknowledged,
            ObservedPhase::PublicationFailed,
            ObservedPhase::PublicationUncertain,
        ] {
            let observation = atomic_observation(
                &plan,
                vec![ObservedPhase::Prepared, ObservedPhase::Committed, phase],
                vec![],
                vec![],
            );
            assert_eq!(
                validate_atomic(&plan, &observation, &[]),
                Err(ExecutionFailure::AtomicObservationMismatch)
            );
        }
    }

    // Rule: atomic phases are reported in order, Prepared before the outcome.
    #[test]
    fn atomic_rejects_phases_out_of_order() {
        let plan = plan();
        for outcome in [ObservedPhase::Committed, ObservedPhase::FailedBeforeCommit] {
            let observation = atomic_observation(
                &plan,
                vec![outcome, ObservedPhase::Prepared],
                vec![],
                vec![],
            );
            assert_eq!(
                validate_atomic(&plan, &observation, &[]),
                Err(ExecutionFailure::AtomicObservationMismatch)
            );
        }
    }

    // Rule: each atomic phase is reported at most once.
    #[test]
    fn atomic_rejects_a_repeated_phase() {
        let plan = plan();
        for phases in [
            vec![
                ObservedPhase::Prepared,
                ObservedPhase::Prepared,
                ObservedPhase::Committed,
            ],
            vec![
                ObservedPhase::Prepared,
                ObservedPhase::Committed,
                ObservedPhase::Committed,
            ],
        ] {
            let observation = atomic_observation(&plan, phases, vec![], vec![]);
            assert_eq!(
                validate_atomic(&plan, &observation, &[]),
                Err(ExecutionFailure::AtomicObservationMismatch)
            );
        }
    }

    // Rule: ordered atomic observations, with or without Prepared, pass.
    #[test]
    fn atomic_accepts_each_ordered_atomic_observation() {
        let plan = plan();
        for phases in [
            vec![ObservedPhase::Prepared, ObservedPhase::Committed],
            vec![ObservedPhase::Prepared, ObservedPhase::FailedBeforeCommit],
            vec![ObservedPhase::Committed],
            vec![ObservedPhase::FailedBeforeCommit],
            vec![ObservedPhase::Prepared],
        ] {
            let observation = atomic_observation(&plan, phases, vec![], vec![]);
            assert_eq!(validate_atomic(&plan, &observation, &[]), Ok(()));
        }
    }

    // Rule: a pre-commit outcome cannot claim durable canonical content.
    #[test]
    fn atomic_rejects_precommit_content_observation() {
        let plan = plan();
        let observation = atomic_observation(
            &plan,
            vec![ObservedPhase::FailedBeforeCommit],
            vec![content(85)],
            vec![],
        );
        assert_eq!(
            validate_atomic(&plan, &observation, &[]),
            Err(ExecutionFailure::CanonicalMismatch)
        );
    }

    // Rule: a pre-commit outcome cannot claim durable canonical manifests.
    #[test]
    fn atomic_rejects_precommit_manifest_observation() {
        let plan = plan();
        let observation = atomic_observation(
            &plan,
            vec![ObservedPhase::FailedBeforeCommit],
            vec![],
            vec![content(86)],
        );
        assert_eq!(
            validate_atomic(&plan, &observation, &[]),
            Err(ExecutionFailure::CanonicalMismatch)
        );
    }

    // Rule: a committed observation reports exactly one content identity per canonical write.
    #[test]
    fn atomic_rejects_content_identity_count_mismatch() {
        let plan = plan();
        let observation = atomic_observation(
            &plan,
            vec![ObservedPhase::Committed],
            vec![content(87)],
            vec![],
        );
        assert_eq!(
            validate_atomic(&plan, &observation, &[]),
            Err(ExecutionFailure::CanonicalMismatch)
        );
    }

    // Rule: a committed observation reports exactly one manifest identity per canonical write.
    #[test]
    fn atomic_rejects_manifest_identity_count_mismatch() {
        let plan = plan();
        let observation = atomic_observation(
            &plan,
            vec![ObservedPhase::Committed],
            vec![],
            vec![content(88)],
        );
        assert_eq!(
            validate_atomic(&plan, &observation, &[]),
            Err(ExecutionFailure::CanonicalMismatch)
        );
    }

    // Rule: each committed canonical content identity must match its write in batch order.
    #[test]
    fn atomic_rejects_a_wrong_canonical_content_identity() {
        let plan = plan();
        let write = valid_canonical_write();
        let observation = atomic_observation(
            &plan,
            vec![ObservedPhase::Committed],
            vec![content(89)],
            vec![write.manifest_identity],
        );
        assert_eq!(
            validate_atomic(&plan, &observation, &[write]),
            Err(ExecutionFailure::CanonicalMismatch)
        );
    }

    // Rule: each committed canonical manifest identity must match its write in batch order.
    #[test]
    fn atomic_rejects_a_wrong_canonical_manifest_identity() {
        let plan = plan();
        let write = valid_canonical_write();
        let observation = atomic_observation(
            &plan,
            vec![ObservedPhase::Committed],
            vec![write.content_identity],
            vec![content(91)],
        );
        assert_eq!(
            validate_atomic(&plan, &observation, &[write]),
            Err(ExecutionFailure::CanonicalMismatch)
        );
    }

    // Rule: an uncertain publication is a recognized terminal pointer phase.
    #[test]
    fn pointer_accepts_publication_uncertain_phase() {
        let plan = plan();
        let observation = PointerObservation {
            epoch: plan.publication.epoch,
            phase: ObservedPhase::PublicationUncertain,
            adapter_identity: "test-pointer-adapter.v1".to_string(),
            durability_observed: false,
        };
        assert_eq!(validate_pointer(&plan, &observation), Ok(()));
    }

    // Rule: pointer observations must name the requested publication epoch.
    #[test]
    fn pointer_rejects_a_different_epoch() {
        let plan = plan();
        let observation = PointerObservation {
            epoch: epoch(92),
            phase: ObservedPhase::Published,
            adapter_identity: "test-pointer-adapter.v1".to_string(),
            durability_observed: true,
        };
        assert_eq!(
            validate_pointer(&plan, &observation),
            Err(ExecutionFailure::PublicationObservationMismatch)
        );
    }

    // Rule: pointer observations must use one of the recognized terminal phases.
    #[test]
    fn pointer_rejects_a_nonterminal_phase() {
        let plan = plan();
        let observation = PointerObservation {
            epoch: plan.publication.epoch,
            phase: ObservedPhase::Prepared,
            adapter_identity: "test-pointer-adapter.v1".to_string(),
            durability_observed: true,
        };
        assert_eq!(
            validate_pointer(&plan, &observation),
            Err(ExecutionFailure::PublicationObservationMismatch)
        );
    }

    // Rule: the plan rebuilt to resume a retained commit is exactly the plan
    // the core admitted for the same request, for a commit and a rollback.
    #[test]
    fn retained_plan_rebuilds_the_admitted_plan() {
        let state = RepositoryState {
            active_epoch: Epoch::bind(epoch(2), Some(epoch(1)), content(3), content(4), content(5)),
            retained_epochs: vec![Epoch::bind(
                epoch(1),
                None,
                content(6),
                content(7),
                content(8),
            )],
            artifacts: Vec::new(),
            prior_outcomes: Vec::new(),
        };
        let write = valid_canonical_write();
        let commit = request_with_write(&write);
        let mut rollback = request_with_write(&write);
        rollback.mode = TransactionMode::Rollback { target: epoch(1) };
        for request in [commit, rollback] {
            let decision = neural_stream_memory_ir_store_core::store::decide_transaction(
                &state,
                request.clone(),
                policy(),
            );
            let Ok(TransactionDecision::Plan(admitted)) = decision else {
                panic!("the fixture request must be admitted: {decision:?}");
            };
            assert_eq!(retained_plan(request, policy()), *admitted);
        }
    }

    fn request_with_write(write: &CanonicalWrite) -> TransactionRequest {
        TransactionRequest {
            transaction_identity: TransactionIdentity::from_content(content(20)),
            idempotency_identity:
                neural_stream_memory_ir_store_core::store::IdempotencyIdentity::from_content(
                    content(21),
                ),
            request_identity:
                neural_stream_memory_ir_store_core::store::RequestIdentity::from_content(content(
                    22,
                )),
            expected_parent: epoch(2),
            new_epoch_identity: epoch(23),
            next_artifact_set_identity: content(24),
            next_graph_identity: content(25),
            next_status_set_identity: content(26),
            artifact_writes: vec![record_for(write, "candidate", false)],
            edge_changes: Vec::new(),
            status_changes: Vec::new(),
            events: Vec::new(),
            mode: TransactionMode::Commit,
            authority: AuthorityFacts {
                decision_identity: content(40),
                can_commit: true,
                can_publish: true,
                can_rollback: true,
                observed_at: 100,
                valid_until: 200,
            },
            current_time: Some(150),
        }
    }

    fn policy() -> RepositoryPolicy {
        RepositoryPolicy {
            policy_identity: content(41),
            max_artifact_writes: 8,
            max_edge_changes: 8,
            max_status_changes: 8,
            max_events: 8,
            max_retained_epochs: 8,
            max_artifacts: 32,
            max_prior_outcomes: 8,
        }
    }

    struct LoadFailureHost {
        loads: usize,
    }

    impl StatePort for LoadFailureHost {
        fn load_state(&mut self) -> Result<RepositoryState, ExecutionFailure> {
            self.loads += 1;
            Err(ExecutionFailure::LoadState)
        }
    }

    impl AtomicCommitPort for LoadFailureHost {
        fn commit_atomically(
            &mut self,
            _plan: &TransactionPlan,
            _canonical: &[CanonicalWrite],
        ) -> Result<AtomicObservation, ExecutionFailure> {
            Err(ExecutionFailure::AtomicAdapter)
        }
    }

    impl AuthorityPort for LoadFailureHost {
        fn current_authority(
            &mut self,
            _plan: &TransactionPlan,
        ) -> Result<AuthorityObservation, ExecutionFailure> {
            Err(ExecutionFailure::AuthorityAdapter)
        }
    }

    impl ActivePointerPort for LoadFailureHost {
        fn publish_active(
            &mut self,
            _request: PublicationRequest,
        ) -> Result<PointerObservation, ExecutionFailure> {
            Err(ExecutionFailure::PublicationAdapter)
        }
    }

    impl ReceiptPort for LoadFailureHost {
        fn record_receipt(
            &mut self,
            _receipt: &super::super::evidence::RepositoryReceipt,
        ) -> Result<(), ExecutionFailure> {
            Err(ExecutionFailure::ReceiptAdapter)
        }
    }
}
