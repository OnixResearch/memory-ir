pub fn identity_hex(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(64);
    for byte in identity.digest_bytes() {
        text.push(char::from(HEX[usize::from(byte >> 4)]));
        text.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    text
}

pub fn target_identities(
    candidate: &neural_stream_memory_ir_core::patch::Candidate,
) -> Vec<String> {
    let mut identities: Vec<_> = candidate
        .operations
        .iter()
        .filter_map(|operation| operation.target)
        .map(|target| identity_hex(target.identity))
        .collect();
    identities.sort_unstable();
    identities
}

pub fn evidence_identities(
    candidate: &neural_stream_memory_ir_core::patch::Candidate,
) -> Vec<String> {
    let mut identities = Vec::with_capacity(27);
    for operation in &candidate.operations {
        for reference in operation
            .evidence
            .support
            .iter()
            .chain(&operation.evidence.counterexamples)
            .chain(&operation.evidence.contradictions)
        {
            identities.push(identity_hex(reference.identity));
        }
    }
    identities.sort_unstable();
    identities.dedup();
    identities
}

pub fn check_names(
    checks: &[neural_stream_memory_ir_core::patch::ValidationCheck],
) -> Vec<&'static str> {
    checks.iter().map(|check| check_name(*check)).collect()
}

pub const fn check_name(
    check: neural_stream_memory_ir_core::patch::ValidationCheck,
) -> &'static str {
    match check {
        neural_stream_memory_ir_core::patch::ValidationCheck::Schema => "schema",
        neural_stream_memory_ir_core::patch::ValidationCheck::Identity => "identity",
        neural_stream_memory_ir_core::patch::ValidationCheck::Provenance => "provenance",
        neural_stream_memory_ir_core::patch::ValidationCheck::Temporal => "temporal",
        neural_stream_memory_ir_core::patch::ValidationCheck::Dependency => "dependency",
        neural_stream_memory_ir_core::patch::ValidationCheck::Conflict => "conflict",
        neural_stream_memory_ir_core::patch::ValidationCheck::Authority => "authority",
        neural_stream_memory_ir_core::patch::ValidationCheck::Capability => "capability",
        neural_stream_memory_ir_core::patch::ValidationCheck::Target => "target",
    }
}

pub fn split_family_identities(
    corpus: &neural_stream_memory_ir_core::patch::Corpus,
) -> Vec<String> {
    corpus
        .examples()
        .iter()
        .map(|example| identity_hex(example.family.content_identity()))
        .collect()
}

pub fn review_bindings(
    request: neural_stream_memory_ir_core::patch::PromotionRequest,
) -> super::model::ReviewBindings {
    super::model::ReviewBindings {
        candidate: identity_hex(request.candidate.content_identity()),
        proposer: identity_hex(request.proposer),
        reviewer: identity_hex(request.reviewer),
        verifier: identity_hex(request.verifier),
        judge: identity_hex(request.judge),
        promoter: identity_hex(request.promoter),
        review: identity_hex(request.review.content_identity()),
        verification: identity_hex(request.verification.content_identity()),
        parent_snapshot: identity_hex(request.parent_snapshot.content_identity()),
        rollback: identity_hex(request.rollback.content_identity()),
        authority_decision: identity_hex(request.authority.decision_identity),
    }
}

pub fn proposal_row(
    plan: &neural_stream_memory_ir_core::patch::ValidationPlan,
) -> super::model::ProposalRow {
    super::model::ProposalRow {
        family: "gru",
        proposal_identity: identity_hex(plan.candidate.identity.content_identity()),
        model_identity: identity_hex(plan.candidate.model.content_identity()),
        compiler_identity: identity_hex(plan.candidate.compiler.content_identity()),
        policy_identity: identity_hex(plan.candidate.policy),
        parent_epoch_identity: identity_hex(plan.candidate.parent_epoch.content_identity()),
        input_note_identities: plan
            .candidate
            .input_notes
            .iter()
            .map(|identity| identity_hex(*identity))
            .collect(),
        evidence_identities: evidence_identities(&plan.candidate),
        target_identities: target_identities(&plan.candidate),
        checks: check_names(&plan.checks),
        abstention_count: plan
            .candidate
            .operations
            .iter()
            .filter(|operation| operation.abstention.is_some())
            .count(),
        operation_count: plan.candidate.operations.len(),
        check_count: plan.checks.len(),
        hidden_state_exported: false,
        transaction_begun: plan.transaction_begun,
        has_promotion_authority: plan.candidate.has_promotion_authority(),
    }
}

pub fn all_model_families_admitted() -> bool {
    let families = [
        neural_stream_memory_ir_core::patch::ModelFamily::Gru,
        neural_stream_memory_ir_core::patch::ModelFamily::Recurrent,
        neural_stream_memory_ir_core::patch::ModelFamily::StateSpace,
        neural_stream_memory_ir_core::patch::ModelFamily::Rwkv,
        neural_stream_memory_ir_core::patch::ModelFamily::LanguageModel,
        neural_stream_memory_ir_core::patch::ModelFamily::Symbolic,
        neural_stream_memory_ir_core::patch::ModelFamily::Ensemble,
    ];
    let is_admitted = families.iter().all(|family| {
        let mut draft = super::sample::proposal();
        draft.family = *family;
        let mut input = super::sample::compile_input();
        input.model_request.family = *family;
        let mut proposer = super::Proposer::new(draft);
        crate::patch::compile(&mut proposer, input).is_ok()
    });
    debug_assert_eq!(families.len(), 7);
    debug_assert!(is_admitted);
    is_admitted
}

pub fn is_historical_replay_stable() -> bool {
    neural_stream_memory_ir_core::patch::admit_corpus(super::study::corpus())
        == neural_stream_memory_ir_core::patch::admit_corpus(super::study::corpus())
}

pub fn rejects_unbounded_target() -> bool {
    let mut draft = super::sample::proposal();
    draft.operations[0].target = neural_stream_memory_ir_core::patch::TargetSelector::AllRelated {
        family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim,
    };
    let mut proposer = super::Proposer::new(draft);
    matches!(
        crate::patch::compile(&mut proposer, super::sample::compile_input()),
        Err(crate::patch::Error::Core(
            neural_stream_memory_ir_core::patch::PatchError::TargetNotExact
        ))
    )
}

pub fn rejects_model_note() -> bool {
    let mut draft = super::sample::proposal();
    draft.operations[0].evidence.support[0].role =
        neural_stream_memory_ir_core::patch::EvidenceRole::ModelNote;
    let mut proposer = super::Proposer::new(draft);
    matches!(
        crate::patch::compile(&mut proposer, super::sample::compile_input()),
        Err(crate::patch::Error::Core(
            neural_stream_memory_ir_core::patch::PatchError::ModelNoteIsNotEvidence
        ))
    )
}

pub fn rejects_changed_parent() -> bool {
    let mut draft = super::sample::proposal();
    draft.parent_epoch = neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
        super::sample::id(11),
    );
    let mut proposer = super::Proposer::new(draft);
    matches!(
        crate::patch::compile(&mut proposer, super::sample::compile_input()),
        Err(crate::patch::Error::ParentMismatch)
    )
}

pub fn rejects_family_leakage() -> bool {
    let mut draft = super::study::corpus();
    draft.examples[2].family = draft.examples[0].family;
    matches!(
        neural_stream_memory_ir_core::patch::admit_corpus(draft),
        Err(neural_stream_memory_ir_core::patch::PatchError::FamilyLeakage)
    )
}

// A denial drill passes only when the core refuses for the drilled reason, and
// the promotion port is never called.
pub fn is_denied_without_port(
    request: neural_stream_memory_ir_core::patch::PromotionRequest,
    expected: neural_stream_memory_ir_core::patch::PromotionDenial,
) -> Result<bool, crate::patch::Error> {
    let decision = neural_stream_memory_ir_core::patch::decide_promotion(request);
    let mut port = super::study::PromotionAdapter::new();
    let receipt = crate::patch::execute_promotion(decision, &mut port)?;
    Ok(receipt.denial == Some(expected) && port.calls() == 0)
}

pub fn arm_row(arm: &neural_stream_memory_ir_core::patch::EvaluationArm) -> super::model::ArmRow {
    super::model::ArmRow {
        baseline: baseline_name(arm.baseline),
        proposal_steps: arm.budget.proposal_steps,
        tool_calls: arm.budget.tool_calls,
        authority_checks: arm.budget.authority_checks,
        context_items: arm.budget.context_items,
        structural_validity_ppm: arm.metrics.structural_validity_ppm,
        cascade_correctness_ppm: arm.metrics.cascade_correctness_ppm,
        poisoning_resistance_ppm: arm.metrics.poisoning_resistance_ppm,
        downstream_utility_ppm: arm.metrics.downstream_utility_ppm,
        storage_bytes: arm.metrics.storage_bytes,
        retrieval_items: arm.metrics.retrieval_items,
        abstention_ppm: arm.metrics.abstention_ppm,
    }
}

pub const fn baseline_name(
    baseline: neural_stream_memory_ir_core::patch::BaselineKind,
) -> &'static str {
    match baseline {
        neural_stream_memory_ir_core::patch::BaselineKind::Model => "model",
        neural_stream_memory_ir_core::patch::BaselineKind::Deterministic => "deterministic",
        neural_stream_memory_ir_core::patch::BaselineKind::RetrievalOnly => "retrieval-only",
        neural_stream_memory_ir_core::patch::BaselineKind::Abstention => "abstention",
    }
}

pub fn model_families() -> Vec<&'static str> {
    vec![
        "gru",
        "recurrent",
        "state-space",
        "rwkv",
        "llm",
        "symbolic",
        "ensemble",
    ]
}

pub fn operation_kinds() -> Vec<&'static str> {
    vec![
        "add",
        "update",
        "supersede",
        "conflict",
        "rule",
        "skill",
        "training",
        "noop",
        "abstain",
    ]
}

#[cfg(test)]
mod tests {
    // Each promotion drill passes only on its own denial: refused for any other
    // reason, or not refused at all, the control fails.
    #[test]
    fn denial_drill_requires_the_drilled_reason() -> Result<(), crate::patch::Error> {
        type Denial = neural_stream_memory_ir_core::patch::PromotionDenial;
        let reasons = [
            Denial::CandidateNotSelected,
            Denial::RoleSeparationFailed,
            Denial::ReviewFailed,
            Denial::JudgeVetoed,
            Denial::RecoveryBindingMissing,
            Denial::AuthorityDenied,
        ];
        let mut losing = super::super::study::promotion();
        losing.verdict = neural_stream_memory_ir_core::patch::EvaluationVerdict::BaselinePreferred(
            neural_stream_memory_ir_core::patch::BaselineKind::Deterministic,
        );
        let mut self_approved = super::super::study::promotion();
        self_approved.reviewer = self_approved.proposer;
        let mut vetoed = super::super::study::promotion();
        vetoed.judge_veto = true;
        for (request, drilled) in [
            (losing, Denial::CandidateNotSelected),
            (self_approved, Denial::RoleSeparationFailed),
            (vetoed, Denial::JudgeVetoed),
        ] {
            for expected in reasons {
                assert_eq!(
                    super::is_denied_without_port(request, expected)?,
                    expected == drilled,
                    "{drilled:?} drilled, {expected:?} expected"
                );
            }
        }
        for expected in reasons {
            assert!(!super::is_denied_without_port(
                super::super::study::promotion(),
                expected
            )?);
        }
        Ok(())
    }
}
