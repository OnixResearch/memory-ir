/// Shell-computed identities and current repository facts for one atomic write.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VersionedWriteContext {
    /// Admission identity bound by the shell-computed repository request.
    pub admission_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Final content identity bound by the shell-computed repository request.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Stable transaction identity.
    pub transaction_identity: neural_stream_memory_ir_store_core::store::TransactionIdentity,
    /// Content identity of the complete repository request.
    pub request_identity: neural_stream_memory_ir_store_core::store::RequestIdentity,
    /// Identity of the new immutable transition epoch.
    pub new_epoch_identity: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Complete next artifact-set identity.
    pub next_artifact_set_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Complete next graph identity.
    pub next_graph_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Complete next status-set identity.
    pub next_status_set_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Immutable event identity for the admission transition.
    pub event_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current repository authority observations.
    pub authority: neural_stream_memory_ir_store_core::store::AuthorityFacts,
    /// Explicit current time for repository policy.
    pub current_time: i64,
    /// Reviewed repository policy.
    pub policy: neural_stream_memory_ir_store_core::store::RepositoryPolicy,
}

/// Execute an accepted evidence plan through the existing atomic repository shell.
pub(crate) fn persist<Host>(
    host: &mut Host,
    plan: &neural_stream_memory_ir_core::admission::EvidencePersistencePlan,
    context: VersionedWriteContext,
    canonical: Option<&crate::commit::CanonicalWrite>,
) -> Result<crate::commit::ExecutionOutcome, super::issue::OperationFailure>
where
    Host: crate::commit::StatePort
        + crate::commit::AtomicCommitPort
        + crate::commit::AuthorityPort
        + crate::commit::ActivePointerPort
        + crate::commit::ReceiptPort,
{
    let is_admission_bound = context.admission_identity == plan.admission_identity;
    let is_content_bound = context.content_identity == plan.content_identity;
    let is_authority_bound =
        context.authority.decision_identity == plan.authority_decision_identity;
    let is_policy_bound = context.policy.policy_identity == plan.policy_identity;
    if !is_admission_bound || !is_content_bound {
        return Err(super::issue::OperationFailure::ObservationMismatch);
    }
    if !is_authority_bound || !is_policy_bound {
        return Err(super::issue::OperationFailure::ObservationMismatch);
    }
    let edge_changes = duplicate_edges(plan);
    let request = neural_stream_memory_ir_store_core::store::TransactionRequest {
        transaction_identity: context.transaction_identity,
        idempotency_identity:
            neural_stream_memory_ir_store_core::store::IdempotencyIdentity::from_content(
                plan.idempotency_identity,
            ),
        request_identity: context.request_identity,
        expected_parent: plan.repository_parent,
        new_epoch_identity: context.new_epoch_identity,
        next_artifact_set_identity: context.next_artifact_set_identity,
        next_graph_identity: context.next_graph_identity,
        next_status_set_identity: context.next_status_set_identity,
        artifact_writes: vec![neural_stream_memory_ir_store_core::store::ArtifactRecord {
            artifact_id: plan.artifact_id.clone(),
            content_identity: plan.content_identity,
            is_evidence: plan.is_primary_evidence(),
        }],
        edge_changes,
        status_changes: vec![neural_stream_memory_ir_store_core::store::StatusChange {
            artifact_id: plan.artifact_id.clone(),
            status: if plan.is_primary_evidence() {
                neural_stream_memory_ir_contracts_core::ArtifactStatus::Active
            } else {
                neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate
            },
        }],
        events: vec![neural_stream_memory_ir_store_core::store::EventChange {
            event_identity: context.event_identity,
            kind: neural_stream_memory_ir_store_core::store::EventKind::CommitPlanned,
        }],
        mode: neural_stream_memory_ir_store_core::store::TransactionMode::Commit,
        authority: context.authority,
        current_time: Some(context.current_time),
    };
    debug_assert_eq!(request.expected_parent, plan.repository_parent);
    debug_assert_eq!(request.artifact_writes.len(), 1);
    let bytes = canonical.map(std::slice::from_ref).unwrap_or(&[]);
    crate::commit::execute_transaction(host, request, context.policy, bytes).map_err(Into::into)
}

fn duplicate_edges(
    plan: &neural_stream_memory_ir_core::admission::EvidencePersistencePlan,
) -> Vec<neural_stream_memory_ir_store_core::store::EdgeChange> {
    plan.duplicate_of
        .as_ref()
        .map(|prior| {
            vec![neural_stream_memory_ir_store_core::store::EdgeChange {
                source: prior.clone(),
                target: plan.artifact_id.clone(),
                relation: neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom,
                mutation: neural_stream_memory_ir_store_core::store::EdgeMutation::Add,
            }]
        })
        .unwrap_or_default()
}
