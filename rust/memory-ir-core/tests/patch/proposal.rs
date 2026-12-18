#[test]
fn all_patch_operations_remain_candidate_only() -> crate::support::TestResult {
    let plan = neural_stream_memory_ir_core::patch::validate_proposal(
        crate::support::proposal(),
        &crate::support::context(),
    )?;
    assert_eq!(plan.candidate.operations.len(), 9);
    assert_eq!(plan.checks.len(), 9);
    assert!(!plan.transaction_begun);
    assert!(!plan.candidate.has_promotion_authority());
    Ok(())
}

#[test]
fn provenance_conflict_and_target_controls_fail_closed() {
    assert_model_note_rejected();
    assert_conflict_collapse_rejected();
    assert_unbounded_target_rejected();
    assert_verified_claim_rejected();
}

#[test]
fn consolidation_requires_a_closed_exact_epoch_boundary() -> crate::support::TestResult {
    let request = consolidation_request();
    let admitted = neural_stream_memory_ir_core::patch::consolidate(request.clone())?;
    assert_eq!(admitted.candidate.input_notes, [crate::support::id(60)]);
    assert!(!admitted.transaction_begun);

    let mut early = request.clone();
    early.current_time = 99;
    early.validation.current_time = 99;
    assert_eq!(
        neural_stream_memory_ir_core::patch::consolidate(early),
        Err(neural_stream_memory_ir_core::patch::PatchError::EpochBoundaryOpen)
    );
    let mut mismatched = request;
    mismatched.proposal.input_notes = vec![crate::support::id(61)];
    assert_eq!(
        neural_stream_memory_ir_core::patch::consolidate(mismatched),
        Err(neural_stream_memory_ir_core::patch::PatchError::NoteBindingMismatch)
    );
    Ok(())
}

// Consolidation accepts exactly MAX_INPUTS notes, and only notes recorded before
// the epoch boundary closed: the close instant itself is outside the batch.
#[test]
fn consolidation_note_limit_and_close_instant_are_exact() {
    use neural_stream_memory_ir_core::patch::{consolidate, BufferedNote, PatchError};

    let mut at_limit = consolidation_request();
    at_limit.notes = (1..=128_u8)
        .map(|byte| BufferedNote {
            identity: crate::support::id(byte),
            epoch: crate::support::epoch(10),
            recorded_at: 99,
        })
        .collect();
    at_limit.proposal.input_notes = at_limit.notes.iter().map(|note| note.identity).collect();
    assert!(consolidate(at_limit.clone()).is_ok());
    at_limit.notes.push(BufferedNote {
        identity: crate::support::id(129),
        epoch: crate::support::epoch(10),
        recorded_at: 99,
    });
    at_limit.proposal.input_notes = at_limit.notes.iter().map(|note| note.identity).collect();
    assert_eq!(consolidate(at_limit), Err(PatchError::NoteBindingMismatch));

    // The current time is past the close, so only the close instant decides.
    let mut at_close = consolidation_request();
    at_close.current_time = 105;
    at_close.validation.current_time = 105;
    at_close.notes[0].recorded_at = at_close.boundary_closed_at;
    assert_eq!(
        consolidate(at_close.clone()),
        Err(PatchError::NoteBindingMismatch)
    );
    let mut before_close = at_close;
    before_close.notes[0].recorded_at = before_close.boundary_closed_at - 1;
    assert_eq!(
        consolidate(before_close).map(|plan| plan.candidate.input_notes),
        Ok(vec![crate::support::id(60)])
    );
}

// Observed notes and proposal bindings are compared as sets, while proposal order is retained.
#[test]
fn consolidation_note_bindings_are_order_independent() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::patch::{consolidate, BufferedNote};

    let mut proposed_unsorted = consolidation_request();
    proposed_unsorted.notes.push(BufferedNote {
        identity: crate::support::id(61),
        epoch: crate::support::epoch(10),
        recorded_at: 98,
    });
    proposed_unsorted.proposal.input_notes = vec![crate::support::id(61), crate::support::id(60)];
    let proposed_order = consolidate(proposed_unsorted)
        .map(|plan| (plan.candidate.input_notes, plan.transaction_begun));
    assert_eq!(
        proposed_order,
        Ok((vec![crate::support::id(61), crate::support::id(60)], false))
    );

    let mut observed_unsorted = consolidation_request();
    observed_unsorted.notes.push(BufferedNote {
        identity: crate::support::id(61),
        epoch: crate::support::epoch(10),
        recorded_at: 98,
    });
    observed_unsorted.notes.swap(0, 1);
    observed_unsorted.proposal.input_notes = vec![crate::support::id(60), crate::support::id(61)];
    let observed_order = consolidate(observed_unsorted)
        .map(|plan| (plan.candidate.input_notes, plan.transaction_begun));
    assert_eq!(
        observed_order,
        Ok((vec![crate::support::id(60), crate::support::id(61)], false))
    );
    Ok(())
}

#[test]
fn every_model_family_uses_the_same_bounded_request() -> crate::support::TestResult {
    let families = [
        neural_stream_memory_ir_core::patch::ModelFamily::Gru,
        neural_stream_memory_ir_core::patch::ModelFamily::Recurrent,
        neural_stream_memory_ir_core::patch::ModelFamily::StateSpace,
        neural_stream_memory_ir_core::patch::ModelFamily::Rwkv,
        neural_stream_memory_ir_core::patch::ModelFamily::LanguageModel,
        neural_stream_memory_ir_core::patch::ModelFamily::Symbolic,
        neural_stream_memory_ir_core::patch::ModelFamily::Ensemble,
    ];
    for family in families {
        let request = neural_stream_memory_ir_core::patch::ModelRequest {
            family,
            parent_epoch: crate::support::epoch(10),
            context: vec![crate::support::id(40)],
            available_families: vec![
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim,
            ],
            input_limit: neural_stream_memory_ir_contracts_core::ItemCount::from_items(4),
            operation_limit: neural_stream_memory_ir_contracts_core::ItemCount::from_items(4),
        };
        let admitted = neural_stream_memory_ir_core::patch::admit_model_request(request)?;
        assert_eq!(admitted.family, family);
        assert_eq!(admitted.context.len(), 1);
    }
    Ok(())
}

// A model request's input budget is one to 128 and covers its context, its output
// budget is one to 32, it names one to fourteen distinct target families, it
// repeats no context identity, and its parent is never the absent epoch.
#[test]
fn model_request_budgets_families_and_context_are_bounded() {
    use neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily;
    use neural_stream_memory_ir_contracts_core::ItemCount;
    use neural_stream_memory_ir_core::patch::{
        admit_model_request, ModelFamily, ModelRequest, PatchError,
    };

    let base = || ModelRequest {
        family: ModelFamily::Rwkv,
        parent_epoch: crate::support::epoch(10),
        context: vec![crate::support::id(40), crate::support::id(41)],
        available_families: vec![ArtifactFamily::CandidateClaim],
        input_limit: ItemCount::from_items(2),
        operation_limit: ItemCount::from_items(32),
    };
    assert_eq!(admit_model_request(base()), Ok(base()));

    let every_family = vec![
        ArtifactFamily::Evidence,
        ArtifactFamily::Episode,
        ArtifactFamily::CandidateClaim,
        ArtifactFamily::VerifiedClaim,
        ArtifactFamily::Conflict,
        ArtifactFamily::Hypothesis,
        ArtifactFamily::SymbolicRule,
        ArtifactFamily::TypedSkill,
        ArtifactFamily::TrainingRequest,
        ArtifactFamily::TrainingSet,
        ArtifactFamily::ParametricPatch,
        ArtifactFamily::TaskImage,
        ArtifactFamily::Activation,
        ArtifactFamily::LatentEncoding,
    ];
    let widest = ModelRequest {
        available_families: every_family.clone(),
        input_limit: ItemCount::from_items(128),
        ..base()
    };
    assert_eq!(admit_model_request(widest.clone()), Ok(widest));

    for (input, operations) in [(0, 4), (129, 4), (1, 4), (4, 0), (4, 33)] {
        let request = ModelRequest {
            input_limit: ItemCount::from_items(input),
            operation_limit: ItemCount::from_items(operations),
            ..base()
        };
        assert_eq!(
            admit_model_request(request),
            Err(PatchError::ModelBudgetExceeded),
            "input limit {input}, operation limit {operations}"
        );
    }
    // A zero input budget is refused even when there is no context to exceed it.
    assert_eq!(
        admit_model_request(ModelRequest {
            context: Vec::new(),
            input_limit: ItemCount::from_items(0),
            ..base()
        }),
        Err(PatchError::ModelBudgetExceeded)
    );
    assert_eq!(
        admit_model_request(ModelRequest {
            context: vec![crate::support::id(40), crate::support::id(0)],
            ..base()
        }),
        Err(PatchError::InvalidIdentity {
            field: "model-context"
        })
    );
    assert_eq!(
        admit_model_request(ModelRequest {
            parent_epoch: crate::support::epoch(0),
            ..base()
        }),
        Err(PatchError::InvalidIdentity {
            field: "parent-epoch"
        })
    );

    let mut crowded = every_family;
    crowded.push(ArtifactFamily::Evidence);
    for available_families in [Vec::new(), crowded] {
        assert_eq!(
            admit_model_request(ModelRequest {
                available_families,
                ..base()
            }),
            Err(PatchError::InvalidCount {
                field: "available-families"
            })
        );
    }

    let duplicate = Err(PatchError::InvalidIdentity {
        field: "model-request-duplicate",
    });
    assert_eq!(
        admit_model_request(ModelRequest {
            context: vec![crate::support::id(40), crate::support::id(40)],
            ..base()
        }),
        duplicate
    );
    assert_eq!(
        admit_model_request(ModelRequest {
            available_families: vec![
                ArtifactFamily::CandidateClaim,
                ArtifactFamily::CandidateClaim
            ],
            ..base()
        }),
        duplicate
    );
}

fn assert_model_note_rejected() {
    let mut draft = crate::support::proposal();
    draft.operations[0].evidence.support[0].role =
        neural_stream_memory_ir_core::patch::EvidenceRole::ModelNote;
    assert_eq!(
        neural_stream_memory_ir_core::patch::validate_proposal(draft, &crate::support::context()),
        Err(neural_stream_memory_ir_core::patch::PatchError::ModelNoteIsNotEvidence)
    );
}

fn assert_conflict_collapse_rejected() {
    let mut draft = crate::support::proposal();
    draft.operations[0].evidence.counterexamples = vec![crate::support::reference(
        41,
        neural_stream_memory_ir_core::patch::EvidenceRole::Assertion,
    )];
    assert_eq!(
        neural_stream_memory_ir_core::patch::validate_proposal(draft, &crate::support::context()),
        Err(neural_stream_memory_ir_core::patch::PatchError::ConflictMustBePreserved)
    );
}

fn assert_unbounded_target_rejected() {
    let mut draft = crate::support::proposal();
    draft.operations[0].target = neural_stream_memory_ir_core::patch::TargetSelector::AllRelated {
        family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim,
    };
    assert_eq!(
        neural_stream_memory_ir_core::patch::validate_proposal(draft, &crate::support::context()),
        Err(neural_stream_memory_ir_core::patch::PatchError::TargetNotExact)
    );
}

fn assert_verified_claim_rejected() {
    let mut draft = crate::support::proposal();
    draft.operations[0].target = neural_stream_memory_ir_core::patch::TargetSelector::DeclaredNew {
        family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::VerifiedClaim,
        identity: crate::support::id(55),
        surface: neural_stream_memory_ir_core::patch::ChangedSurface::Content,
        expected: neural_stream_memory_ir_core::patch::ExpectedEffect::CreateCandidate,
    };
    assert_eq!(
        neural_stream_memory_ir_core::patch::validate_proposal(draft, &crate::support::context()),
        Err(neural_stream_memory_ir_core::patch::PatchError::OperationFamilyMismatch)
    );
}

fn consolidation_request() -> neural_stream_memory_ir_core::patch::ConsolidationRequest {
    neural_stream_memory_ir_core::patch::ConsolidationRequest {
        closed_epoch: crate::support::epoch(10),
        boundary_closed_at: 100,
        current_time: 100,
        notes: vec![neural_stream_memory_ir_core::patch::BufferedNote {
            identity: crate::support::id(60),
            epoch: crate::support::epoch(10),
            recorded_at: 99,
        }],
        proposal: crate::support::proposal(),
        validation: crate::support::context(),
    }
}

// The absent digest names nothing, so it cannot serve as evidence or as an
// existing target even when the adapter supplies facts that carry it.
#[test]
fn absent_digests_never_name_evidence_or_existing_targets() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::patch::{
        validate_proposal, EvidenceRole, PatchError, TargetSelector,
    };

    let mut with_absent_evidence = crate::support::context();
    with_absent_evidence
        .evidence
        .push(crate::support::evidence_fact(0, EvidenceRole::Observation));
    let mut draft = crate::support::proposal();
    draft.operations = vec![crate::support::new_operation(
        crate::support::Kind::Add,
        crate::support::Family::CandidateClaim,
        50,
        crate::support::Effect::CreateCandidate,
        crate::support::evidence(&[0], &[], &[]),
    )];
    assert_eq!(
        validate_proposal(draft, &with_absent_evidence),
        Err(PatchError::InvalidIdentity { field: "evidence" })
    );

    let mut with_absent_artifact = crate::support::context();
    with_absent_artifact
        .artifacts
        .push(crate::support::artifact(0, crate::support::Family::Episode));
    let mut draft = crate::support::proposal();
    draft.operations = vec![crate::support::exact_operation(
        crate::support::Kind::Update,
        crate::support::Family::Episode,
        0,
        crate::support::Effect::ReplaceVersion,
    )];
    assert!(matches!(
        draft.operations[0].target,
        TargetSelector::Exact { .. }
    ));
    assert_eq!(
        validate_proposal(draft, &with_absent_artifact),
        Err(PatchError::InvalidIdentity {
            field: "existing-target"
        })
    );
    Ok(())
}

// Evidence references must match both the identity and role of an admitted fact,
// and each evidence identity names one fact, so list order never picks the fact.
#[test]
fn evidence_lookup_requires_identity_and_role_match() {
    use neural_stream_memory_ir_core::patch::{
        validate_proposal, EvidenceFact, EvidenceRole, PatchError,
    };

    let mut wrong_identity = crate::support::proposal();
    wrong_identity.operations[0].evidence.support[0].identity = crate::support::id(99);
    assert_eq!(
        validate_proposal(wrong_identity, &crate::support::context()),
        Err(PatchError::EvidenceNotAdmitted)
    );

    let mut wrong_role = crate::support::context();
    wrong_role.evidence[0].role = EvidenceRole::Assertion;
    assert_eq!(
        validate_proposal(crate::support::proposal(), &wrong_role),
        Err(PatchError::EvidenceNotAdmitted)
    );

    // A second fact for a listed identity is refused before or after the first,
    // whether it is retracted, expired, identical, or under another role.
    let fact = crate::support::evidence_fact(40, EvidenceRole::Observation);
    let with_copy = |copy: EvidenceFact, is_first: bool| {
        let mut context = crate::support::context();
        if is_first {
            context.evidence.insert(0, copy);
        } else {
            context.evidence.push(copy);
        }
        validate_proposal(crate::support::proposal(), &context)
            .map(|plan| plan.candidate.operations.len())
    };
    let copies = [
        EvidenceFact {
            retracted: true,
            ..fact
        },
        EvidenceFact {
            valid_until: Some(100),
            ..fact
        },
        fact,
        EvidenceFact {
            role: EvidenceRole::ModelNote,
            ..fact
        },
    ];
    for copy in copies {
        for is_first in [false, true] {
            assert_eq!(
                with_copy(copy, is_first),
                Err(PatchError::InvalidIdentity {
                    field: "duplicate-evidence-fact"
                }),
                "{copy:?} listed first: {is_first}"
            );
        }
    }
    // The same retracted fact under an unlisted identity changes nothing.
    let unlisted = EvidenceFact {
        identity: crate::support::id(43),
        ..copies[0]
    };
    assert_eq!(with_copy(unlisted, false), Ok(9));
    assert_eq!(with_copy(unlisted, true), Ok(9));
}

// Contradictory evidence cannot be attached to an ordinary candidate operation.
#[test]
fn contradictions_must_be_preserved() {
    use neural_stream_memory_ir_core::patch::{validate_proposal, PatchError};

    let mut draft = crate::support::proposal();
    draft.operations[0].evidence.contradictions = vec![crate::support::reference(
        42,
        neural_stream_memory_ir_core::patch::EvidenceRole::Execution,
    )];
    assert_eq!(
        validate_proposal(draft, &crate::support::context()),
        Err(PatchError::ConflictMustBePreserved)
    );
}

// Existing targets must match the requested family and remain active, and each
// artifact identity names one fact, so no second copy can supply the match.
#[test]
fn existing_target_requires_matching_active_fact() {
    use neural_stream_memory_ir_core::patch::{validate_proposal, ArtifactFact, PatchError};

    let mut wrong_family = crate::support::context();
    wrong_family.artifacts[0].family = crate::support::Family::TypedSkill;
    let mut draft = crate::support::proposal();
    draft.operations[0] = crate::support::exact_operation(
        crate::support::Kind::Update,
        crate::support::Family::Episode,
        20,
        crate::support::Effect::ReplaceVersion,
    );
    assert_eq!(
        validate_proposal(draft, &wrong_family),
        Err(PatchError::ExistingTargetMismatch)
    );

    let mut inactive = crate::support::context();
    inactive.artifacts[0].active = false;
    let mut draft = crate::support::proposal();
    draft.operations[0] = crate::support::exact_operation(
        crate::support::Kind::Update,
        crate::support::Family::Episode,
        20,
        crate::support::Effect::ReplaceVersion,
    );
    assert_eq!(
        validate_proposal(draft, &inactive),
        Err(PatchError::ExistingTargetMismatch)
    );

    // A second fact for a listed artifact is refused before or after the first,
    // whether it is inactive, of another family, or identical.
    let fact = crate::support::artifact(20, crate::support::Family::Episode);
    let with_copy = |copy: ArtifactFact, is_first: bool| {
        let mut context = crate::support::context();
        if is_first {
            context.artifacts.insert(0, copy);
        } else {
            context.artifacts.push(copy);
        }
        validate_proposal(crate::support::proposal(), &context)
            .map(|plan| plan.candidate.operations.len())
    };
    let copies = [
        ArtifactFact {
            active: false,
            ..fact
        },
        ArtifactFact {
            family: crate::support::Family::TypedSkill,
            ..fact
        },
        fact,
    ];
    for copy in copies {
        for is_first in [false, true] {
            assert_eq!(
                with_copy(copy, is_first),
                Err(PatchError::InvalidIdentity {
                    field: "duplicate-artifact-fact"
                }),
                "{copy:?} listed first: {is_first}"
            );
        }
    }
    // The same inactive fact under an unlisted identity changes nothing.
    let unlisted = ArtifactFact {
        identity: crate::support::id(22),
        ..copies[0]
    };
    assert_eq!(with_copy(unlisted, false), Ok(9));
    assert_eq!(with_copy(unlisted, true), Ok(9));
}

// Every consolidation binding is checked: epochs (never the absent one), shared
// current time, note count, note epoch and recorded time, duplicate and absent
// note identities, and the exact match between observed notes and the proposal's
// input list.
#[test]
fn consolidation_rejects_every_mismatched_binding() {
    use neural_stream_memory_ir_core::patch::{consolidate, BufferedNote, PatchError};

    let expect = |request: neural_stream_memory_ir_core::patch::ConsolidationRequest,
                  expected: PatchError| {
        assert_eq!(consolidate(request), Err(expected));
    };

    let mut parent = consolidation_request();
    parent.proposal.parent_epoch = crate::support::epoch(11);
    expect(parent, PatchError::ParentEpochMismatch);

    let mut epoch = consolidation_request();
    epoch.validation.current_epoch = crate::support::epoch(11);
    expect(epoch, PatchError::ParentEpochMismatch);

    let mut time = consolidation_request();
    time.validation.current_time = 101;
    expect(time, PatchError::ParentEpochMismatch);

    let mut no_notes = consolidation_request();
    no_notes.notes.clear();
    no_notes.proposal.input_notes.clear();
    expect(no_notes, PatchError::NoteBindingMismatch);

    let mut note_epoch = consolidation_request();
    note_epoch.notes[0].epoch = crate::support::epoch(11);
    expect(note_epoch, PatchError::NoteBindingMismatch);

    let mut late_note = consolidation_request();
    late_note.notes[0].recorded_at = 101;
    expect(late_note, PatchError::NoteBindingMismatch);

    let mut absent = consolidation_request();
    absent.notes[0].identity = crate::support::id(0);
    absent.proposal.input_notes = vec![crate::support::id(0)];
    expect(absent, PatchError::NoteBindingMismatch);

    let mut duplicated = consolidation_request();
    duplicated.notes.push(BufferedNote {
        identity: crate::support::id(60),
        ..duplicated.notes[0]
    });
    duplicated.proposal.input_notes = vec![crate::support::id(60), crate::support::id(60)];
    expect(duplicated, PatchError::NoteBindingMismatch);

    // Bindings that all name the absent epoch still fail; the same request on
    // another shared epoch is admitted.
    let on_epoch = |byte: u8| {
        let mut request = consolidation_request();
        request.closed_epoch = crate::support::epoch(byte);
        request.proposal.parent_epoch = crate::support::epoch(byte);
        request.validation.current_epoch = crate::support::epoch(byte);
        request.notes[0].epoch = crate::support::epoch(byte);
        request
    };
    expect(
        on_epoch(0),
        PatchError::InvalidIdentity {
            field: "parent-epoch",
        },
    );
    assert_eq!(
        consolidate(on_epoch(11)).map(|plan| plan.candidate.parent_epoch),
        Ok(crate::support::epoch(11))
    );
}

// The facts a proposer cannot change are refused before one runs, each with the
// error consolidation returns for the same request; a fault only the proposal
// carries is left to consolidation.
#[test]
fn frozen_inputs_are_refused_as_consolidation_refuses_them() {
    use neural_stream_memory_ir_core::patch::{
        consolidate, validate_frozen_inputs, BufferedNote, ConsolidationRequest, PatchError,
    };

    let check = |request: &ConsolidationRequest| {
        validate_frozen_inputs(
            request.proposal.parent_epoch,
            request.closed_epoch,
            request.boundary_closed_at,
            request.current_time,
            &request.notes,
            &request.validation,
        )
    };
    let expect = |request: ConsolidationRequest, expected: PatchError| {
        assert_eq!(check(&request), Err(expected), "{request:?}");
        assert_eq!(consolidate(request), Err(expected));
    };

    let control = consolidation_request();
    assert_eq!(check(&control), Ok(()));
    assert!(consolidate(control).is_ok());

    let mut open = consolidation_request();
    open.boundary_closed_at = 101;
    expect(open, PatchError::EpochBoundaryOpen);

    let mut parent = consolidation_request();
    parent.proposal.parent_epoch = crate::support::epoch(11);
    expect(parent, PatchError::ParentEpochMismatch);
    let mut epoch = consolidation_request();
    epoch.validation.current_epoch = crate::support::epoch(11);
    expect(epoch, PatchError::ParentEpochMismatch);
    let mut clock = consolidation_request();
    clock.validation.current_time = 99;
    expect(clock, PatchError::ParentEpochMismatch);

    let mut no_notes = consolidation_request();
    no_notes.notes.clear();
    no_notes.proposal.input_notes.clear();
    expect(no_notes, PatchError::NoteBindingMismatch);
    let mut at_limit = consolidation_request();
    at_limit.notes = (1..=128_u8)
        .map(|byte| BufferedNote {
            identity: crate::support::id(byte),
            epoch: crate::support::epoch(10),
            recorded_at: 99,
        })
        .collect();
    assert_eq!(check(&at_limit), Ok(()));
    at_limit.notes.push(BufferedNote {
        identity: crate::support::id(129),
        epoch: crate::support::epoch(10),
        recorded_at: 99,
    });
    at_limit.proposal.input_notes = at_limit.notes.iter().map(|note| note.identity).collect();
    expect(at_limit, PatchError::NoteBindingMismatch);
    let mut note_epoch = consolidation_request();
    note_epoch.notes[0].epoch = crate::support::epoch(11);
    expect(note_epoch, PatchError::NoteBindingMismatch);
    let mut at_close = consolidation_request();
    at_close.notes[0].recorded_at = at_close.boundary_closed_at;
    expect(at_close, PatchError::NoteBindingMismatch);
    let mut absent = consolidation_request();
    absent.notes[0].identity = crate::support::id(0);
    absent.proposal.input_notes = vec![crate::support::id(0)];
    expect(absent, PatchError::NoteBindingMismatch);
    let mut duplicated = consolidation_request();
    duplicated.notes.push(BufferedNote {
        recorded_at: 98,
        ..duplicated.notes[0]
    });
    expect(duplicated, PatchError::NoteBindingMismatch);

    let mut absent_epoch = consolidation_request();
    absent_epoch.closed_epoch = crate::support::epoch(0);
    absent_epoch.proposal.parent_epoch = crate::support::epoch(0);
    absent_epoch.validation.current_epoch = crate::support::epoch(0);
    absent_epoch.notes[0].epoch = crate::support::epoch(0);
    expect(
        absent_epoch,
        PatchError::InvalidIdentity {
            field: "parent-epoch",
        },
    );

    let mut denied = consolidation_request();
    denied.validation.authority.can_propose = false;
    expect(denied, PatchError::ProposalAuthorityDenied);
    let mut early = consolidation_request();
    early.validation.authority.observed_at = 101;
    expect(early, PatchError::ProposalAuthorityDenied);
    let mut expired = consolidation_request();
    expired.validation.authority.valid_until = 100;
    expect(expired, PatchError::ProposalAuthorityDenied);
    let mut unlisted = consolidation_request();
    unlisted.validation.authority.allowed_families.clear();
    expect(unlisted, PatchError::ProposalAuthorityDenied);
    let mut repeated = consolidation_request();
    let family = repeated.validation.authority.allowed_families[0];
    repeated.validation.authority.allowed_families.push(family);
    expect(repeated, PatchError::ProposalAuthorityDenied);
    let mut unnamed = consolidation_request();
    unnamed.validation.authority.decision_identity = crate::support::id(0);
    expect(
        unnamed,
        PatchError::InvalidIdentity {
            field: "proposal-authority",
        },
    );

    let mut evidence = consolidation_request();
    let fact = evidence.validation.evidence[0];
    evidence.validation.evidence.push(fact);
    expect(
        evidence,
        PatchError::InvalidIdentity {
            field: "duplicate-evidence-fact",
        },
    );
    let mut artifacts = consolidation_request();
    let fact = artifacts.validation.artifacts[0];
    artifacts.validation.artifacts.push(fact);
    expect(
        artifacts,
        PatchError::InvalidIdentity {
            field: "duplicate-artifact-fact",
        },
    );

    let mut unbound = consolidation_request();
    unbound.proposal.input_notes = vec![crate::support::id(61)];
    assert_eq!(check(&unbound), Ok(()));
    assert_eq!(consolidate(unbound), Err(PatchError::NoteBindingMismatch));
}

// Terminal operations must carry the matching abstention shape, and exact targets
// must be active artifacts with a valid kind and a declared surface.
#[test]
fn terminal_and_exact_targets_are_validated() {
    use neural_stream_memory_ir_core::patch::{
        validate_proposal, AbstentionReason, ChangedSurface, ExpectedEffect, OperationDraft,
        OperationKind, PatchError, TargetSelector,
    };

    let expect = |operation: OperationDraft, expected: PatchError| {
        let mut draft = crate::support::proposal();
        draft.operations = vec![operation];
        assert_eq!(
            validate_proposal(draft, &crate::support::context()),
            Err(expected)
        );
    };

    // A noop that abstains, or an abstention that does not, is a shape mismatch.
    let mut abstaining_noop = crate::support::terminal_operation(OperationKind::Noop, None);
    abstaining_noop.abstention = Some(AbstentionReason::InsufficientSupport);
    expect(abstaining_noop, PatchError::TerminalOperationMismatch);
    let mut silent_abstain = crate::support::terminal_operation(OperationKind::Abstain, None);
    silent_abstain.abstention = None;
    expect(silent_abstain, PatchError::TerminalOperationMismatch);

    // An exact target names one artifact; a wildcard selector is refused.
    let wildcard = OperationDraft {
        target: TargetSelector::AllRelated {
            family: crate::support::Family::Episode,
        },
        ..crate::support::exact_operation(
            OperationKind::Update,
            crate::support::Family::Episode,
            20,
            ExpectedEffect::ReplaceVersion,
        )
    };
    expect(wildcard, PatchError::TargetNotExact);

    // A wrong effect kind, a verified-claim family, an inactive target and a
    // missing surface are each refused.
    let wrong_effect = crate::support::exact_operation(
        OperationKind::Update,
        crate::support::Family::Episode,
        20,
        ExpectedEffect::SupersedeTarget,
    );
    expect(wrong_effect, PatchError::OperationFamilyMismatch);
    let verified = crate::support::exact_operation(
        OperationKind::Update,
        crate::support::Family::VerifiedClaim,
        20,
        ExpectedEffect::ReplaceVersion,
    );
    expect(verified, PatchError::OperationFamilyMismatch);
    let missing = crate::support::exact_operation(
        OperationKind::Update,
        crate::support::Family::Episode,
        99,
        ExpectedEffect::ReplaceVersion,
    );
    expect(missing, PatchError::ExistingTargetMismatch);
    let mut surface = crate::support::exact_operation(
        OperationKind::Update,
        crate::support::Family::Episode,
        20,
        ExpectedEffect::ReplaceVersion,
    );
    if let TargetSelector::Exact {
        surface: changed, ..
    } = &mut surface.target
    {
        *changed = ChangedSurface::None;
    }
    expect(surface, PatchError::ExistingTargetMismatch);

    // A declared-new target may not already exist, and needs a declared surface.
    let existing = crate::support::new_operation(
        OperationKind::Add,
        crate::support::Family::Episode,
        20,
        ExpectedEffect::CreateCandidate,
        crate::support::evidence(&[40], &[], &[]),
    );
    expect(existing, PatchError::NewTargetExists);
    let mut new_surface = crate::support::new_operation(
        OperationKind::Add,
        crate::support::Family::CandidateClaim,
        55,
        ExpectedEffect::CreateCandidate,
        crate::support::evidence(&[40], &[], &[]),
    );
    if let TargetSelector::DeclaredNew {
        surface: changed, ..
    } = &mut new_surface.target
    {
        *changed = ChangedSurface::None;
    }
    expect(new_surface, PatchError::OperationFamilyMismatch);
}

// A learned proposal neither declares a new latent encoding nor updates or
// supersedes an existing one, even under authority that allows the family:
// only its encoding pipeline produces a latent store. The same additions of a
// candidate claim, and the same changes to an existing episode, are admitted.
#[test]
fn a_learned_proposal_cannot_create_or_change_a_latent_encoding() {
    use neural_stream_memory_ir_core::patch::{
        validate_proposal, ExpectedEffect, OperationDraft, OperationKind, PatchError,
    };

    let mut context = crate::support::context();
    context.artifacts.push(crate::support::artifact(
        22,
        crate::support::Family::LatentEncoding,
    ));
    context
        .authority
        .allowed_families
        .push(crate::support::Family::LatentEncoding);
    let validate = |operation: OperationDraft| {
        let mut draft = crate::support::proposal();
        draft.operations = vec![operation];
        validate_proposal(draft, &context).map(|plan| {
            plan.candidate.operations[0]
                .target
                .map(|target| target.family)
        })
    };
    let add = |family| {
        crate::support::new_operation(
            OperationKind::Add,
            family,
            55,
            ExpectedEffect::CreateCandidate,
            crate::support::evidence(&[40], &[], &[]),
        )
    };
    assert_eq!(
        validate(add(crate::support::Family::LatentEncoding)),
        Err(PatchError::OperationFamilyMismatch)
    );
    assert_eq!(
        validate(add(crate::support::Family::CandidateClaim)),
        Ok(Some(crate::support::Family::CandidateClaim))
    );
    for (kind, expected) in [
        (OperationKind::Update, ExpectedEffect::ReplaceVersion),
        (OperationKind::Supersede, ExpectedEffect::SupersedeTarget),
    ] {
        assert_eq!(
            validate(crate::support::exact_operation(
                kind,
                crate::support::Family::LatentEncoding,
                22,
                expected,
            )),
            Err(PatchError::OperationFamilyMismatch),
            "{kind:?}"
        );
        assert_eq!(
            validate(crate::support::exact_operation(
                kind,
                crate::support::Family::Episode,
                20,
                expected,
            )),
            Ok(Some(crate::support::Family::Episode)),
            "{kind:?}"
        );
    }
}

// Abstention detail belongs only to an abstention: each semantic kind carrying
// any reason is refused, while the same operation without one, and an abstention
// with each reason, are admitted.
#[test]
fn abstention_detail_belongs_only_to_an_abstention() {
    use neural_stream_memory_ir_core::patch::{
        validate_proposal, AbstentionReason, OperationDraft, OperationKind, PatchError,
    };

    let validate = |operation: OperationDraft| {
        let mut draft = crate::support::proposal();
        draft.operations = vec![operation];
        validate_proposal(draft, &crate::support::context())
            .map(|plan| plan.candidate.operations[0].abstention)
    };
    let reasons = [
        AbstentionReason::InsufficientSupport,
        AbstentionReason::CounterexampleConflict,
        AbstentionReason::TargetUnavailable,
        AbstentionReason::UncertaintyTooHigh,
    ];
    let semantic: Vec<_> = crate::support::operations()
        .into_iter()
        .filter(|operation| !matches!(operation.kind, OperationKind::Noop | OperationKind::Abstain))
        .collect();
    assert_eq!(semantic.len(), 7);
    for operation in semantic {
        let kind = operation.kind;
        for reason in reasons {
            let abstaining = OperationDraft {
                abstention: Some(reason),
                ..operation.clone()
            };
            assert_eq!(
                validate(abstaining),
                Err(PatchError::AbstentionMismatch),
                "{kind:?} with {reason:?}"
            );
        }
        assert_eq!(validate(operation), Ok(None), "{kind:?}");
    }
    for reason in reasons {
        assert_eq!(
            validate(crate::support::terminal_operation(
                OperationKind::Abstain,
                Some(reason)
            )),
            Ok(Some(reason))
        );
    }
}

// A no-op or an abstention changes nothing, so it depends on nothing: one that
// names a dependency is a terminal-shape mismatch even when every dependency is
// an active artifact, while the same operation without one is admitted.
#[test]
fn terminal_operations_name_no_dependencies() {
    use neural_stream_memory_ir_core::patch::{
        validate_proposal, AbstentionReason, OperationDraft, OperationKind, PatchError,
    };

    let validate = |operation: OperationDraft| {
        let mut draft = crate::support::proposal();
        draft.operations = vec![operation];
        validate_proposal(draft, &crate::support::context())
            .map(|plan| plan.candidate.operations[0].dependencies.len())
    };
    for terminal in [
        crate::support::terminal_operation(OperationKind::Noop, None),
        crate::support::terminal_operation(
            OperationKind::Abstain,
            Some(AbstentionReason::InsufficientSupport),
        ),
    ] {
        let kind = terminal.kind;
        for bytes in [vec![20], vec![21], vec![20, 21]] {
            let dependent = OperationDraft {
                dependencies: bytes.iter().copied().map(crate::support::id).collect(),
                ..terminal.clone()
            };
            assert_eq!(
                validate(dependent),
                Err(PatchError::TerminalOperationMismatch),
                "{kind:?} depending on {bytes:?}"
            );
        }
        assert_eq!(validate(terminal), Ok(0), "{kind:?}");
    }
}

// One operation binds each target identity: two declared-new families, two
// effects on one existing artifact, or the same operation twice are refused,
// adjacent or not. Each binding's own identity checks still come first.
#[test]
fn each_target_identity_is_bound_by_one_operation() {
    use neural_stream_memory_ir_core::patch::{
        validate_proposal, ExpectedEffect, OperationDraft, OperationKind, PatchError,
    };

    let validate = |operations: Vec<OperationDraft>| {
        let mut draft = crate::support::proposal();
        draft.operations = operations;
        validate_proposal(draft, &crate::support::context())
            .map(|plan| plan.candidate.operations.len())
    };
    let new = |kind, family, byte| {
        crate::support::new_operation(
            kind,
            family,
            byte,
            ExpectedEffect::CreateCandidate,
            crate::support::evidence(&[40], &[], &[]),
        )
    };
    let claim = |byte| {
        new(
            OperationKind::Add,
            crate::support::Family::CandidateClaim,
            byte,
        )
    };
    let rule = |byte| {
        new(
            OperationKind::ProposeRule,
            crate::support::Family::SymbolicRule,
            byte,
        )
    };
    let update = crate::support::exact_operation(
        OperationKind::Update,
        crate::support::Family::Episode,
        20,
        ExpectedEffect::ReplaceVersion,
    );
    let supersede = |family, byte| {
        crate::support::exact_operation(
            OperationKind::Supersede,
            family,
            byte,
            ExpectedEffect::SupersedeTarget,
        )
    };
    let duplicate = Err(PatchError::InvalidIdentity {
        field: "duplicate-target",
    });

    assert_eq!(
        validate(vec![claim(50), update.clone(), rule(50)]),
        duplicate
    );
    assert_eq!(
        validate(vec![
            update.clone(),
            claim(52),
            supersede(crate::support::Family::Episode, 20)
        ]),
        duplicate
    );
    assert_eq!(validate(vec![claim(50), claim(50)]), duplicate);

    // The same shapes on distinct identities are admitted.
    assert_eq!(validate(vec![claim(50), update.clone(), rule(52)]), Ok(3));
    assert_eq!(
        validate(vec![
            update,
            claim(52),
            supersede(crate::support::Family::TypedSkill, 21)
        ]),
        Ok(3)
    );
    assert_eq!(validate(vec![claim(50), claim(51)]), Ok(2));

    // Two bindings of the absent digest report the absence, not the repeat.
    assert_eq!(
        validate(vec![claim(0), claim(0)]),
        Err(PatchError::InvalidIdentity {
            field: "new-target"
        })
    );
}

// The proposal envelope bounds the operation and note counts, refuses duplicate
// notes, and requires current, unexpired proposal authority over the target family.
#[test]
fn proposal_envelope_and_authority_are_bounded() {
    use neural_stream_memory_ir_core::patch::{validate_proposal, PatchError};

    let expect = |draft: neural_stream_memory_ir_core::patch::ProposalDraft,
                  context: neural_stream_memory_ir_core::patch::ValidationContext,
                  expected: PatchError| {
        assert_eq!(validate_proposal(draft, &context), Err(expected));
    };

    let mut empty = crate::support::proposal();
    empty.operations.clear();
    expect(
        empty,
        crate::support::context(),
        PatchError::InvalidCount {
            field: "operations",
        },
    );

    let mut crowded = crate::support::proposal();
    let repeated = crowded.operations[0].clone();
    crowded.operations = vec![repeated; 33];
    expect(
        crowded,
        crate::support::context(),
        PatchError::InvalidCount {
            field: "operations",
        },
    );

    let mut many_notes = crate::support::proposal();
    many_notes.input_notes = (1..=129_u8).map(crate::support::id).collect();
    expect(
        many_notes,
        crate::support::context(),
        PatchError::InvalidCount {
            field: "input-notes",
        },
    );

    let mut duplicate_notes = crate::support::proposal();
    duplicate_notes.input_notes = vec![crate::support::id(60), crate::support::id(60)];
    expect(
        duplicate_notes,
        crate::support::context(),
        PatchError::InvalidIdentity {
            field: "duplicate-input-note",
        },
    );

    let mut unnamed = crate::support::proposal();
    unnamed.identity =
        neural_stream_memory_ir_core::patch::ProposalIdentity::from_content(crate::support::id(0));
    expect(
        unnamed,
        crate::support::context(),
        PatchError::InvalidIdentity { field: "proposal" },
    );

    let mut stale = crate::support::proposal();
    stale.parent_epoch = crate::support::epoch(11);
    expect(
        stale,
        crate::support::context(),
        PatchError::ParentEpochMismatch,
    );

    let mut unapproved = crate::support::context();
    unapproved.authority.can_propose = false;
    expect(
        crate::support::proposal(),
        unapproved,
        PatchError::ProposalAuthorityDenied,
    );

    let mut early = crate::support::context();
    early.authority.observed_at = 101;
    expect(
        crate::support::proposal(),
        early,
        PatchError::ProposalAuthorityDenied,
    );

    let mut expired = crate::support::context();
    expired.current_time = expired.authority.valid_until;
    expect(
        crate::support::proposal(),
        expired,
        PatchError::ProposalAuthorityDenied,
    );

    // A terminal-only proposal names no target family, so the empty authority list
    // itself must deny it.
    let mut unlisted = crate::support::context();
    unlisted.authority.allowed_families.clear();
    let mut terminal_only = crate::support::proposal();
    terminal_only.operations = vec![crate::support::terminal_operation(
        neural_stream_memory_ir_core::patch::OperationKind::Noop,
        None,
    )];
    expect(terminal_only, unlisted, PatchError::ProposalAuthorityDenied);

    let mut duplicated = crate::support::context();
    let repeated_family = duplicated.authority.allowed_families[0];
    duplicated.authority.allowed_families.push(repeated_family);
    expect(
        crate::support::proposal(),
        duplicated,
        PatchError::ProposalAuthorityDenied,
    );

    // A target family the authority never allowed is refused even when the
    // operation itself is well formed.
    let mut restricted = crate::support::context();
    restricted
        .authority
        .allowed_families
        .retain(|family| *family != crate::support::Family::TypedSkill);
    expect(
        crate::support::proposal(),
        restricted,
        PatchError::ProposalAuthorityDenied,
    );
}

// Every semantic operation binds admitted support; counterexamples and
// contradictions do not stand in for it. Only a no-op or an abstention may cite
// no support.
#[test]
fn semantic_operations_require_support() {
    use neural_stream_memory_ir_core::patch::{
        validate_proposal, OperationDraft, OperationKind, PatchError,
    };

    let validate = |operation: OperationDraft| {
        let mut draft = crate::support::proposal();
        draft.operations = vec![operation];
        validate_proposal(draft, &crate::support::context())
            .map(|plan| plan.candidate.operations[0].evidence.support.len())
    };
    let (terminal, semantic): (Vec<_>, Vec<_>) = crate::support::operations()
        .into_iter()
        .partition(|operation| {
            matches!(operation.kind, OperationKind::Noop | OperationKind::Abstain)
        });
    assert_eq!((terminal.len(), semantic.len()), (2, 7));
    for operation in semantic {
        let kind = operation.kind;
        let mut unsupported = operation.clone();
        unsupported.evidence.support.clear();
        assert_eq!(
            validate(unsupported),
            Err(PatchError::EvidenceNotAdmitted),
            "{kind:?}"
        );
        assert_eq!(validate(operation), Ok(1), "{kind:?}");
    }
    for operation in terminal {
        assert!(operation.evidence.support.is_empty());
        assert_eq!(validate(operation), Ok(0));
    }

    // The evidence size bound is reported before the missing support.
    let counterexamples: Vec<u8> = (100..=228).collect();
    let crowded = crate::support::new_operation(
        OperationKind::PreserveConflict,
        crate::support::Family::Conflict,
        51,
        crate::support::Effect::PreserveConflict,
        crate::support::evidence(&[], &counterexamples, &[]),
    );
    assert_eq!(
        validate(crowded),
        Err(PatchError::InvalidCount {
            field: "semantic-evidence"
        })
    );
}

// Evidence must be admitted, current, non-retracted, unique and free of model notes;
// dependencies must exist, be active, unique and bounded; conflicts must be preserved.
#[test]
fn semantic_evidence_and_dependencies_are_bounded() {
    use neural_stream_memory_ir_core::patch::{validate_proposal, EvidenceRole, PatchError};

    let expect = |draft: neural_stream_memory_ir_core::patch::ProposalDraft,
                  context: neural_stream_memory_ir_core::patch::ValidationContext,
                  expected: PatchError| {
        assert_eq!(validate_proposal(draft, &context), Err(expected));
    };

    let mut uncertain = crate::support::proposal();
    uncertain.operations[0].evidence.uncertainty_ppm = 1_000_001;
    expect(
        uncertain,
        crate::support::context(),
        PatchError::InvalidUncertainty,
    );

    let mut crowded = crate::support::proposal();
    crowded.operations[0].evidence.support = (1..=129_u8)
        .map(|byte| crate::support::reference(byte, EvidenceRole::Observation))
        .collect();
    expect(
        crowded,
        crate::support::context(),
        PatchError::InvalidCount {
            field: "semantic-evidence",
        },
    );

    let mut duplicated = crate::support::proposal();
    duplicated.operations[0].evidence.support = vec![
        crate::support::reference(40, EvidenceRole::Observation),
        crate::support::reference(40, EvidenceRole::Observation),
    ];
    expect(
        duplicated,
        crate::support::context(),
        PatchError::DuplicateEvidence,
    );

    let mut retired = crate::support::context();
    if let Some(fact) = retired
        .evidence
        .iter_mut()
        .find(|fact| fact.role == EvidenceRole::Observation)
    {
        fact.retracted = true;
    }
    expect(
        crate::support::proposal(),
        retired,
        PatchError::EvidenceNotAdmitted,
    );

    let mut unadmitted = crate::support::context();
    if let Some(fact) = unadmitted
        .evidence
        .iter_mut()
        .find(|fact| fact.role == EvidenceRole::Observation)
    {
        fact.admitted = false;
    }
    expect(
        crate::support::proposal(),
        unadmitted,
        PatchError::EvidenceNotAdmitted,
    );

    let mut expired = crate::support::context();
    expired.current_time = 110;
    expired.authority.valid_until = 200;
    expect(
        crate::support::proposal(),
        expired,
        PatchError::EvidenceNotAdmitted,
    );

    let mut missing_dependency = crate::support::proposal();
    missing_dependency.operations[0].dependencies = vec![crate::support::id(99)];
    expect(
        missing_dependency,
        crate::support::context(),
        PatchError::DependencyMismatch,
    );

    let mut inactive_dependency = crate::support::context();
    for artifact in &mut inactive_dependency.artifacts {
        artifact.active = false;
    }
    expect(
        crate::support::proposal(),
        inactive_dependency,
        PatchError::DependencyMismatch,
    );

    let mut duplicated_dependency = crate::support::proposal();
    duplicated_dependency.operations[0].dependencies =
        vec![crate::support::id(20), crate::support::id(20)];
    expect(
        duplicated_dependency,
        crate::support::context(),
        PatchError::DependencyMismatch,
    );

    // Distinct, active dependencies isolate the count bound from the duplicate and
    // missing checks.
    let mut crowded_context = crate::support::context();
    let dependency_bytes = (1..=255_u8)
        .filter(|byte| !matches!(*byte, 20 | 21 | 50..=58))
        .take(129)
        .collect::<Vec<_>>();
    crowded_context.artifacts.extend(
        dependency_bytes
            .iter()
            .map(|byte| crate::support::artifact(*byte, crate::support::Family::Episode)),
    );
    let mut at_limit = crate::support::proposal();
    at_limit.operations[0].dependencies = dependency_bytes[..128]
        .iter()
        .copied()
        .map(crate::support::id)
        .collect();
    assert!(validate_proposal(at_limit, &crowded_context).is_ok());
    let mut crowded_dependencies = crate::support::proposal();
    crowded_dependencies.operations[0].dependencies = dependency_bytes
        .iter()
        .copied()
        .map(crate::support::id)
        .collect();
    expect(
        crowded_dependencies,
        crowded_context,
        PatchError::DependencyMismatch,
    );
}

// Accepted maxima are inclusive for envelope counts, evidence score, and
// evidence cardinality; proposal authority may be observed at its current time.
#[test]
fn proposal_and_evidence_maxima_are_inclusive() {
    use neural_stream_memory_ir_core::patch::{validate_proposal, EvidenceRole, PatchError};

    // Thirty-two operations, each declaring its own new target.
    let mut envelope = crate::support::proposal();
    envelope.operations = (100..=131_u8)
        .map(|byte| {
            crate::support::new_operation(
                crate::support::Kind::Add,
                crate::support::Family::CandidateClaim,
                byte,
                crate::support::Effect::CreateCandidate,
                crate::support::evidence(&[40], &[], &[]),
            )
        })
        .collect();
    envelope.input_notes = (1..=128_u8).map(crate::support::id).collect();
    let context = crate::support::context();
    assert!(validate_proposal(envelope, &context).is_ok());

    let mut current_authority = crate::support::context();
    current_authority.authority.observed_at = current_authority.current_time;
    assert!(validate_proposal(crate::support::proposal(), &current_authority).is_ok());

    let mut operation = crate::support::proposal().operations.remove(0);
    operation.evidence.uncertainty_ppm = 1_000_000;
    let mut at_score_limit = crate::support::proposal();
    at_score_limit.operations[0] = operation.clone();
    assert!(validate_proposal(at_score_limit, &crate::support::context()).is_ok());

    // Identities 100 to 227 are disjoint from the fixture's evidence facts.
    let mut context = crate::support::context();
    context.evidence.extend(
        (100..=227_u8).map(|byte| crate::support::evidence_fact(byte, EvidenceRole::Observation)),
    );
    operation.evidence.support = (100..=227_u8)
        .map(|byte| crate::support::reference(byte, EvidenceRole::Observation))
        .collect();
    operation.evidence.counterexamples.clear();
    operation.evidence.contradictions.clear();
    let mut at_evidence_limit = crate::support::proposal();
    at_evidence_limit.operations[0] = operation.clone();
    assert!(validate_proposal(at_evidence_limit, &context).is_ok());

    operation
        .evidence
        .support
        .push(crate::support::reference(228, EvidenceRole::Observation));
    assert_eq!(
        validate_proposal(
            {
                let mut over_limit = crate::support::proposal();
                over_limit.operations[0] = operation;
                over_limit
            },
            &context
        ),
        Err(PatchError::InvalidCount {
            field: "semantic-evidence"
        })
    );
}

// Each absent proposal binding is rejected at its own named boundary.
#[test]
fn proposal_rejects_absent_model_compiler_policy_and_input_notes() {
    use neural_stream_memory_ir_core::patch::{
        validate_proposal, CompilerIdentity, ModelIdentity, PatchError,
    };

    let context = crate::support::context();
    let mut absent_model = crate::support::proposal();
    absent_model.model = ModelIdentity::from_content(crate::support::id(0));
    assert_eq!(
        validate_proposal(absent_model, &context),
        Err(PatchError::InvalidIdentity { field: "model" })
    );

    let mut absent_compiler = crate::support::proposal();
    absent_compiler.compiler = CompilerIdentity::from_content(crate::support::id(0));
    assert_eq!(
        validate_proposal(absent_compiler, &context),
        Err(PatchError::InvalidIdentity { field: "compiler" })
    );

    let mut absent_policy = crate::support::proposal();
    absent_policy.policy = crate::support::id(0);
    assert_eq!(
        validate_proposal(absent_policy, &context),
        Err(PatchError::InvalidIdentity { field: "policy" })
    );

    let mut absent_input_note = crate::support::proposal();
    absent_input_note.input_notes = vec![crate::support::id(0)];
    assert_eq!(
        validate_proposal(absent_input_note, &context),
        Err(PatchError::InvalidIdentity {
            field: "input-note"
        })
    );

    // The absent epoch is refused as a parent even when the context's current
    // epoch is the same absent epoch; any other shared epoch is admitted.
    let parent_at = |byte: u8| {
        let mut draft = crate::support::proposal();
        draft.parent_epoch = crate::support::epoch(byte);
        let mut current = crate::support::context();
        current.current_epoch = crate::support::epoch(byte);
        validate_proposal(draft, &current).map(|plan| plan.candidate.parent_epoch)
    };
    assert_eq!(
        parent_at(0),
        Err(PatchError::InvalidIdentity {
            field: "parent-epoch"
        })
    );
    assert_eq!(parent_at(11), Ok(crate::support::epoch(11)));

    // Absence is reported before the parent is compared with the current epoch.
    let mut absent_parent = crate::support::proposal();
    absent_parent.parent_epoch = crate::support::epoch(0);
    assert_eq!(
        validate_proposal(absent_parent, &context),
        Err(PatchError::InvalidIdentity {
            field: "parent-epoch"
        })
    );
}

// Proposal authority must identify the decision that grants its bounded scope.
#[test]
fn proposal_authority_rejects_absent_decision_identity() {
    use neural_stream_memory_ir_core::patch::{validate_proposal, PatchError};

    let mut context = crate::support::context();
    context.authority.decision_identity = crate::support::id(0);
    assert_eq!(
        validate_proposal(crate::support::proposal(), &context),
        Err(PatchError::InvalidIdentity {
            field: "proposal-authority"
        })
    );
}

// A dependency cannot use the absent digest even if the supplied inventory lists it.
#[test]
fn dependency_rejects_absent_identity_even_when_listed() {
    use neural_stream_memory_ir_core::patch::{validate_proposal, PatchError};

    let mut context = crate::support::context();
    context
        .artifacts
        .push(crate::support::artifact(0, crate::support::Family::Episode));
    let mut draft = crate::support::proposal();
    draft.operations[0].dependencies = vec![crate::support::id(0)];
    assert_eq!(
        validate_proposal(draft, &context),
        Err(PatchError::InvalidIdentity {
            field: "dependency"
        })
    );
}

// Abstention preserves contradictory evidence instead of collapsing the conflict.
#[test]
fn abstention_may_preserve_admitted_conflict_evidence() {
    use neural_stream_memory_ir_core::patch::{validate_proposal, AbstentionReason, OperationKind};

    let mut abstain = crate::support::terminal_operation(
        OperationKind::Abstain,
        Some(AbstentionReason::CounterexampleConflict),
    );
    abstain.evidence.counterexamples = vec![crate::support::reference(
        41,
        neural_stream_memory_ir_core::patch::EvidenceRole::Assertion,
    )];
    let mut draft = crate::support::proposal();
    draft.operations = vec![abstain];
    let plan = validate_proposal(draft, &crate::support::context())
        .expect("abstention preserves admitted conflict evidence");
    assert_eq!(plan.candidate.operations.len(), 1);
    assert_eq!(plan.candidate.operations[0].kind, OperationKind::Abstain);
    assert_eq!(
        plan.candidate.operations[0].abstention,
        Some(AbstentionReason::CounterexampleConflict)
    );
}

// A declared new artifact rejects the absent digest before collision or family checks.
#[test]
fn new_target_rejects_absent_identity() {
    use neural_stream_memory_ir_core::patch::{validate_proposal, PatchError};

    let mut draft = crate::support::proposal();
    draft.operations[0] = crate::support::new_operation(
        crate::support::Kind::Add,
        crate::support::Family::CandidateClaim,
        0,
        crate::support::Effect::CreateCandidate,
        crate::support::evidence(&[40], &[], &[]),
    );
    assert_eq!(
        validate_proposal(draft, &crate::support::context()),
        Err(PatchError::InvalidIdentity {
            field: "new-target"
        })
    );
}
