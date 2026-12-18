mod support;

#[test]
fn admission_dependencies_budgets_and_views_are_deterministic() -> support::TestResult {
    let request = support::request()?;
    let first = neural_stream_memory_ir_image_core::image::plan(request.clone(), support::policy())
        .map_err(|_| "image must plan")?;
    let second = neural_stream_memory_ir_image_core::image::plan(request, support::policy())
        .map_err(|_| "image replay must plan")?;
    let selected: Vec<_> = first
        .selected
        .iter()
        .map(|item| item.artifact_id.as_str())
        .collect();
    assert_eq!(first, second);
    assert_eq!(selected, vec!["dependency", "rule", "exact", "belief"]);
    assert_eq!(first.context_tokens, 400);
    assert_eq!(first.exclusions.len(), 7);
    assert_eq!(first.views.belief.len(), 2);
    assert_eq!(first.views.experience.len(), 2);
    assert_eq!(first.views.progress.len(), 1);
    assert_eq!(first.views.progress_excluded_items, 1);
    assert!(!first.views.canonical);
    assert!(!first.views.authority_source);
    assert!(first.ephemeral);
    assert!(!first.effect_authority);
    Ok(())
}

// The Progress view does not depend on the order of the session's items: the
// budget keeps the items with the lowest identities, in identity order.
#[test]
fn the_progress_view_keeps_the_lowest_identities_in_order() -> support::TestResult {
    use neural_stream_memory_ir_image_core::image::{plan, ProgressItem, Request};

    let viewed = |request: Request| -> Result<_, &'static str> {
        let image = plan(request, support::policy()).map_err(|_| "image must plan")?;
        let identities: Vec<_> = image
            .views
            .progress
            .iter()
            .map(|item| item.identity)
            .collect();
        Ok((identities, image.views.progress_excluded_items, image))
    };
    let (three, five) = (support::identity(3), support::identity(5));

    // The fixture lists 3 then 5; listed 5 then 3, the view is the same.
    for budget in [1, 2] {
        let mut forward = support::request()?;
        forward.budget.progress_items = budget;
        let mut reversed = forward.clone();
        reversed.task.progress.reverse();
        let (kept, excluded, forward_image) = viewed(forward)?;
        let expected = if budget == 1 {
            vec![three]
        } else {
            vec![three, five]
        };
        assert_eq!((kept, excluded), (expected.clone(), 2 - u32::from(budget)));
        let (kept, excluded, reversed_image) = viewed(reversed)?;
        assert_eq!((kept, excluded), (expected, 2 - u32::from(budget)));
        assert_eq!(reversed_image, forward_image);
    }

    // Three items listed 5, 9, 3 with a budget of two keep 3 and 5.
    let mut three_items = support::request()?;
    let template = three_items.task.progress[0].clone();
    three_items.task.progress = [5, 9, 3]
        .into_iter()
        .map(|byte| ProgressItem {
            identity: support::identity(byte),
            ..template.clone()
        })
        .collect();
    three_items.budget.progress_items = 2;
    let (kept, excluded, _image) = viewed(three_items)?;
    assert_eq!((kept, excluded), (vec![three, five], 1));
    Ok(())
}

// r[verify image_extraction.sensitivity.restricted_candidate]
#[test]
fn invalid_status_conflict_authority_time_and_exact_override_precede_ranking() -> support::TestResult
{
    let plan =
        neural_stream_memory_ir_image_core::image::plan(support::request()?, support::policy())
            .map_err(|_| "image must plan")?;
    let reasons: Vec<_> = plan
        .exclusions
        .iter()
        .map(|item| (item.artifact_id.as_str(), item.reason))
        .collect();
    assert!(reasons.contains(&(
        "retracted",
        neural_stream_memory_ir_image_core::image::ExclusionReason::Status
    )));
    assert!(reasons.contains(&(
        "unresolved",
        neural_stream_memory_ir_image_core::image::ExclusionReason::Conflict
    )));
    assert!(reasons.contains(&(
        "unauthorized",
        neural_stream_memory_ir_image_core::image::ExclusionReason::Authority
    )));
    assert!(reasons.contains(&(
        "expired",
        neural_stream_memory_ir_image_core::image::ExclusionReason::Time
    )));
    assert!(reasons.contains(&(
        "restricted",
        neural_stream_memory_ir_image_core::image::ExclusionReason::Sensitivity
    )));
    assert!(reasons.contains(&(
        "parametric",
        neural_stream_memory_ir_image_core::image::ExclusionReason::ExactOverride
    )));
    assert!(reasons.contains(&(
        "low",
        neural_stream_memory_ir_image_core::image::ExclusionReason::Relevance
    )));
    Ok(())
}

#[test]
fn equal_rank_uses_content_identity_and_missing_dependency_is_explicit() -> support::TestResult {
    let mut request = support::request()?;
    let mut first = support::candidate(
        "tie-high-content",
        80,
        neural_stream_memory_ir_image_core::image::Use::Belief,
        500,
    )?;
    let second = support::candidate(
        "tie-low-content",
        70,
        neural_stream_memory_ir_image_core::image::Use::Belief,
        500,
    )?;
    first.dependencies.push(
        neural_stream_memory_ir_contracts_core::ArtifactId::parse("missing")
            .map_err(|_| "dependency id must validate")?,
    );
    request.candidates = vec![first, second];
    request.budget.artifact_items = 1;
    request.budget.context_tokens = 100;
    request.budget.belief_items = 1;
    request.budget.experience_items = 1;
    let plan = neural_stream_memory_ir_image_core::image::plan(request, support::policy())
        .map_err(|_| "bounded image must plan")?;
    assert_eq!(plan.selected.len(), 1);
    assert_eq!(plan.selected[0].artifact_id.as_str(), "tie-low-content");
    assert!(plan.exclusions.iter().any(|item| {
        item.artifact_id.as_str() == "tie-high-content"
            && item.reason
                == neural_stream_memory_ir_image_core::image::ExclusionReason::UnmetDependency
    }));
    Ok(())
}

#[test]
fn cyclic_dependencies_exclude_both_candidates() -> support::TestResult {
    let mut request = support::request()?;
    let mut first = support::candidate(
        "cycle-a",
        60,
        neural_stream_memory_ir_image_core::image::Use::Experience,
        900_000,
    )?;
    let mut second = support::candidate(
        "cycle-b",
        61,
        neural_stream_memory_ir_image_core::image::Use::Experience,
        900_000,
    )?;
    first.dependencies.push(second.artifact_id.clone());
    second.dependencies.push(first.artifact_id.clone());
    request.candidates = vec![first, second];
    let plan = neural_stream_memory_ir_image_core::image::plan(request, support::policy())
        .map_err(|_| "bounded image must plan")?;
    assert!(plan.selected.is_empty());
    let exclusions: Vec<_> = plan
        .exclusions
        .iter()
        .map(|item| (item.artifact_id.as_str(), item.reason))
        .collect();
    assert_eq!(
        exclusions,
        vec![
            (
                "cycle-a",
                neural_stream_memory_ir_image_core::image::ExclusionReason::UnmetDependency
            ),
            (
                "cycle-b",
                neural_stream_memory_ir_image_core::image::ExclusionReason::UnmetDependency
            ),
        ]
    );
    Ok(())
}

#[test]
fn missing_time_and_malformed_provenance_fail_closed() -> support::TestResult {
    let mut missing_time = support::request()?;
    missing_time.current_time = None;
    let mut missing_provenance = support::request()?;
    missing_provenance.candidates[0].provenance.clear();
    let mut duplicate_candidate_provenance = support::request()?;
    let repeated = duplicate_candidate_provenance.candidates[0].provenance[0];
    duplicate_candidate_provenance.candidates[0]
        .provenance
        .push(repeated);
    let mut duplicate_progress_provenance = support::request()?;
    let repeated_progress = duplicate_progress_provenance.task.progress[0].provenance[0];
    duplicate_progress_provenance.task.progress[0]
        .provenance
        .push(repeated_progress);
    assert_eq!(
        neural_stream_memory_ir_image_core::image::plan(missing_time, support::policy()),
        Err(neural_stream_memory_ir_image_core::image::Error::MissingCurrentTime)
    );
    assert_eq!(
        neural_stream_memory_ir_image_core::image::plan(missing_provenance, support::policy()),
        Err(neural_stream_memory_ir_image_core::image::Error::MissingProvenance)
    );
    assert_eq!(
        neural_stream_memory_ir_image_core::image::plan(
            duplicate_candidate_provenance,
            support::policy()
        ),
        Err(neural_stream_memory_ir_image_core::image::Error::InvalidInput)
    );
    assert_eq!(
        neural_stream_memory_ir_image_core::image::plan(
            duplicate_progress_provenance,
            support::policy()
        ),
        Err(neural_stream_memory_ir_image_core::image::Error::InvalidInput)
    );
    Ok(())
}

// Declared input bounds are inclusive at their maximum and reject one more.
#[test]
fn declared_input_limits_are_inclusive_and_exclusive_by_one() -> support::TestResult {
    let policy = support::policy();
    let build = |count: usize,
                 dependencies: usize,
                 provenance: usize|
     -> Result<neural_stream_memory_ir_image_core::image::Request, &'static str> {
        let mut candidates = Vec::with_capacity(count);
        for index in 0..count {
            let byte = u8::try_from(index + 1).map_err(|_error| "candidate index")?;
            let mut candidate = support::candidate(
                &format!("c{index}"),
                byte,
                neural_stream_memory_ir_image_core::image::Use::Experience,
                900_000,
            )?;
            candidate.content_identity = support::identity(byte);
            candidate.dependencies = (0..dependencies)
                .map(|offset| {
                    neural_stream_memory_ir_contracts_core::ArtifactId::parse(format!(
                        "c{}",
                        (index + offset + 1) % count
                    ))
                    .map_err(|_error| "dependency identity")
                })
                .collect::<Result<Vec<_>, _>>()?;
            candidate.provenance = (0..provenance)
                .map(|offset| {
                    u8::try_from(200 + offset)
                        .map(support::identity)
                        .map_err(|_error| "provenance")
                })
                .collect::<Result<Vec<_>, _>>()?;
            candidates.push(candidate);
        }
        let mut request = support::request()?;
        request.candidates = candidates;
        Ok(request)
    };

    assert_eq!(policy.max_candidates, 32);
    assert_eq!(policy.max_dependencies, 8);
    assert_eq!(policy.max_provenance, 8);

    let accepted = build(32, 8, 8)?;
    neural_stream_memory_ir_image_core::image::plan(accepted, policy)
        .map_err(|_error| "inputs at the declared maximum must plan")?;

    assert_eq!(
        neural_stream_memory_ir_image_core::image::plan(build(33, 1, 1)?, policy),
        Err(neural_stream_memory_ir_image_core::image::Error::InvalidBounds)
    );
    assert_eq!(
        neural_stream_memory_ir_image_core::image::plan(build(10, 9, 1)?, policy),
        Err(neural_stream_memory_ir_image_core::image::Error::InvalidInput)
    );
    assert_eq!(
        neural_stream_memory_ir_image_core::image::plan(build(2, 1, 9)?, policy),
        Err(neural_stream_memory_ir_image_core::image::Error::InvalidInput)
    );
    Ok(())
}

// Each declared budget is a hard bound on the plan: shrinking one by one item
// excludes the next candidate it cannot fit, with the budget reason recorded.
#[test]
fn each_declared_budget_bound_excludes_the_next_candidate() -> support::TestResult {
    use neural_stream_memory_ir_image_core::image::{plan, ExclusionReason};

    let mut cases = Vec::new();
    let mut belief = support::request()?;
    belief.budget.belief_items = 1;
    cases.push((belief, "belief"));
    let mut experience = support::request()?;
    experience.budget.experience_items = 1;
    cases.push((experience, "rule"));
    let mut artifacts = support::request()?;
    artifacts.budget.artifact_items = 3;
    cases.push((artifacts, "belief"));
    let mut tokens = support::request()?;
    tokens.budget.context_tokens = 300;
    cases.push((tokens, "belief"));

    for (request, excluded) in cases {
        let plan = plan(request, support::policy()).map_err(|_| "image must plan")?;
        let selected: Vec<_> = plan
            .selected
            .iter()
            .map(|item| item.artifact_id.as_str())
            .collect();
        assert_eq!(selected.len(), 3);
        assert!(!selected.contains(&excluded));
        assert!(plan.exclusions.iter().any(|item| {
            item.artifact_id.as_str() == excluded && item.reason == ExclusionReason::Budget
        }));
    }
    Ok(())
}

// A candidate excluded by admission cannot enter the page as another record's
// dependency; the dependent root then has an unmet dependency.
#[test]
fn an_excluded_dependency_excludes_its_root() -> support::TestResult {
    use neural_stream_memory_ir_contracts_core::Sensitivity;
    use neural_stream_memory_ir_image_core::image::{plan, ExclusionReason};

    let mut request = support::request()?;
    let mut child = support::candidate(
        "restricted-child",
        90,
        neural_stream_memory_ir_image_core::image::Use::Belief,
        900,
    )?;
    child.sensitivity = Sensitivity::Restricted;
    let mut root = support::candidate(
        "root",
        91,
        neural_stream_memory_ir_image_core::image::Use::Belief,
        800,
    )?;
    root.dependencies = vec![child.artifact_id.clone()];
    request.candidates = vec![root, child];
    let plan = plan(request, support::policy()).map_err(|_| "image must plan")?;
    assert!(plan.selected.is_empty());
    let reason = |name: &str| {
        plan.exclusions
            .iter()
            .find(|item| item.artifact_id.as_str() == name)
            .map(|item| item.reason)
    };
    assert_eq!(
        reason("restricted-child"),
        Some(ExclusionReason::Sensitivity)
    );
    assert_eq!(reason("root"), Some(ExclusionReason::UnmetDependency));
    Ok(())
}

// Equal relevance is ordered by content identity, then by artifact identity, so
// the page does not depend on the adapter's input order.
#[test]
fn equal_relevance_orders_by_content_then_artifact_identity() -> support::TestResult {
    use neural_stream_memory_ir_image_core::image::{plan, Use};

    let mut request = support::request()?;
    request.candidates = vec![
        support::candidate("alpha", 90, Use::Belief, 500)?,
        support::candidate("zeta", 80, Use::Belief, 500)?,
    ];
    request.budget.artifact_items = 1;
    request.budget.context_tokens = 100;
    request.budget.belief_items = 1;
    request.budget.experience_items = 1;
    let page = plan(request, support::policy()).map_err(|_| "image must plan")?;
    assert_eq!(page.selected.len(), 1);
    assert_eq!(page.selected[0].artifact_id.as_str(), "zeta");

    let mut same_content = support::request()?;
    same_content.candidates = vec![
        support::candidate("z-artifact", 85, Use::Belief, 600)?,
        support::candidate("a-artifact", 85, Use::Belief, 600)?,
    ];
    same_content.budget.artifact_items = 1;
    same_content.budget.context_tokens = 100;
    same_content.budget.belief_items = 1;
    same_content.budget.experience_items = 1;
    let page = plan(same_content, support::policy()).map_err(|_| "image must plan")?;
    assert_eq!(page.selected.len(), 1);
    assert_eq!(page.selected[0].artifact_id.as_str(), "a-artifact");
    Ok(())
}

// Progress facts must be bound and sourced, and a candidate may not depend on
// itself.
#[test]
fn unbound_progress_and_self_dependencies_are_refused() -> support::TestResult {
    use neural_stream_memory_ir_image_core::image::{plan, Error};

    let mut unsourced = support::request()?;
    unsourced.task.progress[0].provenance.clear();
    assert_eq!(
        plan(unsourced, support::policy()).err(),
        Some(Error::InvalidInput)
    );

    let mut unnamed = support::request()?;
    unnamed.task.progress[0].identity = support::identity(0);
    assert_eq!(
        plan(unnamed, support::policy()).err(),
        Some(Error::InvalidInput)
    );

    let mut duplicated = support::request()?;
    let source = duplicated.task.progress[0].provenance[0];
    duplicated.task.progress[0].provenance.push(source);
    assert_eq!(
        plan(duplicated, support::policy()).err(),
        Some(Error::InvalidInput)
    );

    let mut cyclic = support::request()?;
    let own = cyclic.candidates[0].artifact_id.clone();
    cyclic.candidates[0].dependencies.push(own);
    assert_eq!(
        plan(cyclic, support::policy()).err(),
        Some(Error::InvalidInput)
    );
    Ok(())
}

// Only an active, authorized, in-scope, current constraint overrides a
// parametric belief; an ineligible constraint must not suppress it.
#[test]
fn an_ineligible_constraint_does_not_override_parametric_memory() -> support::TestResult {
    use neural_stream_memory_ir_contracts_core::Sensitivity;
    use neural_stream_memory_ir_image_core::image::plan;

    let other_scope = support::text("other-scope")?;
    for variant in 0..4 {
        let mut request = support::request()?;
        let exact = request
            .candidates
            .iter_mut()
            .find(|candidate| candidate.artifact_id.as_str() == "exact")
            .ok_or("fixture must carry an exact constraint")?;
        match variant {
            0 => exact.use_authorized = false,
            1 => exact.sensitivity = Sensitivity::Restricted,
            2 => exact.valid_time.until = Some(1),
            _ => exact.scope = other_scope.clone(),
        }
        let page = plan(request, support::policy()).map_err(|_| "image must plan")?;
        let selected: Vec<_> = page
            .selected
            .iter()
            .map(|item| item.artifact_id.as_str())
            .collect();
        assert!(
            selected.contains(&"parametric"),
            "an ineligible constraint must not suppress parametric memory: {selected:?}"
        );
        assert!(!page
            .exclusions
            .iter()
            .any(|item| item.artifact_id.as_str() == "parametric"
                && item.reason
                    == neural_stream_memory_ir_image_core::image::ExclusionReason::ExactOverride));
    }
    Ok(())
}

// Candidate facts must be unique, bound and in range before any selection.
#[test]
fn malformed_candidate_facts_are_refused() -> support::TestResult {
    use neural_stream_memory_ir_image_core::image::{plan, Error};

    for variant in 0..4 {
        let mut request = support::request()?;
        match variant {
            0 => request.candidates.push(request.candidates[0].clone()),
            1 => request.candidates[0].topic_identity = support::identity(0),
            2 => request.candidates[0].context_tokens = 0,
            _ => request.candidates[0].relevance_ppm = 1_000_001,
        }
        assert_eq!(
            plan(request, support::policy()).err(),
            Some(Error::InvalidInput)
        );
    }
    Ok(())
}

// Policy identity, authority binding and declared bounds are all required before
// a request may plan.
#[test]
fn policy_authority_and_budget_mismatches_are_refused() -> support::TestResult {
    use neural_stream_memory_ir_image_core::image::{plan, Error};

    let mut foreign_policy = support::request()?;
    foreign_policy.policy_identity = support::identity(99);
    assert_eq!(
        plan(foreign_policy, support::policy()).err(),
        Some(Error::PolicyIdentityMismatch)
    );

    let mut wrong_principal = support::request()?;
    wrong_principal.authority.principal_identity = support::identity(99);
    assert_eq!(
        plan(wrong_principal, support::policy()).err(),
        Some(Error::AuthorityDenied)
    );

    let mut expired = support::request()?;
    expired.current_time = Some(200);
    assert_eq!(
        plan(expired, support::policy()).err(),
        Some(Error::AuthorityDenied)
    );

    let mut foreign_scope = support::request()?;
    foreign_scope.task.scope = support::text("other-task")?;
    assert_eq!(
        plan(foreign_scope, support::policy()).err(),
        Some(Error::AuthorityDenied)
    );

    let mut cannot_link = support::request()?;
    cannot_link.authority.can_link = false;
    assert_eq!(
        plan(cannot_link, support::policy()).err(),
        Some(Error::AuthorityDenied)
    );

    let mut unscoped = support::request()?;
    unscoped.authority.allowed_scopes.clear();
    assert_eq!(
        plan(unscoped, support::policy()).err(),
        Some(Error::AuthorityDenied)
    );

    // The authority scope set is bounded by the policy and may not repeat a scope;
    // the task scope being present does not rescue either violation.
    let scopes = |extra: &[&str]| -> Result<_, &'static str> {
        let mut request = support::request()?;
        for name in extra {
            request.authority.allowed_scopes.push(support::text(name)?);
        }
        Ok(request)
    };
    assert_eq!(support::policy().max_authority_scopes, 4);
    let widest = scopes(&["scope-a", "scope-b", "scope-c"])?;
    assert_eq!(widest.authority.allowed_scopes.len(), 4);
    assert!(plan(widest, support::policy()).is_ok());
    assert_eq!(
        plan(
            scopes(&["scope-a", "scope-b", "scope-c", "scope-d"])?,
            support::policy()
        )
        .err(),
        Some(Error::AuthorityDenied)
    );
    assert_eq!(
        plan(scopes(&["task:image"])?, support::policy()).err(),
        Some(Error::AuthorityDenied)
    );

    let mut no_artifacts = support::request()?;
    no_artifacts.budget.artifact_items = 0;
    assert_eq!(
        plan(no_artifacts, support::policy()).err(),
        Some(Error::InvalidBounds)
    );

    let mut loose_policy = support::policy();
    loose_policy.minimum_relevance_ppm = 1_000_001;
    assert_eq!(
        plan(support::request()?, loose_policy).err(),
        Some(Error::InvalidBounds)
    );
    Ok(())
}

// Image policy and budget declarations reject absent identities and zero capacities.
#[test]
fn policy_and_budget_guards_are_fail_closed() -> support::TestResult {
    use neural_stream_memory_ir_image_core::image::{plan, Error};

    for variant in 0..7 {
        let mut request = support::request()?;
        let mut policy = support::policy();
        match variant {
            0 => {
                policy.identity = support::identity(0);
                request.policy_identity = policy.identity;
            }
            1 => policy.ordering_identity = support::identity(0),
            2 => {
                policy.max_candidates = 0;
                request.candidates.clear();
            }
            3 => policy.max_authority_scopes = 0,
            4 => policy.max_dependencies = 0,
            5 => policy.max_provenance = 0,
            _ => policy.minimum_relevance_ppm = 1_000_000,
        }
        if variant == 6 {
            assert!(plan(request, policy).is_ok());
        } else {
            assert_eq!(plan(request, policy).err(), Some(Error::InvalidBounds));
        }
    }

    for variant in 0..4 {
        let mut request = support::request()?;
        match variant {
            0 => request.budget.context_tokens = 0,
            1 => request.budget.belief_items = 0,
            2 => request.budget.experience_items = 0,
            _ => request.budget.progress_items = 0,
        }
        assert_eq!(
            plan(request, support::policy()).err(),
            Some(Error::InvalidBounds)
        );
    }
    Ok(())
}

// Authority decisions reject missing task identities and cannot come from the future.
#[test]
fn absent_task_identities_and_future_authority_are_refused() -> support::TestResult {
    use neural_stream_memory_ir_image_core::image::{plan, Error};

    for variant in 0..3 {
        let mut request = support::request()?;
        match variant {
            0 => request.task.task_identity = support::identity(0),
            1 => request.task.state_identity = support::identity(0),
            _ => request.authority.observed_at = request.current_time.unwrap_or(100) + 1,
        }
        assert_eq!(
            plan(request, support::policy()).err(),
            Some(Error::AuthorityDenied)
        );
    }

    let mut at_decision_time = support::request()?;
    at_decision_time.authority.observed_at = at_decision_time.current_time.unwrap_or(100);
    assert!(plan(at_decision_time, support::policy()).is_ok());
    Ok(())
}

// Candidate content identities must be present independently of topic identities.
#[test]
fn zero_candidate_content_identity_is_refused() -> support::TestResult {
    use neural_stream_memory_ir_image_core::image::{plan, Error};

    let mut request = support::request()?;
    request.candidates[0].content_identity = support::identity(0);
    assert_eq!(
        plan(request, support::policy()).err(),
        Some(Error::InvalidInput)
    );
    Ok(())
}

// Candidate and progress links must be unique, sourced, and bounded inclusively.
#[test]
fn candidate_and_progress_link_guards_are_pinned() -> support::TestResult {
    use neural_stream_memory_ir_image_core::image::{plan, Error};

    let mut duplicate_dependency = support::request()?;
    let dependency = neural_stream_memory_ir_contracts_core::ArtifactId::parse("outside")
        .map_err(|_| "dependency id must validate")?;
    duplicate_dependency.candidates[0].dependencies = vec![dependency.clone(), dependency];
    assert_eq!(
        plan(duplicate_dependency, support::policy()).err(),
        Some(Error::InvalidInput)
    );

    for variant in 0..2 {
        let mut request = support::request()?;
        if variant == 0 {
            request.candidates[0].provenance[0] = support::identity(0);
        } else {
            let source = request.candidates[0].provenance[0];
            request.candidates[0].provenance.push(source);
        }
        assert_eq!(
            plan(request, support::policy()).err(),
            Some(Error::InvalidInput)
        );
    }

    let mut duplicate_progress_identity = support::request()?;
    let first_identity = duplicate_progress_identity.task.progress[0].identity;
    duplicate_progress_identity.task.progress[1].identity = first_identity;
    assert_eq!(
        plan(duplicate_progress_identity, support::policy()).err(),
        Some(Error::InvalidInput)
    );

    for variant in 0..2 {
        let mut request = support::request()?;
        if variant == 0 {
            request.task.progress[0].provenance[0] = support::identity(0);
        } else {
            let source = request.task.progress[0].provenance[0];
            request.task.progress[0].provenance.push(source);
        }
        assert_eq!(
            plan(request, support::policy()).err(),
            Some(Error::InvalidInput)
        );
    }

    let request = support::request()?;
    let mut exact_maximum = support::policy();
    exact_maximum.max_provenance = 1;
    assert!(plan(request.clone(), exact_maximum).is_ok());
    let mut crowded = request;
    crowded.task.progress[0]
        .provenance
        .push(support::identity(240));
    assert_eq!(
        plan(crowded, exact_maximum).err(),
        Some(neural_stream_memory_ir_image_core::image::Error::InvalidInput)
    );
    Ok(())
}

// Validity is half-open and the relevance floor is inclusive.
#[test]
fn validity_bounds_and_relevance_floor_are_inclusive_and_exclusive() -> support::TestResult {
    use neural_stream_memory_ir_image_core::image::{plan, ExclusionReason, Use};

    let make = |from: i64, until: i64, relevance: u32| -> support::TestResult {
        let mut request = support::request()?;
        let mut candidate = support::candidate("edge", 95, Use::Belief, relevance)?;
        candidate.valid_time.from = Some(from);
        candidate.valid_time.until = Some(until);
        request.candidates = vec![candidate];
        let page = plan(request, support::policy()).map_err(|_| "image must plan")?;
        let selected = page
            .selected
            .iter()
            .any(|item| item.artifact_id.as_str() == "edge");
        assert!(selected, "the edge candidate must be admitted");
        assert!(page.exclusions.is_empty());
        Ok(())
    };

    // Valid exactly at the start: admitted. Expired exactly at the end: excluded.
    make(110, 250, 500)?;
    let mut boundary = support::request()?;
    let mut candidate = support::candidate("edge", 95, Use::Belief, 500)?;
    candidate.valid_time.from = Some(50);
    candidate.valid_time.until = Some(110);
    boundary.candidates = vec![candidate];
    let page = plan(boundary, support::policy()).map_err(|_| "image must plan")?;
    assert!(page.selected.is_empty());
    assert!(page
        .exclusions
        .iter()
        .any(|item| item.reason == ExclusionReason::Time));

    // Relevance exactly at the floor: admitted.
    make(50, 250, support::policy().minimum_relevance_ppm)?;
    Ok(())
}

// Candidates before their start instant are excluded; the exact start is inclusive.
#[test]
fn candidate_validity_start_is_inclusive_and_future_starts_are_excluded() -> support::TestResult {
    use neural_stream_memory_ir_image_core::image::{plan, ExclusionReason, Use};

    for (start, selected) in [(109, true), (110, true), (111, false)] {
        let mut request = support::request()?;
        let mut candidate = support::candidate("start-edge", 95, Use::Belief, 500)?;
        candidate.valid_time.from = Some(start);
        candidate.valid_time.until = Some(250);
        request.candidates = vec![candidate];
        let page = plan(request, support::policy()).map_err(|_| "image must plan")?;
        assert_eq!(
            page.selected
                .iter()
                .any(|item| item.artifact_id.as_str() == "start-edge"),
            selected
        );
        if selected {
            assert!(page.exclusions.is_empty());
        } else {
            assert_eq!(page.exclusions.len(), 1);
            assert_eq!(page.exclusions[0].reason, ExclusionReason::Time);
        }
    }
    Ok(())
}

// Equal relevance and equal content identity fall back to artifact identity, so
// the selected order is deterministic rather than input order.
#[test]
fn equal_relevance_and_content_order_by_artifact_identity() -> support::TestResult {
    let mut request = support::request()?;
    let mut later = support::candidate(
        "b-later",
        60,
        neural_stream_memory_ir_image_core::image::Use::Belief,
        500,
    )?;
    let mut earlier = support::candidate(
        "a-earlier",
        60,
        neural_stream_memory_ir_image_core::image::Use::Belief,
        500,
    )?;
    later.family = neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode;
    earlier.family = later.family;
    request.candidates = vec![later, earlier];
    request.budget.artifact_items = 2;
    request.budget.context_tokens = 200;
    request.budget.belief_items = 2;
    request.budget.experience_items = 1;
    let plan = match neural_stream_memory_ir_image_core::image::plan(request, support::policy()) {
        Ok(plan) => plan,
        Err(error) => panic!("tie image must plan: {error:?}"),
    };
    let order: Vec<&str> = plan
        .selected
        .iter()
        .map(|item| item.artifact_id.as_str())
        .collect();
    assert_eq!(order, ["a-earlier", "b-later"]);

    let mut by_content = support::request()?;
    let mut high = support::candidate(
        "a-late",
        62,
        neural_stream_memory_ir_image_core::image::Use::Belief,
        500,
    )?;
    let mut low = support::candidate(
        "z-early",
        61,
        neural_stream_memory_ir_image_core::image::Use::Belief,
        500,
    )?;
    high.family = neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode;
    low.family = high.family;
    by_content.candidates = vec![high, low];
    by_content.budget.artifact_items = 2;
    by_content.budget.context_tokens = 200;
    by_content.budget.belief_items = 2;
    by_content.budget.experience_items = 1;
    let plan = match neural_stream_memory_ir_image_core::image::plan(by_content, support::policy())
    {
        Ok(plan) => plan,
        Err(error) => panic!("content tie must plan: {error:?}"),
    };
    let order: Vec<&str> = plan
        .selected
        .iter()
        .map(|item| item.artifact_id.as_str())
        .collect();
    assert_eq!(order, ["z-early", "a-late"]);
    Ok(())
}

// A policy that declines view derivation returns empty views and counts every
// progress item as excluded, even when candidates were selected.
#[test]
fn declined_view_derivation_returns_empty_views_and_excluded_progress() -> support::TestResult {
    let request = support::request()?;
    let progress_items = request.task.progress.len();
    let mut policy = support::policy();
    policy.derive_views = false;
    let plan = neural_stream_memory_ir_image_core::image::plan(request, policy)
        .map_err(|_| "viewless image must plan")?;
    assert!(!plan.selected.is_empty());
    assert!(plan.views.belief.is_empty());
    assert!(plan.views.progress.is_empty());
    assert!(plan.views.experience.is_empty());
    assert_eq!(
        plan.views.progress_excluded_items,
        u32::try_from(progress_items).map_err(|_| "progress count")?
    );
    assert!(!plan.views.canonical);
    assert!(!plan.views.authority_source);
    Ok(())
}

// A candidate bound to another task scope is excluded for scope, not selected.
#[test]
fn a_foreign_scope_candidate_is_excluded_before_selection() -> support::TestResult {
    let mut request = support::request()?;
    let mut foreign = support::candidate(
        "foreign-scope",
        61,
        neural_stream_memory_ir_image_core::image::Use::Belief,
        900,
    )?;
    foreign.scope = support::text("task:other")?;
    request.candidates = vec![foreign];
    let plan = neural_stream_memory_ir_image_core::image::plan(request, support::policy())
        .map_err(|_| "scope image must plan")?;
    assert!(plan.selected.is_empty());
    assert_eq!(plan.exclusions.len(), 1);
    assert_eq!(
        plan.exclusions[0].reason,
        neural_stream_memory_ir_image_core::image::ExclusionReason::Scope
    );
    Ok(())
}

// The request principal and the authority decision identity must both be present;
// an all-zero pair cannot bind as "the same principal".
#[test]
fn absent_principal_and_decision_identities_are_refused() -> support::TestResult {
    use neural_stream_memory_ir_image_core::image::{plan, Error};

    let mut no_principal = support::request()?;
    no_principal.principal_identity = support::identity(0);
    no_principal.authority.principal_identity = support::identity(0);
    assert_eq!(
        plan(no_principal, support::policy()).err(),
        Some(Error::AuthorityDenied)
    );

    let mut no_decision = support::request()?;
    no_decision.authority.decision_identity = support::identity(0);
    assert_eq!(
        plan(no_decision, support::policy()).err(),
        Some(Error::AuthorityDenied)
    );
    Ok(())
}

// A dependency shared by two branches of one bundle is charged once: the diamond
// fits a budget of exactly its four distinct records.
#[test]
fn a_shared_dependency_is_charged_once() -> support::TestResult {
    use neural_stream_memory_ir_image_core::image::{plan, Use};

    let base = support::candidate("base", 60, Use::Belief, 500)?;
    let mut left = support::candidate("left", 61, Use::Experience, 600)?;
    left.dependencies = vec![base.artifact_id.clone()];
    let mut right = support::candidate("right", 62, Use::Experience, 700)?;
    right.dependencies = vec![base.artifact_id.clone()];
    let mut top = support::candidate("top", 63, Use::Belief, 900)?;
    top.dependencies = vec![left.artifact_id.clone(), right.artifact_id.clone()];
    let mut request = support::request()?;
    request.candidates = vec![top, right, left, base];
    assert_eq!(request.budget.artifact_items, 4);
    assert_eq!(request.budget.context_tokens, 400);
    assert_eq!(request.budget.belief_items, 2);
    assert_eq!(request.budget.experience_items, 2);

    let plan = plan(request, support::policy()).map_err(|_| "image must plan")?;
    let mut selected: Vec<_> = plan
        .selected
        .iter()
        .map(|item| item.artifact_id.as_str())
        .collect();
    selected.sort_unstable();
    assert_eq!(selected, ["base", "left", "right", "top"]);
    assert!(plan.exclusions.is_empty());
    assert_eq!(plan.context_tokens, 400);
    Ok(())
}

// Each selected bundle is charged against the view budgets, so a second
// independent experience record cannot fit an experience budget of one.
#[test]
fn view_budgets_accumulate_across_bundles() -> support::TestResult {
    use neural_stream_memory_ir_image_core::image::{plan, ExclusionReason, Use};

    let mut request = support::request()?;
    request.candidates = vec![
        support::candidate("first-experience", 60, Use::Experience, 900)?,
        support::candidate("second-experience", 61, Use::Experience, 800)?,
    ];
    request.budget.experience_items = 1;
    let plan = plan(request, support::policy()).map_err(|_| "image must plan")?;
    let selected: Vec<_> = plan
        .selected
        .iter()
        .map(|item| item.artifact_id.as_str())
        .collect();
    assert_eq!(selected, ["first-experience"]);
    assert_eq!(plan.exclusions.len(), 1);
    assert_eq!(plan.exclusions[0].artifact_id.as_str(), "second-experience");
    assert_eq!(plan.exclusions[0].reason, ExclusionReason::Budget);
    Ok(())
}

// Direct dependencies are traversed in artifact-identity order, not draft order.
#[test]
fn dependency_bundle_order_is_canonical() -> support::TestResult {
    use neural_stream_memory_ir_image_core::image::{plan, Use};

    let high_id = support::candidate("z-dependency", 70, Use::Experience, 200)?;
    let low_id = support::candidate("a-dependency", 71, Use::Experience, 200)?;
    let mut root = support::candidate("root", 72, Use::Experience, 900)?;
    root.dependencies = vec![high_id.artifact_id.clone(), low_id.artifact_id.clone()];
    let mut request = support::request()?;
    request.candidates = vec![root, high_id, low_id];
    request.budget.artifact_items = 3;
    request.budget.experience_items = 3;

    let plan = plan(request, support::policy()).map_err(|_| "dependency plan must succeed")?;
    let selected: Vec<_> = plan
        .selected
        .iter()
        .map(|item| item.artifact_id.as_str())
        .collect();
    assert_eq!(selected, ["a-dependency", "z-dependency", "root"]);
    Ok(())
}

// Retained provenance is a set: each selected artifact, in the plan and in its
// view, and each viewed Progress item carries its provenance identities in
// identity order, whatever order the caller listed them in.
#[test]
fn retained_provenance_is_in_identity_order() -> support::TestResult {
    use neural_stream_memory_ir_image_core::image::{plan, Request, Selected};

    let sources =
        |bytes: &[u8]| -> Vec<_> { bytes.iter().copied().map(support::identity).collect() };
    let listed = |belief: &[u8], dependency: &[u8], first: &[u8], second: &[u8]| {
        let mut request = support::request()?;
        for candidate in &mut request.candidates {
            match candidate.artifact_id.as_str() {
                "belief" => candidate.provenance = sources(belief),
                "dependency" => candidate.provenance = sources(dependency),
                _ => {}
            }
        }
        request.task.progress[0].provenance = sources(first);
        request.task.progress[1].provenance = sources(second);
        request.budget.progress_items = 2;
        Ok::<Request, &'static str>(request)
    };
    let image = plan(
        listed(&[191, 189, 190], &[12, 11], &[9, 4, 7], &[8, 6])?,
        support::policy(),
    )
    .map_err(|_| "image must plan")?;

    let retained = |items: &[Selected], name: &str| {
        items
            .iter()
            .find(|item| item.artifact_id.as_str() == name)
            .map(|item| item.provenance.clone())
    };
    assert_eq!(
        retained(&image.selected, "belief"),
        Some(sources(&[189, 190, 191]))
    );
    assert_eq!(
        retained(&image.selected, "dependency"),
        Some(sources(&[11, 12]))
    );
    assert_eq!(
        retained(&image.views.belief, "belief"),
        Some(sources(&[189, 190, 191]))
    );
    assert_eq!(
        retained(&image.views.experience, "dependency"),
        Some(sources(&[11, 12]))
    );
    let progress: Vec<_> = image
        .views
        .progress
        .iter()
        .map(|item| item.provenance.clone())
        .collect();
    assert_eq!(progress, [sources(&[4, 7, 9]), sources(&[6, 8])]);

    // Control: the same identities listed in order give the same plan.
    let ordered = plan(
        listed(&[189, 190, 191], &[11, 12], &[4, 7, 9], &[6, 8])?,
        support::policy(),
    )
    .map_err(|_| "image must plan")?;
    assert_eq!(ordered, image);
    Ok(())
}

// Exclusions are returned in artifact-identity order regardless of candidate order.
#[test]
fn exclusions_are_sorted_by_artifact_identity() -> support::TestResult {
    use neural_stream_memory_ir_image_core::image::{plan, ExclusionReason, Use};

    let mut high_id = support::candidate("z-excluded", 73, Use::Experience, 900)?;
    high_id.status = neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted;
    let mut low_id = support::candidate("a-excluded", 74, Use::Experience, 900)?;
    low_id.status = neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted;
    let mut request = support::request()?;
    request.candidates = vec![high_id, low_id];

    let plan = plan(request, support::policy()).map_err(|_| "exclusion plan must succeed")?;
    assert!(plan.selected.is_empty());
    assert_eq!(
        plan.exclusions
            .iter()
            .map(|item| item.artifact_id.as_str())
            .collect::<Vec<_>>(),
        ["a-excluded", "z-excluded"]
    );
    assert!(plan
        .exclusions
        .iter()
        .all(|item| item.reason == ExclusionReason::Status));
    Ok(())
}

// Selection must propagate checked context-token overflow instead of returning a partial plan.
#[test]
fn selecting_context_tokens_that_overflow_returns_error() -> support::TestResult {
    use neural_stream_memory_ir_image_core::image::{plan, Error, Use};

    let mut dependency = support::candidate("dependency-overflow", 75, Use::Experience, 800)?;
    dependency.context_tokens = u32::MAX;
    let mut root = support::candidate("root-overflow", 76, Use::Experience, 900)?;
    root.context_tokens = 1;
    root.dependencies = vec![dependency.artifact_id.clone()];
    let mut request = support::request()?;
    request.candidates = vec![root, dependency];
    request.budget.context_tokens = u32::MAX;
    request.budget.artifact_items = 2;
    request.budget.experience_items = 2;

    assert_eq!(plan(request, support::policy()), Err(Error::BudgetOverflow));
    Ok(())
}
