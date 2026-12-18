/// Decide one repository transition without executing effects.
pub fn decide_transaction(
    state: &super::snapshot::RepositoryState,
    request: super::transition::TransactionRequest,
    policy: super::transition::RepositoryPolicy,
) -> Result<super::transition::TransactionDecision, super::issue::TransitionError> {
    policy.validate()?;
    state.validate(policy)?;
    validate_identities(&request)?;
    if let Some(outcome) = replay_outcome(state, &request)? {
        return Ok(super::transition::TransactionDecision::Replay(outcome));
    }
    validate_authority(&request, policy)?;
    validate_parent_and_epoch(state, &request)?;
    debug_assert!(request.current_time.is_some());
    debug_assert_eq!(state.active_epoch.identity(), request.expected_parent);
    validate_limits(&request, policy)?;
    validate_artifacts(state, &request)?;
    validate_edges_and_statuses(state, &request)?;
    validate_events(&request)?;
    let mut publication_epoch = request.new_epoch_identity;
    if let super::transition::TransactionMode::Rollback { target } = request.mode {
        validate_rollback(state, &request, target)?;
        publication_epoch = target;
    }
    Ok(super::transition::TransactionDecision::Plan(
        alloc::boxed::Box::new(build_plan(request, policy, publication_epoch)),
    ))
}

/// Reject a transaction whose plan would record or bind the absent identity.
///
/// The produced plan names these identities as its own retry keys, its epoch
/// parent and successor, the complete next artifact/graph/status sets, the
/// events it appends, and a rollback's publication target. The all-zero digest
/// names none of those, so it cannot be accepted as one — not even when a
/// replay or a stale parent would also refuse the request.
pub(crate) fn validate_identities(
    request: &super::transition::TransactionRequest,
) -> Result<(), super::issue::TransitionError> {
    let identities = [
        request.transaction_identity.content_identity(),
        request.idempotency_identity.content_identity(),
        request.request_identity.content_identity(),
        request.expected_parent.content_identity(),
        request.new_epoch_identity.content_identity(),
        request.next_artifact_set_identity,
        request.next_graph_identity,
        request.next_status_set_identity,
    ];
    if identities
        .iter()
        .any(|identity| identity.digest_bytes() == [0; 32])
    {
        return Err(super::issue::TransitionError::MissingIdentity);
    }
    let is_rollback_target_absent = matches!(
        request.mode,
        super::transition::TransactionMode::Rollback { target }
            if target.content_identity().digest_bytes() == [0; 32]
    );
    if is_rollback_target_absent {
        return Err(super::issue::TransitionError::MissingIdentity);
    }
    if request
        .artifact_writes
        .iter()
        .any(|artifact| artifact.content_identity.digest_bytes() == [0; 32])
        || request
            .events
            .iter()
            .any(|event| event.event_identity.digest_bytes() == [0; 32])
    {
        return Err(super::issue::TransitionError::MissingIdentity);
    }
    Ok(())
}

pub(crate) fn replay_outcome(
    state: &super::snapshot::RepositoryState,
    request: &super::transition::TransactionRequest,
) -> Result<Option<super::snapshot::PriorOutcome>, super::issue::TransitionError> {
    if let Some(outcome) = state
        .prior_outcomes
        .iter()
        .find(|item| item.transaction_identity == request.transaction_identity)
    {
        if outcome.idempotency_identity == request.idempotency_identity
            && outcome.request_identity == request.request_identity
        {
            debug_assert_eq!(outcome.transaction_identity, request.transaction_identity);
            debug_assert_eq!(outcome.request_identity, request.request_identity);
            return Ok(Some(*outcome));
        }
        return Err(super::issue::TransitionError::TransactionReplayConflict);
    }
    if state
        .prior_outcomes
        .iter()
        .any(|item| item.idempotency_identity == request.idempotency_identity)
    {
        return Err(super::issue::TransitionError::IdempotencyConflict);
    }
    Ok(None)
}

pub(crate) fn validate_authority(
    request: &super::transition::TransactionRequest,
    _policy: super::transition::RepositoryPolicy,
) -> Result<(), super::issue::TransitionError> {
    let current_time = request
        .current_time
        .ok_or(super::issue::TransitionError::MissingCurrentTime)?;
    let authority = request.authority;
    // The all-zero digest is the repository-wide "no decision observed"
    // sentinel; it never authorizes a durable commit or publication.
    let is_bound = authority.decision_identity.digest_bytes() != [0; 32];
    let is_current = authority.observed_at <= current_time && current_time < authority.valid_until;
    if !is_bound || !is_current || !authority.can_commit || !authority.can_publish {
        return Err(super::issue::TransitionError::AuthorityRejected);
    }
    Ok(())
}

pub(crate) fn validate_parent_and_epoch(
    state: &super::snapshot::RepositoryState,
    request: &super::transition::TransactionRequest,
) -> Result<(), super::issue::TransitionError> {
    if state.active_epoch.identity() != request.expected_parent {
        return Err(super::issue::TransitionError::StaleParent);
    }
    let is_epoch_used = state.active_epoch.identity() == request.new_epoch_identity
        || state
            .retained_epochs
            .iter()
            .any(|epoch| epoch.identity() == request.new_epoch_identity);
    if is_epoch_used {
        return Err(super::issue::TransitionError::EpochIdentityConflict);
    }
    Ok(())
}

pub(crate) fn validate_limits(
    request: &super::transition::TransactionRequest,
    policy: super::transition::RepositoryPolicy,
) -> Result<(), super::issue::TransitionError> {
    let is_empty = request.artifact_writes.is_empty()
        && request.edge_changes.is_empty()
        && request.status_changes.is_empty()
        && request.events.is_empty();
    if is_empty {
        return Err(super::issue::TransitionError::EmptyTransaction);
    }
    let is_over_limit = request.artifact_writes.len() > usize::from(policy.max_artifact_writes)
        || request.edge_changes.len() > usize::from(policy.max_edge_changes)
        || request.status_changes.len() > usize::from(policy.max_status_changes)
        || request.events.len() > usize::from(policy.max_events);
    if is_over_limit {
        return Err(super::issue::TransitionError::TransactionLimitExceeded);
    }
    Ok(())
}

pub(crate) fn validate_artifacts(
    state: &super::snapshot::RepositoryState,
    request: &super::transition::TransactionRequest,
) -> Result<(), super::issue::TransitionError> {
    let mut staged = alloc::collections::BTreeSet::new();
    for artifact in &request.artifact_writes {
        if !staged.insert(&artifact.artifact_id) {
            return Err(super::issue::TransitionError::DuplicateArtifact);
        }
        if let Some(existing) = state
            .artifacts
            .iter()
            .find(|item| item.artifact_id == artifact.artifact_id)
        {
            if existing.content_identity != artifact.content_identity {
                return Err(super::issue::TransitionError::ImmutableArtifactConflict);
            }
            return Err(super::issue::TransitionError::DuplicateArtifact);
        }
    }
    Ok(())
}

pub(crate) fn validate_edges_and_statuses(
    state: &super::snapshot::RepositoryState,
    request: &super::transition::TransactionRequest,
) -> Result<(), super::issue::TransitionError> {
    let known = known_artifacts(state, request);
    debug_assert!(known.len() >= state.artifacts.len());
    debug_assert!(known.len() >= request.artifact_writes.len());
    let mut edges = alloc::collections::BTreeSet::new();
    for edge in &request.edge_changes {
        if !known.contains(&edge.source) || !known.contains(&edge.target) {
            return Err(super::issue::TransitionError::UnknownArtifact);
        }
        // An artifact cannot depend on itself: contracts validation refuses a
        // self-reference and query provenance refuses an edge that starts at
        // its own record, so neither mutation may name one.
        if edge.source == edge.target {
            return Err(super::issue::TransitionError::SelfEdge);
        }
        // One graph edge may change at most once per transaction: an `Add` and a
        // `Remove` of the same source, target, and relation would leave the
        // committed edge dependent on the order an adapter applies them in.
        if !edges.insert((&edge.source, &edge.target, edge.relation)) {
            return Err(super::issue::TransitionError::DuplicateChange);
        }
    }
    let mut statuses = alloc::collections::BTreeSet::new();
    for status in &request.status_changes {
        if !known.contains(&status.artifact_id) {
            return Err(super::issue::TransitionError::UnknownArtifact);
        }
        if !statuses.insert(&status.artifact_id) {
            return Err(super::issue::TransitionError::DuplicateChange);
        }
    }
    Ok(())
}

pub(crate) fn known_artifacts<'a>(
    state: &'a super::snapshot::RepositoryState,
    request: &'a super::transition::TransactionRequest,
) -> alloc::collections::BTreeSet<&'a neural_stream_memory_ir_contracts_core::ArtifactId> {
    state
        .artifacts
        .iter()
        .chain(request.artifact_writes.iter())
        .map(|artifact| &artifact.artifact_id)
        .collect()
}

pub(crate) fn validate_events(
    request: &super::transition::TransactionRequest,
) -> Result<(), super::issue::TransitionError> {
    let mut identities = alloc::collections::BTreeSet::new();
    if request
        .events
        .iter()
        .any(|event| !identities.insert(event.event_identity))
    {
        return Err(super::issue::TransitionError::DuplicateChange);
    }
    let mut expected_kind = super::transition::EventKind::CommitPlanned;
    if let super::transition::TransactionMode::Rollback { .. } = request.mode {
        expected_kind = super::transition::EventKind::RollbackPlanned;
    }
    if request
        .events
        .iter()
        .any(|event| event.kind != expected_kind)
    {
        return Err(super::issue::TransitionError::EventModeMismatch);
    }
    debug_assert_eq!(identities.len(), request.events.len());
    debug_assert!(request
        .events
        .iter()
        .all(|event| event.kind == expected_kind));
    Ok(())
}

pub(crate) fn validate_rollback(
    state: &super::snapshot::RepositoryState,
    request: &super::transition::TransactionRequest,
    target: super::identities::EpochIdentity,
) -> Result<(), super::issue::TransitionError> {
    if !request.authority.can_rollback {
        return Err(super::issue::TransitionError::RollbackAuthorityRejected);
    }
    if target == state.active_epoch.identity() {
        return Err(super::issue::TransitionError::RollbackTargetNotPrior);
    }
    if !state
        .retained_epochs
        .iter()
        .any(|epoch| epoch.identity() == target)
    {
        return Err(super::issue::TransitionError::RollbackTargetMissing);
    }
    Ok(())
}

pub(crate) fn build_plan(
    request: super::transition::TransactionRequest,
    policy: super::transition::RepositoryPolicy,
    publication_epoch: super::identities::EpochIdentity,
) -> super::transition::TransactionPlan {
    let is_rollback = matches!(
        request.mode,
        super::transition::TransactionMode::Rollback { .. }
    );
    let epoch = super::snapshot::Epoch::bind(
        request.new_epoch_identity,
        Some(request.expected_parent),
        request.next_artifact_set_identity,
        request.next_graph_identity,
        request.next_status_set_identity,
    );
    debug_assert_eq!(epoch.parent(), Some(request.expected_parent));
    debug_assert_ne!(epoch.identity(), request.expected_parent);
    super::transition::TransactionPlan {
        epoch,
        artifact_writes: request.artifact_writes,
        edge_changes: request.edge_changes,
        status_changes: request.status_changes,
        events: request.events,
        publication: super::transition::PublicationRequest {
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
