struct CaseContext {
    actor: neural_stream_memory_ir_policy_core::resolution::ActorFacts,
    current_time: i64,
    transition_byte: u8,
}

pub(super) fn cases(
    policy: &neural_stream_memory_ir_policy_core::resolution::MemoryPolicy,
) -> Result<Vec<super::model::DecisionRow>, super::super::issue::PolicyLoadError> {
    Ok(vec![
        open_case(
            "resolve-supported",
            policy,
            super::sample::winning_claims()?,
            CaseContext {
                actor: resolver(),
                current_time: 200,
                transition_byte: 90,
            },
        )?,
        open_case(
            "abstain-equal",
            policy,
            super::sample::equal_claims()?,
            CaseContext {
                actor: resolver(),
                current_time: 200,
                transition_byte: 92,
            },
        )?,
        open_case(
            "abstain-insufficient",
            policy,
            super::sample::insufficient_claims()?,
            CaseContext {
                actor: resolver(),
                current_time: 200,
                transition_byte: 94,
            },
        )?,
        open_case(
            "abstain-counterexample",
            policy,
            super::sample::countered_claims()?,
            CaseContext {
                actor: resolver(),
                current_time: 200,
                transition_byte: 96,
            },
        )?,
        model_advisory_case(policy)?,
        expired_authority_case(policy)?,
        retraction_case(policy)?,
        policy_drift_case(policy)?,
        expiry_case(policy)?,
    ])
}

fn resolver() -> neural_stream_memory_ir_policy_core::resolution::ActorFacts {
    super::sample::actor(vec![
        neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Resolve,
    ])
}

fn reopener() -> neural_stream_memory_ir_policy_core::resolution::ActorFacts {
    let mut actor = super::sample::actor(vec![
        neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Reopen,
    ]);
    actor.valid_until = 200_000;
    actor
}

fn open_case(
    id: &'static str,
    policy: &neural_stream_memory_ir_policy_core::resolution::MemoryPolicy,
    claims: Vec<neural_stream_memory_ir_policy_core::resolution::ClaimFacts>,
    context: CaseContext,
) -> Result<super::model::DecisionRow, super::super::issue::PolicyLoadError> {
    let state = super::sample::open_state(&claims);
    let decision = super::sample::decide(super::sample::RequestInput {
        policy,
        claims: &claims,
        state: &state,
        actor: &context.actor,
        current_time: context.current_time,
        transition_byte: context.transition_byte,
    })?;
    super::render::decision_row(id, decision)
}

fn model_advisory_case(
    policy: &neural_stream_memory_ir_policy_core::resolution::MemoryPolicy,
) -> Result<super::model::DecisionRow, super::super::issue::PolicyLoadError> {
    let claims = super::sample::winning_claims()?;
    let state = super::sample::open_state(&claims);
    let mut actor = super::sample::actor(Vec::new());
    actor.model_recommendation = Some(super::sample::content(10));
    let decision = super::sample::decide(super::sample::RequestInput {
        policy,
        claims: &claims,
        state: &state,
        actor: &actor,
        current_time: 200,
        transition_byte: 98,
    })?;
    super::render::decision_row("model-without-authority", decision)
}

fn expired_authority_case(
    policy: &neural_stream_memory_ir_policy_core::resolution::MemoryPolicy,
) -> Result<super::model::DecisionRow, super::super::issue::PolicyLoadError> {
    let claims = super::sample::winning_claims()?;
    let state = super::sample::open_state(&claims);
    let mut actor = resolver();
    actor.valid_until = 150;
    let decision = super::sample::decide(super::sample::RequestInput {
        policy,
        claims: &claims,
        state: &state,
        actor: &actor,
        current_time: 200,
        transition_byte: 100,
    })?;
    super::render::decision_row("expired-authority", decision)
}

fn retraction_case(
    policy: &neural_stream_memory_ir_policy_core::resolution::MemoryPolicy,
) -> Result<super::model::DecisionRow, super::super::issue::PolicyLoadError> {
    let mut claims = super::sample::winning_claims()?;
    let state = super::sample::resolved_state(policy, &claims)?;
    claims[0].support[0].retracted = true;
    reopened_case(
        "reopen-retracted-evidence",
        policy,
        &claims,
        &state,
        CaseContext {
            actor: reopener(),
            current_time: 200,
            transition_byte: 102,
        },
    )
}

fn policy_drift_case(
    policy: &neural_stream_memory_ir_policy_core::resolution::MemoryPolicy,
) -> Result<super::model::DecisionRow, super::super::issue::PolicyLoadError> {
    let claims = super::sample::winning_claims()?;
    let state = super::sample::resolved_state(policy, &claims)?;
    let changed = changed_policy(policy)?;
    reopened_case(
        "reopen-policy-drift",
        &changed,
        &claims,
        &state,
        CaseContext {
            actor: reopener(),
            current_time: 200,
            transition_byte: 104,
        },
    )
}

fn expiry_case(
    policy: &neural_stream_memory_ir_policy_core::resolution::MemoryPolicy,
) -> Result<super::model::DecisionRow, super::super::issue::PolicyLoadError> {
    let claims = super::sample::winning_claims()?;
    let state = super::sample::resolved_state(policy, &claims)?;
    reopened_case(
        "reopen-temporal-expiry",
        policy,
        &claims,
        &state,
        CaseContext {
            actor: reopener(),
            current_time: 100_001,
            transition_byte: 106,
        },
    )
}

fn reopened_case(
    id: &'static str,
    policy: &neural_stream_memory_ir_policy_core::resolution::MemoryPolicy,
    claims: &[neural_stream_memory_ir_policy_core::resolution::ClaimFacts],
    state: &neural_stream_memory_ir_policy_core::resolution::ConflictState,
    context: CaseContext,
) -> Result<super::model::DecisionRow, super::super::issue::PolicyLoadError> {
    let decision = super::sample::decide(super::sample::RequestInput {
        policy,
        claims,
        state,
        actor: &context.actor,
        current_time: context.current_time,
        transition_byte: context.transition_byte,
    })?;
    super::render::decision_row(id, decision)
}

fn changed_policy(
    policy: &neural_stream_memory_ir_policy_core::resolution::MemoryPolicy,
) -> Result<
    neural_stream_memory_ir_policy_core::resolution::MemoryPolicy,
    super::super::issue::PolicyLoadError,
> {
    Ok(
        neural_stream_memory_ir_policy_core::resolution::MemoryPolicy::admit(
            neural_stream_memory_ir_policy_core::resolution::PolicyDraft {
                identity: super::sample::content(3),
                source_scopes: policy.source_scopes().to_vec(),
                max_age_seconds: policy.max_age_seconds(),
                require_current_time: true,
                grouping: policy.grouping(),
                equivalence: policy.equivalence(),
                minimum_support: policy.minimum_support(),
                counterexample_veto: policy.counterexample_veto(),
                resolver_capabilities: policy.resolver_capabilities().to_vec(),
                abstain_on_equal_support: true,
                abstain_on_insufficient_support: true,
                reopen_on_evidence_retraction: true,
                reopen_on_support_invalidation: true,
                reopen_on_temporal_expiry: true,
                reopen_on_policy_drift: true,
                stable_ordering: policy.stable_ordering(),
            },
        )?,
    )
}
