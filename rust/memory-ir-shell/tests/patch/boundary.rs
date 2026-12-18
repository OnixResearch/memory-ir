#[test]
fn replaceable_adapter_exports_only_a_valid_candidate() -> Result<(), Box<dyn std::error::Error>> {
    let mut proposer = neural_stream_memory_ir_shell::patch::fixture::Proposer::new(
        neural_stream_memory_ir_shell::patch::fixture::sample::proposal(),
    );
    let plan = neural_stream_memory_ir_shell::patch::compile(
        &mut proposer,
        neural_stream_memory_ir_shell::patch::fixture::sample::compile_input(),
    )?;
    assert_eq!(proposer.calls(), 1);
    assert_eq!(proposer.private_width(), 3);
    assert!(!plan.candidate.has_promotion_authority());
    assert!(!plan.transaction_begun);
    Ok(())
}

// An adapter returns at most the admitted request's operation limit: a proposal
// over it is refused before candidate admission, and exactly the limit is
// admitted.
#[test]
fn operations_beyond_the_request_budget_fail_before_candidate_admission() {
    let compile_with_limit = |limit: u64| {
        let mut input = neural_stream_memory_ir_shell::patch::fixture::sample::compile_input();
        input.model_request.operation_limit =
            neural_stream_memory_ir_contracts_core::ItemCount::from_items(limit);
        let mut proposer = neural_stream_memory_ir_shell::patch::fixture::Proposer::new(
            neural_stream_memory_ir_shell::patch::fixture::sample::proposal(),
        );
        neural_stream_memory_ir_shell::patch::compile(&mut proposer, input)
    };
    for limit in [1, 8] {
        assert!(
            matches!(
                compile_with_limit(limit),
                Err(neural_stream_memory_ir_shell::patch::Error::OperationLimitExceeded)
            ),
            "operation limit {limit}"
        );
    }
    assert!(matches!(
        compile_with_limit(9),
        Ok(plan) if plan.candidate.operations.len() == 9
    ));
}

// An adapter targets only the admitted request's available families: an
// operation whose exact, declared-new or broad target names another family is
// refused before candidate admission, wherever it is listed. An operation with
// no target needs no family, and a broad target on an available family still
// reaches the core's exact-target rule.
#[test]
fn targets_outside_the_request_families_fail_before_candidate_admission() {
    type Family = neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily;
    type Kind = neural_stream_memory_ir_core::patch::OperationKind;
    type Operation = neural_stream_memory_ir_core::patch::OperationDraft;
    type Error = neural_stream_memory_ir_shell::patch::Error;

    let compile_with = |families: &[Family], operations: Vec<Operation>| {
        let mut input = neural_stream_memory_ir_shell::patch::fixture::sample::compile_input();
        input.model_request.available_families = families.to_vec();
        let mut draft = neural_stream_memory_ir_shell::patch::fixture::sample::proposal();
        draft.operations = operations;
        let mut proposer = neural_stream_memory_ir_shell::patch::fixture::Proposer::new(draft);
        neural_stream_memory_ir_shell::patch::compile(&mut proposer, input)
            .map(|plan| plan.candidate.operations.len())
    };
    let fixture = neural_stream_memory_ir_shell::patch::fixture::sample::operations;
    let only = |kind: Kind| -> Vec<Operation> {
        fixture()
            .into_iter()
            .filter(|operation| operation.kind == kind)
            .collect()
    };
    let broad = |family: Family| -> Vec<Operation> {
        let mut operations = only(Kind::Update);
        operations[0].target =
            neural_stream_memory_ir_core::patch::TargetSelector::AllRelated { family };
        operations
    };
    let every_family = [
        Family::Episode,
        Family::CandidateClaim,
        Family::Conflict,
        Family::SymbolicRule,
        Family::TypedSkill,
        Family::TrainingRequest,
    ];

    // Under Episode alone the first operation is outside; without
    // TrainingRequest only the seventh is.
    for result in [
        compile_with(&[Family::Episode], fixture()),
        compile_with(&every_family[..5], fixture()),
        compile_with(&[Family::CandidateClaim], only(Kind::Update)),
        compile_with(&[Family::CandidateClaim], broad(Family::Episode)),
    ] {
        assert!(
            matches!(result, Err(Error::TargetFamilyUnavailable)),
            "{result:?}"
        );
    }

    let result = compile_with(&every_family, fixture());
    assert!(matches!(result, Ok(9)), "{result:?}");
    let result = compile_with(&[Family::CandidateClaim], only(Kind::Noop));
    assert!(matches!(result, Ok(1)), "{result:?}");
    let result = compile_with(&[Family::CandidateClaim], broad(Family::CandidateClaim));
    assert!(
        matches!(
            result,
            Err(Error::Core(
                neural_stream_memory_ir_core::patch::PatchError::TargetNotExact
            ))
        ),
        "{result:?}"
    );
}

#[test]
fn family_and_parent_drift_fail_before_candidate_admission() {
    let mut family_drift = neural_stream_memory_ir_shell::patch::fixture::sample::proposal();
    family_drift.family = neural_stream_memory_ir_core::patch::ModelFamily::Rwkv;
    let mut proposer = neural_stream_memory_ir_shell::patch::fixture::Proposer::new(family_drift);
    assert!(matches!(
        neural_stream_memory_ir_shell::patch::compile(
            &mut proposer,
            neural_stream_memory_ir_shell::patch::fixture::sample::compile_input(),
        ),
        Err(neural_stream_memory_ir_shell::patch::Error::FamilyMismatch)
    ));

    let mut parent_drift = neural_stream_memory_ir_shell::patch::fixture::sample::proposal();
    parent_drift.parent_epoch =
        neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
            neural_stream_memory_ir_shell::patch::fixture::sample::id(11),
        );
    let mut proposer = neural_stream_memory_ir_shell::patch::fixture::Proposer::new(parent_drift);
    assert!(matches!(
        neural_stream_memory_ir_shell::patch::compile(
            &mut proposer,
            neural_stream_memory_ir_shell::patch::fixture::sample::compile_input(),
        ),
        Err(neural_stream_memory_ir_shell::patch::Error::ParentMismatch)
    ));
}

// A fact the proposer cannot change is refused before the proposer runs, with
// the error consolidation gives it: an open boundary, a request parent or
// context clock that is not the closed epoch's, denied, early or expired
// proposal authority, and a repeated evidence fact. The unchanged input still
// calls the proposer once.
#[test]
fn input_only_refusals_precede_the_proposer() {
    type PatchError = neural_stream_memory_ir_core::patch::PatchError;
    let compile = |input| {
        let mut proposer = neural_stream_memory_ir_shell::patch::fixture::Proposer::new(
            neural_stream_memory_ir_shell::patch::fixture::sample::proposal(),
        );
        let result = neural_stream_memory_ir_shell::patch::compile(&mut proposer, input)
            .map(|plan| plan.candidate.operations.len());
        (result, proposer.calls())
    };
    let base = neural_stream_memory_ir_shell::patch::fixture::sample::compile_input;

    let (result, calls) = compile(base());
    assert!(matches!(result, Ok(9)), "{result:?}");
    assert_eq!(calls, 1);

    let mut open = base();
    open.boundary_closed_at = open.current_time + 1;
    let mut parent = base();
    parent.model_request.parent_epoch =
        neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
            neural_stream_memory_ir_shell::patch::fixture::sample::id(11),
        );
    let mut clock = base();
    clock.validation.current_time = clock.current_time - 1;
    let mut denied = base();
    denied.validation.authority.can_propose = false;
    let mut early = base();
    early.validation.authority.observed_at = early.current_time + 1;
    let mut expired = base();
    expired.validation.authority.valid_until = expired.current_time;
    let mut repeated = base();
    let fact = repeated.validation.evidence[0];
    repeated.validation.evidence.push(fact);
    for (input, expected) in [
        (open, PatchError::EpochBoundaryOpen),
        (parent, PatchError::ParentEpochMismatch),
        (clock, PatchError::ParentEpochMismatch),
        (denied, PatchError::ProposalAuthorityDenied),
        (early, PatchError::ProposalAuthorityDenied),
        (expired, PatchError::ProposalAuthorityDenied),
        (
            repeated,
            PatchError::InvalidIdentity {
                field: "duplicate-evidence-fact",
            },
        ),
    ] {
        let (result, calls) = compile(input);
        assert!(
            matches!(
                result,
                Err(neural_stream_memory_ir_shell::patch::Error::Core(error)) if error == expected
            ),
            "{expected:?}: {result:?}"
        );
        assert_eq!(calls, 0, "{expected:?}");
    }
}
