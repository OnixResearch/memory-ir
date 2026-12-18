type Kind = crate::support::Kind;
type Denial = neural_stream_memory_ir_core::coordinator::Denial;
type DecodeError = neural_stream_memory_ir_core::coordinator::DecodeError;

fn draft(name: &str, operation: u8) -> neural_stream_memory_ir_core::coordinator::ActionDraft {
    neural_stream_memory_ir_core::coordinator::ActionDraft {
        protocol: crate::support::id(1),
        operation_name: name.to_owned(),
        operation: crate::support::id(operation),
        subject: crate::support::id(30),
    }
}

#[test]
fn exactly_four_skill_operations_decode_and_commit_is_rejected() {
    let protocol = crate::support::protocol();
    let names: Vec<_> = neural_stream_memory_ir_core::coordinator::ACTION_KINDS
        .iter()
        .map(|kind| kind.operation_name())
        .collect();
    assert_eq!(
        names,
        [
            "inspect-belief",
            "propose-progress-update",
            "recall-experience",
            "propose-memory-note"
        ]
    );
    let decoded = neural_stream_memory_ir_core::coordinator::decode_action(
        &draft("recall-experience", 4),
        &protocol,
    );
    assert_eq!(
        decoded,
        Ok(crate::support::proposal(Kind::RecallExperience, 30))
    );
    let decode = |name: &str, operation: u8| {
        neural_stream_memory_ir_core::coordinator::decode_action(&draft(name, operation), &protocol)
    };
    assert_eq!(decode("commit", 4), Err(DecodeError::CommitRequested));
    assert_eq!(
        decode("memory-commit", 4),
        Err(DecodeError::CommitRequested)
    );
    assert_eq!(
        decode("delete-evidence", 4),
        Err(DecodeError::UnknownOperation)
    );
    assert_eq!(
        decode("recall-experience", 2),
        Err(DecodeError::OperationMismatch)
    );
    let mut foreign = draft("recall-experience", 4);
    foreign.protocol = crate::support::id(77);
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::decode_action(&foreign, &protocol),
        Err(DecodeError::ProtocolMismatch)
    );
    let mut ambiguous = protocol;
    ambiguous.operations.recall_experience = ambiguous.operations.inspect_belief;
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::decode_action(
            &draft("recall-experience", 2),
            &ambiguous
        ),
        Err(DecodeError::InvalidProtocol)
    );
}

#[test]
fn admitted_recall_charges_budget_without_repository_write() -> crate::support::TestResult {
    let request = crate::support::request()?;
    let plan = neural_stream_memory_ir_core::coordinator::admit_action(
        &request,
        &crate::support::proposal(Kind::RecallExperience, 30),
    )
    .map_err(|_denial| "recall must be admitted")?;
    assert_eq!(plan.charged_access_count, 3);
    assert_eq!(plan.remaining_access_count, 2);
    assert_eq!(plan.authority_decision, crate::support::id(6));
    assert!(!plan.is_repository_write);
    Ok(())
}

#[test]
fn valid_recall_without_remaining_budget_is_denied() -> crate::support::TestResult {
    let mut request = crate::support::request()?;
    request.remaining_access_count = 0;
    let recall = crate::support::proposal(Kind::RecallExperience, 30);
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::admit_action(&request, &recall),
        Err(Denial::OverBudget)
    );
    request.remaining_access_count = 2;
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::admit_action(&request, &recall),
        Err(Denial::OverBudget)
    );
    Ok(())
}

#[test]
fn unauthorized_malformed_stale_excessive_and_unavailable_are_denied() -> crate::support::TestResult
{
    let admit = neural_stream_memory_ir_core::coordinator::admit_action;
    let inspect = crate::support::proposal(Kind::InspectBelief, 10);
    let mut unauthorized = crate::support::request()?;
    unauthorized.authority.allowed = vec![Kind::RecallExperience];
    assert_eq!(admit(&unauthorized, &inspect), Err(Denial::Unauthorized));
    unauthorized.authority.allowed = vec![Kind::InspectBelief];
    unauthorized.current_time = 200;
    assert_eq!(admit(&unauthorized, &inspect), Err(Denial::Unauthorized));
    let mut malformed = inspect;
    malformed.protocol = crate::support::id(77);
    assert_eq!(
        admit(&crate::support::request()?, &malformed),
        Err(Denial::Malformed)
    );
    let mut stale = crate::support::request()?;
    stale.task.state_identity = crate::support::id(99);
    assert_eq!(admit(&stale, &inspect), Err(Denial::Stale));
    let mut repeated = crate::support::request()?;
    let entry = neural_stream_memory_ir_core::coordinator::HistoryEntry {
        proposal: inspect,
        is_admitted: true,
    };
    repeated.history = vec![entry, entry];
    assert_eq!(admit(&repeated, &inspect), Err(Denial::Excessive));
    let missing = crate::support::proposal(Kind::InspectBelief, 44);
    assert_eq!(
        admit(&crate::support::request()?, &missing),
        Err(Denial::Unavailable)
    );
    let note = crate::support::proposal(Kind::ProposeMemoryNote, 60);
    assert!(admit(&crate::support::request()?, &note).is_ok());
    Ok(())
}

// The policy runtime may only decide over a compiled, non-canonical, non-authority
// view: an authoritative view is the repository's own answer, not decision input.
#[test]
fn canonical_or_authority_bearing_views_are_stale() -> crate::support::TestResult {
    let admit = neural_stream_memory_ir_core::coordinator::admit_action;
    let inspect = crate::support::proposal(Kind::InspectBelief, 10);
    let mut canonical = crate::support::request()?;
    canonical.views.is_canonical = true;
    assert_eq!(admit(&canonical, &inspect), Err(Denial::Stale));
    let mut authoritative = crate::support::request()?;
    authoritative.views.has_authority = true;
    assert_eq!(admit(&authoritative, &inspect), Err(Denial::Stale));
    Ok(())
}

// Each action kind is charged its own declared access cost, never another kind's.
#[test]
fn each_action_kind_uses_its_declared_access_cost() {
    use neural_stream_memory_ir_core::coordinator::{AccessCosts, ActionKind};

    let costs = AccessCosts {
        inspect_belief_count: 1,
        progress_update_count: 2,
        recall_experience_count: 3,
        memory_note_count: 4,
    };
    assert_eq!(
        [
            ActionKind::InspectBelief,
            ActionKind::ProposeProgressUpdate,
            ActionKind::RecallExperience,
            ActionKind::ProposeMemoryNote,
        ]
        .map(|kind| costs.cost(kind)),
        [1, 2, 3, 4]
    );
}

// The absent digest never names an action subject: decoding refuses it before a
// proposal can exist, independently of the later admission form check.
#[test]
fn decoding_refuses_the_absent_subject() {
    use neural_stream_memory_ir_core::coordinator::{decode_action, DecodeError};

    let protocol = crate::support::protocol();
    let kind = neural_stream_memory_ir_core::coordinator::ActionKind::InspectBelief;
    let mut unnamed = draft(kind.operation_name(), 10);
    unnamed.operation = protocol.operations.operation(kind);
    unnamed.subject = crate::support::id(0);
    assert_eq!(
        decode_action(&unnamed, &protocol),
        Err(DecodeError::MissingSubject)
    );
    unnamed.subject = crate::support::id(30);
    assert!(decode_action(&unnamed, &protocol).is_ok());
}

// A protocol is valid only when its identity and all four operations are bound.
#[test]
fn protocol_validity_requires_bound_identities() {
    let bound = crate::support::protocol();
    assert!(neural_stream_memory_ir_core::coordinator::is_protocol_valid(&bound));
    let mut unnamed = bound;
    unnamed.identity = crate::support::id(0);
    assert!(!neural_stream_memory_ir_core::coordinator::is_protocol_valid(&unnamed));
    let mut missing_op = bound;
    missing_op.operations.inspect_belief = crate::support::id(0);
    assert!(!neural_stream_memory_ir_core::coordinator::is_protocol_valid(&missing_op));
}

// Each action may only target the view its kind binds: belief, progress,
// experience, or no view at all.
#[test]
fn each_action_targets_its_own_view() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::coordinator::{is_available, Proposal};

    let views = crate::support::request()?.views;
    let belief = views.belief[0].content_identity;
    let progress = views.progress[0].identity;
    let experience = views.experience[0].content_identity;
    let proposal = |kind, subject| Proposal {
        kind,
        subject,
        protocol: crate::support::id(1),
    };
    assert!(is_available(&views, &proposal(Kind::InspectBelief, belief)));
    assert!(!is_available(
        &views,
        &proposal(Kind::ProposeProgressUpdate, belief)
    ));
    assert!(!is_available(
        &views,
        &proposal(Kind::InspectBelief, progress)
    ));
    assert!(is_available(
        &views,
        &proposal(Kind::ProposeProgressUpdate, progress)
    ));
    assert!(is_available(
        &views,
        &proposal(Kind::RecallExperience, experience)
    ));
    assert!(!is_available(
        &views,
        &proposal(Kind::ProposeProgressUpdate, experience)
    ));
    assert!(is_available(
        &views,
        &proposal(Kind::ProposeMemoryNote, belief)
    ));
    assert!(!is_available(
        &views,
        &proposal(Kind::ProposeProgressUpdate, crate::support::id(90))
    ));
    assert!(!is_available(
        &views,
        &proposal(Kind::RecallExperience, crate::support::id(90))
    ));
    Ok(())
}

// Admission rejects closed tasks, absent form identities, invalid authority,
// and history at its configured limit before producing an action plan.
#[test]
fn admission_rejects_closed_missing_and_boundary_inputs() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::coordinator::{admit_action, HistoryEntry};

    let proposal = crate::support::proposal(Kind::ProposeMemoryNote, 60);
    let mut closed = crate::support::request()?;
    closed.task.is_open = false;
    assert_eq!(admit_action(&closed, &proposal), Err(Denial::Stale));

    let mut absent_protocol = crate::support::request()?;
    absent_protocol.protocol.identity = crate::support::id(0);
    let mut matching_absent_protocol = proposal;
    matching_absent_protocol.protocol = crate::support::id(0);
    assert_eq!(
        admit_action(&absent_protocol, &matching_absent_protocol),
        Err(Denial::Malformed)
    );
    let mut absent_policy = crate::support::request()?;
    absent_policy.policy.identity = crate::support::id(0);
    assert_eq!(
        admit_action(&absent_policy, &proposal),
        Err(Denial::Malformed)
    );
    let mut absent_task = crate::support::request()?;
    absent_task.task.task_identity = crate::support::id(0);
    assert_eq!(
        admit_action(&absent_task, &proposal),
        Err(Denial::Malformed)
    );
    let mut absent_subject = proposal;
    absent_subject.subject = crate::support::id(0);
    assert_eq!(
        admit_action(&crate::support::request()?, &absent_subject),
        Err(Denial::Malformed)
    );

    let mut absent_decision = crate::support::request()?;
    absent_decision.authority.decision_identity = crate::support::id(0);
    assert_eq!(
        admit_action(&absent_decision, &proposal),
        Err(Denial::Unauthorized)
    );
    let mut future_authority = crate::support::request()?;
    future_authority.authority.observed_at = future_authority.current_time + 1;
    assert_eq!(
        admit_action(&future_authority, &proposal),
        Err(Denial::Unauthorized)
    );
    let mut exact_expiry = crate::support::request()?;
    exact_expiry.authority.valid_until = exact_expiry.current_time;
    assert_eq!(
        admit_action(&exact_expiry, &proposal),
        Err(Denial::Unauthorized)
    );
    let mut observed_now = crate::support::request()?;
    observed_now.authority.observed_at = observed_now.current_time;
    assert!(admit_action(&observed_now, &proposal).is_ok());

    let mut full_history = crate::support::request()?;
    full_history.policy.max_history_items = 1;
    full_history.history.push(HistoryEntry {
        proposal: crate::support::proposal(Kind::InspectBelief, 10),
        is_admitted: true,
    });
    assert_eq!(
        admit_action(&full_history, &proposal),
        Err(Denial::Excessive)
    );
    Ok(())
}

// The absent digest names no session state: a task and views that agree on it
// are malformed, not current, and either one naming it alone is malformed too.
#[test]
fn the_absent_state_identity_is_malformed_even_when_task_and_views_agree(
) -> crate::support::TestResult {
    use neural_stream_memory_ir_core::coordinator::admit_action;

    let inspect = crate::support::proposal(Kind::InspectBelief, 10);
    let mut absent = crate::support::request()?;
    absent.task.state_identity = crate::support::id(0);
    absent.views.state_identity = crate::support::id(0);
    assert_eq!(admit_action(&absent, &inspect), Err(Denial::Malformed));
    let mut absent_task = crate::support::request()?;
    absent_task.task.state_identity = crate::support::id(0);
    assert_eq!(admit_action(&absent_task, &inspect), Err(Denial::Malformed));
    let mut absent_views = crate::support::request()?;
    absent_views.views.state_identity = crate::support::id(0);
    assert_eq!(
        admit_action(&absent_views, &inspect),
        Err(Denial::Malformed)
    );
    let plan = admit_action(&crate::support::request()?, &inspect)
        .map_err(|_denial| "the bound state must admit")?;
    assert_eq!(plan.proposal, inspect);
    Ok(())
}

// No remaining access budget denies every action kind, even one whose declared
// cost is zero; one remaining unit still admits it without charging anything.
#[test]
fn an_exhausted_budget_denies_actions_that_cost_nothing() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::coordinator::{admit_action, AccessCosts};

    let free = AccessCosts {
        inspect_belief_count: 0,
        progress_update_count: 0,
        recall_experience_count: 0,
        memory_note_count: 0,
    };
    let targets = [
        (Kind::InspectBelief, 10),
        (Kind::ProposeProgressUpdate, 20),
        (Kind::RecallExperience, 30),
        (Kind::ProposeMemoryNote, 60),
    ];
    for (kind, subject) in targets {
        let proposal = crate::support::proposal(kind, subject);
        let mut exhausted = crate::support::request()?;
        exhausted.policy.costs = free;
        exhausted.remaining_access_count = 0;
        assert_eq!(
            admit_action(&exhausted, &proposal),
            Err(Denial::OverBudget),
            "{kind:?}"
        );
        exhausted.remaining_access_count = 1;
        let plan = admit_action(&exhausted, &proposal)
            .map_err(|_denial| "a free action within budget must admit")?;
        assert_eq!(
            (plan.charged_access_count, plan.remaining_access_count),
            (0, 1)
        );
    }
    Ok(())
}

// Every projection keeps each view within MAX_VIEW_ITEMS entries: a hand-built
// view past that bound is malformed, while one at the bound is admitted.
// Identities start at 160 so that the fixture provenance, the identity plus
// 100, never wraps to the absent digest.
#[test]
fn hand_built_views_past_the_item_bound_are_malformed() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::coordinator::{admit_action, BeliefEntry, MAX_VIEW_ITEMS};

    let bytes = || (160_u8..).take(usize::from(MAX_VIEW_ITEMS) + 1);
    let base = crate::support::request()?;
    let template = base.views.belief[0].clone();
    let mut belief = base.clone();
    belief.views.belief = bytes()
        .map(|byte| BeliefEntry {
            content_identity: crate::support::id(byte),
            ..template.clone()
        })
        .collect();
    let mut progress = base.clone();
    progress.views.progress = bytes()
        .map(crate::support::progress)
        .collect::<Result<_, _>>()?;
    let mut experience = base.clone();
    experience.views.experience = bytes()
        .map(|byte| {
            crate::support::selected(
                byte,
                neural_stream_memory_ir_image_core::image::Use::Experience,
            )
        })
        .collect::<Result<_, _>>()?;
    let cases = [
        (belief, Kind::InspectBelief),
        (progress, Kind::ProposeProgressUpdate),
        (experience, Kind::RecallExperience),
    ];
    for (mut request, kind) in cases {
        let last = crate::support::proposal(kind, 224);
        assert_eq!(
            admit_action(&request, &last),
            Err(Denial::Malformed),
            "{kind:?}"
        );
        request.views.belief.truncate(usize::from(MAX_VIEW_ITEMS));
        request.views.progress.truncate(usize::from(MAX_VIEW_ITEMS));
        request
            .views
            .experience
            .truncate(usize::from(MAX_VIEW_ITEMS));
        let bounded = crate::support::proposal(kind, 223);
        let plan =
            admit_action(&request, &bounded).map_err(|_denial| "a view at its bound must admit")?;
        assert_eq!(plan.proposal, bounded);
    }
    Ok(())
}

// Every projection keeps provenance on each entry and names every entry,
// provenance item and exclusion; it files only Experience items under
// Experience and lists each Progress identity once. Hand-built views that
// break any of these are malformed.
#[test]
fn hand_built_views_without_the_projection_shape_are_malformed() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::coordinator::{
        admit_action, ExclusionReason, PolicyViews, ViewExclusion, ViewKind,
    };

    type Break = fn(&mut PolicyViews);
    let cases: [(&str, Break); 15] = [
        ("belief provenance empty", |views| {
            views.belief[0].provenance.clear()
        }),
        ("progress provenance empty", |views| {
            views.progress[0].provenance.clear()
        }),
        ("experience provenance empty", |views| {
            views.experience[0].provenance.clear()
        }),
        ("belief provenance absent", |views| {
            views.belief[0].provenance = vec![crate::support::id(0)]
        }),
        ("progress provenance absent", |views| {
            views.progress[0].provenance.push(crate::support::id(0))
        }),
        ("experience provenance absent", |views| {
            views.experience[1].provenance = vec![crate::support::id(0)]
        }),
        ("belief identity absent", |views| {
            views.belief[1].content_identity = crate::support::id(0)
        }),
        ("progress identity absent", |views| {
            views.progress[0].identity = crate::support::id(0)
        }),
        ("experience identity absent", |views| {
            views.experience[1].content_identity = crate::support::id(0)
        }),
        ("exclusion identity absent", |views| {
            views.exclusions.push(ViewExclusion {
                view: ViewKind::Belief,
                content_identity: crate::support::id(0),
                reason: ExclusionReason::Budget,
            })
        }),
        ("belief item under experience", |views| {
            views.experience[1].use_class = neural_stream_memory_ir_image_core::image::Use::Belief
        }),
        ("constraint item under experience", |views| {
            views.experience[1].use_class =
                neural_stream_memory_ir_image_core::image::Use::Constraint
        }),
        ("progress repeated", |views| {
            let copy = views.progress[0].clone();
            views.progress.push(copy);
        }),
        ("progress repeated with other facts", |views| {
            let mut copy = views.progress[0].clone();
            copy.complete = true;
            views.progress.push(copy);
        }),
        ("progress repeated after another item", |views| {
            let copy = views.progress[0].clone();
            let mut other = copy.clone();
            other.identity = crate::support::id(21);
            views.progress.push(other);
            views.progress.push(copy);
        }),
    ];
    let inspect = crate::support::proposal(Kind::InspectBelief, 10);
    for (name, break_shape) in cases {
        let mut request = crate::support::request()?;
        break_shape(&mut request.views);
        assert_eq!(
            admit_action(&request, &inspect),
            Err(Denial::Malformed),
            "{name}"
        );
    }
    let mut named = crate::support::request()?;
    named.views.exclusions.push(ViewExclusion {
        view: ViewKind::Belief,
        content_identity: crate::support::id(12),
        reason: ExclusionReason::Budget,
    });
    assert!(admit_action(&named, &inspect).is_ok());
    assert!(admit_action(&crate::support::request()?, &inspect).is_ok());
    Ok(())
}

// Two artifacts may share one content identity, so a projection can keep one
// copy and exclude the other: admission accepts that projection unchanged.
#[test]
fn a_projection_keeping_one_copy_of_a_shared_identity_is_admitted() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::coordinator::{admit_action, project_views, ViewBounds};

    let mut source = crate::support::source()?;
    let copy = source.image.belief[0].clone();
    source.image.belief.push(copy);
    let bounds = ViewBounds {
        belief_items: 2,
        ..crate::support::bounds()
    };
    let mut request = crate::support::request()?;
    request.views = project_views(&source, bounds).map_err(|_error| "views must project")?;
    let excluded: Vec<_> = request
        .views
        .exclusions
        .iter()
        .map(|item| item.content_identity)
        .collect();
    assert_eq!(excluded, [crate::support::id(10)]);
    let inspect = crate::support::proposal(Kind::InspectBelief, 10);
    let plan = admit_action(&request, &inspect).map_err(|_denial| "the projection must admit")?;
    assert_eq!(plan.proposal, inspect);
    Ok(())
}

// Every projection keeps each entry's provenance identities distinct, so a
// hand-built entry that repeats one, adjacent or not, is malformed in every
// view. The same identity may still back several entries.
#[test]
fn hand_built_views_repeating_provenance_are_malformed() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::coordinator::admit_action;

    let id = crate::support::id;
    let patterns = |own: u8, other: u8| {
        [
            vec![id(own), id(own)],
            vec![id(own), id(other), id(own)],
            vec![id(own), id(other), id(other)],
        ]
    };
    let inspect = crate::support::proposal(Kind::InspectBelief, 10);
    let update = crate::support::proposal(Kind::ProposeProgressUpdate, 20);
    let recall = crate::support::proposal(Kind::RecallExperience, 30);
    for provenance in patterns(110, 150) {
        let mut request = crate::support::request()?;
        request.views.belief[0].provenance = provenance;
        assert_eq!(admit_action(&request, &inspect), Err(Denial::Malformed));
    }
    for provenance in patterns(120, 160) {
        let mut request = crate::support::request()?;
        request.views.progress[0].provenance = provenance;
        assert_eq!(admit_action(&request, &update), Err(Denial::Malformed));
    }
    for provenance in patterns(130, 170) {
        let mut request = crate::support::request()?;
        request.views.experience[0].provenance = provenance;
        assert_eq!(admit_action(&request, &recall), Err(Denial::Malformed));
    }
    let mut distinct = crate::support::request()?;
    distinct.views.belief[0].provenance = vec![id(110), id(150)];
    distinct.views.belief[1].provenance = vec![id(111), id(150)];
    distinct.views.progress[0].provenance = vec![id(120), id(160)];
    distinct.views.experience[0].provenance = vec![id(130), id(170)];
    for proposal in [inspect, update, recall] {
        let plan = admit_action(&distinct, &proposal)
            .map_err(|_denial| "distinct provenance must admit")?;
        assert_eq!(plan.proposal, proposal);
    }
    Ok(())
}
