mod provenance;
mod support;

#[test]
fn stable_pages_use_content_identity_and_report_exclusions() -> support::TestResult {
    let first_plan =
        neural_stream_memory_ir_query_core::query::plan(support::request()?, support::policy())
            .map_err(|_error| "query must plan")?;
    let first = neural_stream_memory_ir_query_core::query::scan(&first_plan, support::records()?)
        .map_err(|_error| "scan must succeed")?;
    assert_eq!(first.records.len(), 2);
    assert_eq!(first.records[0].content_identity, support::identity(10));
    assert_eq!(first.records[1].content_identity, support::identity(20));
    assert_eq!(first.exclusions.len(), 1);
    assert!(first.truncated);
    assert!(!first.complete);

    let mut second_request = support::request()?;
    second_request.continuation = first.continuation.clone().map(support::continuation);
    let second_plan =
        neural_stream_memory_ir_query_core::query::plan(second_request, support::policy())
            .map_err(|_error| "continuation must plan")?;
    let second = neural_stream_memory_ir_query_core::query::scan(&second_plan, support::records()?)
        .map_err(|_error| "second page must scan")?;
    assert_eq!(second.records.len(), 1);
    assert_eq!(second.records[0].content_identity, support::identity(30));
    assert!(!second.truncated);
    assert!(second.complete);
    Ok(())
}

// Query admission rejects absent repository and principal identities.
#[test]
fn absent_query_bindings_are_refused() -> support::TestResult {
    use neural_stream_memory_ir_query_core::query::{plan, Error};

    let mut repository = support::request()?;
    repository.repository_identity = support::identity(0);
    assert_eq!(
        plan(repository, support::policy()),
        Err(Error::MissingIdentity)
    );

    let mut principal = support::request()?;
    principal.principal_identity = support::identity(0);
    principal.authority.principal_identity = support::identity(0);
    assert_eq!(
        plan(principal, support::policy()),
        Err(Error::MissingIdentity)
    );

    Ok(())
}

#[test]
fn missing_epoch_unauthorized_fields_and_time_fail_before_scan() -> support::TestResult {
    let mut missing_epoch = support::request()?;
    missing_epoch.epoch = support::epoch(0);
    let mut unauthorized = support::request()?;
    unauthorized
        .filters
        .fields
        .push(neural_stream_memory_ir_query_core::query::Field::Content);
    let mut missing_time = support::request()?;
    missing_time.current_time = None;
    assert_eq!(
        neural_stream_memory_ir_query_core::query::plan(missing_epoch, support::policy()),
        Err(neural_stream_memory_ir_query_core::query::Error::MissingIdentity)
    );
    assert_eq!(
        neural_stream_memory_ir_query_core::query::plan(unauthorized, support::policy()),
        Err(neural_stream_memory_ir_query_core::query::Error::AuthorityDenied)
    );
    assert_eq!(
        neural_stream_memory_ir_query_core::query::plan(missing_time, support::policy()),
        Err(neural_stream_memory_ir_query_core::query::Error::MissingCurrentTime)
    );
    Ok(())
}

// A record above the authorized sensitivity ceiling reports that exact reason.
#[test]
fn restricted_record_reports_sensitivity_exclusion() -> support::TestResult {
    use neural_stream_memory_ir_query_core::query::{plan, scan, ExclusionReason};

    let plan = plan(support::request()?, support::policy()).map_err(|_| "query must plan")?;
    let restricted = support::record(
        "restricted-record",
        61,
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
        neural_stream_memory_ir_contracts_core::Sensitivity::Restricted,
    )?;
    let page = scan(&plan, vec![restricted]).map_err(|_| "scan must succeed")?;

    assert!(page.records.is_empty());
    assert_eq!(page.exclusions.len(), 1);
    assert_eq!(page.exclusions[0].reason, ExclusionReason::Sensitivity);
    Ok(())
}

// A record at or before the continuation key reports the prior-boundary reason.
#[test]
fn record_before_continuation_boundary_reports_prior_boundary() -> support::TestResult {
    use neural_stream_memory_ir_query_core::query::{plan, scan, ExclusionReason};

    let initial_plan =
        plan(support::request()?, support::policy()).map_err(|_| "initial query must plan")?;
    let first_page =
        scan(&initial_plan, support::records()?).map_err(|_| "first page must scan")?;
    let continuation = first_page
        .continuation
        .ok_or("first page must retain a continuation")?;
    let mut next_request = support::request()?;
    next_request.continuation = Some(support::continuation(continuation));
    let next_plan =
        plan(next_request, support::policy()).map_err(|_| "continued query must plan")?;
    let before_boundary = support::record(
        "before-boundary",
        15,
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
        neural_stream_memory_ir_contracts_core::Sensitivity::Public,
    )?;
    let page = scan(&next_plan, vec![before_boundary]).map_err(|_| "scan must succeed")?;

    assert!(page.records.is_empty());
    assert_eq!(page.exclusions.len(), 1);
    assert_eq!(page.exclusions[0].reason, ExclusionReason::PriorBoundary);
    Ok(())
}

#[test]
fn experience_recall_cannot_expand_scope_sensitivity_or_family() -> support::TestResult {
    let request = support::recall_request()?;
    let accepted = neural_stream_memory_ir_query_core::query::plan_recall(
        request.clone(),
        &support::proposal(
            "task:alpha",
            neural_stream_memory_ir_contracts_core::Sensitivity::Public,
        )?,
        support::policy(),
    );
    let expanded_scope = neural_stream_memory_ir_query_core::query::plan_recall(
        request.clone(),
        &support::proposal(
            "task:other",
            neural_stream_memory_ir_contracts_core::Sensitivity::Public,
        )?,
        support::policy(),
    );
    let expanded_sensitivity = neural_stream_memory_ir_query_core::query::plan_recall(
        request.clone(),
        &support::proposal(
            "task:alpha",
            neural_stream_memory_ir_contracts_core::Sensitivity::Restricted,
        )?,
        support::policy(),
    );
    let equal_sensitivity = neural_stream_memory_ir_query_core::query::plan_recall(
        request.clone(),
        &support::proposal("task:alpha", request.filters.sensitivity_ceiling)?,
        support::policy(),
    );
    // A narrower proposal is admitted, but the plan keeps the request's
    // content-bound filters: this core never rewrites a filter identity, so the
    // withdrawal of sensitivity here is an admission check, not a narrowing.
    let accepted = accepted.map_err(|_error| "narrower proposal must plan")?;
    assert!(
        equal_sensitivity.is_ok(),
        "equal sensitivity ceiling is admitted"
    );
    assert_eq!(accepted.filters, request.filters);
    assert!(
        neural_stream_memory_ir_contracts_core::Sensitivity::Public
            < request.filters.sensitivity_ceiling
    );
    assert_eq!(
        expanded_scope,
        Err(neural_stream_memory_ir_query_core::query::Error::RecallExpansion)
    );
    assert_eq!(
        expanded_sensitivity,
        Err(neural_stream_memory_ir_query_core::query::Error::RecallExpansion)
    );
    Ok(())
}

#[test]
fn index_and_cache_require_exact_authoritative_pages() -> support::TestResult {
    let plan =
        neural_stream_memory_ir_query_core::query::plan(support::request()?, support::policy())
            .map_err(|_error| "query must plan")?;
    let base = neural_stream_memory_ir_query_core::query::scan(&plan, support::records()?)
        .map_err(|_error| "base scan must succeed")?;
    let exact = neural_stream_memory_ir_query_core::query::Candidate {
        kind: neural_stream_memory_ir_query_core::query::Kind::Index,
        adapter_identity: support::identity(60),
        binding: base.binding.clone(),
        page: base.clone(),
    };
    let mut partial = exact.clone();
    partial.page.records.pop();
    let mut stale = exact.clone();
    stale.binding.epoch = support::epoch(99);
    assert_eq!(
        neural_stream_memory_ir_query_core::query::compare(&base, &exact),
        neural_stream_memory_ir_query_core::query::Decision::UseCandidate(
            neural_stream_memory_ir_query_core::query::Kind::Index
        )
    );
    assert_eq!(
        neural_stream_memory_ir_query_core::query::compare(&base, &partial),
        neural_stream_memory_ir_query_core::query::Decision::UseAuthoritative(
            neural_stream_memory_ir_query_core::query::Fallback::ResultMismatch
        )
    );
    assert_eq!(
        neural_stream_memory_ir_query_core::query::compare(&base, &stale),
        neural_stream_memory_ir_query_core::query::Decision::UseAuthoritative(
            neural_stream_memory_ir_query_core::query::Fallback::BindingMismatch
        )
    );
    Ok(())
}

#[test]
fn stale_continuation_duplicate_records_and_scan_excess_fail_closed() -> support::TestResult {
    let plan =
        neural_stream_memory_ir_query_core::query::plan(support::request()?, support::policy())
            .map_err(|_error| "query must plan")?;
    let mut duplicate = support::records()?;
    duplicate.push(duplicate[0].clone());
    assert_eq!(
        neural_stream_memory_ir_query_core::query::scan(&plan, duplicate),
        Err(neural_stream_memory_ir_query_core::query::Error::DuplicateRecord)
    );
    let mut unbound = support::records()?;
    unbound[0].content_identity = support::identity(0);
    assert_eq!(
        neural_stream_memory_ir_query_core::query::scan(&plan, unbound),
        Err(neural_stream_memory_ir_query_core::query::Error::MissingIdentity)
    );
    let mut small_policy = support::policy();
    small_policy.max_scan_items = 2;
    small_policy.max_total_items = 2;
    let mut small_request = support::request()?;
    small_request.bounds.total_items = 2;
    let small_plan = neural_stream_memory_ir_query_core::query::plan(small_request, small_policy)
        .map_err(|_error| "small query must plan")?;
    assert_eq!(
        neural_stream_memory_ir_query_core::query::scan(&small_plan, support::records()?),
        Err(neural_stream_memory_ir_query_core::query::Error::ScanLimitExceeded)
    );

    let first = neural_stream_memory_ir_query_core::query::scan(&plan, support::records()?)
        .map_err(|_error| "base scan must succeed")?;
    let mut stale_request = support::request()?;
    let mut continuation = first
        .continuation
        .map(support::continuation)
        .ok_or("first page must have continuation")?;
    continuation.policy_identity = support::identity(99);
    stale_request.continuation = Some(continuation);
    assert_eq!(
        neural_stream_memory_ir_query_core::query::plan(stale_request, support::policy()),
        Err(neural_stream_memory_ir_query_core::query::Error::StaleContinuation)
    );
    Ok(())
}

// A plan's fields are public, so scan refuses the bounds, valid-time windows
// and empty filter sets that planning refuses, with the same errors and in the
// same order, rather than paging under them.
#[test]
fn scan_refuses_the_bounds_and_empty_filters_that_planning_refuses() -> support::TestResult {
    use neural_stream_memory_ir_query_core::query::{plan, scan, Error, Plan};

    let planned =
        plan(support::request()?, support::policy()).map_err(|_error| "query must plan")?;
    assert_eq!(
        (planned.bounds.page_items, planned.bounds.total_items),
        (2, 8)
    );
    assert_eq!(
        (
            planned.filters.valid_time.from,
            planned.filters.valid_time.until
        ),
        (Some(50), Some(250))
    );
    let altered = |adjust: fn(&mut Plan)| {
        let mut altered = planned.clone();
        adjust(&mut altered);
        altered
    };
    let reversed: fn(&mut Plan) = |plan: &mut Plan| {
        plan.filters.valid_time.from = Some(250);
        plan.filters.valid_time.until = Some(50);
    };

    for (adjust, refusal) in [
        (
            (|plan: &mut Plan| plan.bounds.page_items = 0) as fn(&mut Plan),
            Error::InvalidBounds,
        ),
        (
            |plan: &mut Plan| plan.bounds.page_items = 9,
            Error::InvalidBounds,
        ),
        (
            |plan: &mut Plan| plan.bounds.total_items = 0,
            Error::InvalidBounds,
        ),
        (
            |plan: &mut Plan| plan.bounds.total_items = 1,
            Error::InvalidBounds,
        ),
        (reversed, Error::InvalidTime),
        (
            |plan: &mut Plan| {
                plan.filters.valid_time.from = Some(100);
                plan.filters.valid_time.until = Some(100);
            },
            Error::InvalidTime,
        ),
        (
            |plan: &mut Plan| plan.filters.families.clear(),
            Error::InvalidFilters,
        ),
        (
            |plan: &mut Plan| plan.filters.statuses.clear(),
            Error::InvalidFilters,
        ),
        (
            |plan: &mut Plan| plan.filters.fields.clear(),
            Error::InvalidFilters,
        ),
    ] {
        assert_eq!(scan(&altered(adjust), support::records()?), Err(refusal));
    }

    // Controls: a page bound equal to the total bound pages normally, at the
    // planned total and at a total of two.
    let page = scan(
        &altered(|plan: &mut Plan| plan.bounds.page_items = 8),
        support::records()?,
    )
    .map_err(|_error| "a page bound equal to the total must scan")?;
    assert_eq!(page.records.len(), 3);
    assert!(page.complete);
    let page = scan(
        &altered(|plan: &mut Plan| plan.bounds.total_items = 2),
        support::records()?,
    )
    .map_err(|_error| "a total bound equal to the page must scan")?;
    assert_eq!(page.records.len(), 2);
    assert!(page.truncated);

    // Controls: a window one instant long, or open at either end, pages these
    // records as the planned window does.
    let expected = scan(&planned, support::records()?).map_err(|_error| "scan must succeed")?;
    assert_eq!(expected.eligible_items, 3);
    for (from, until) in [(Some(100), Some(101)), (Some(100), None), (None, Some(101))] {
        let mut windowed = planned.clone();
        windowed.filters.valid_time.from = from;
        windowed.filters.valid_time.until = until;
        let page = scan(&windowed, support::records()?)
            .map_err(|_error| "a non-empty window must scan")?;
        assert_eq!(page, expected);
    }

    // As in planning, the bounds are checked before the window, the window
    // before the filter sets, and all of them before the records.
    let mut duplicated = support::records()?;
    duplicated.push(duplicated[0].clone());
    assert_eq!(
        scan(
            &altered(|plan: &mut Plan| plan.bounds.page_items = 0),
            duplicated.clone()
        ),
        Err(Error::InvalidBounds)
    );
    assert_eq!(
        scan(&altered(reversed), duplicated.clone()),
        Err(Error::InvalidTime)
    );
    assert_eq!(
        scan(
            &altered(|plan: &mut Plan| plan.filters.families.clear()),
            duplicated
        ),
        Err(Error::InvalidFilters)
    );
    let mut unbounded_and_unfiltered = altered(|plan: &mut Plan| plan.bounds.page_items = 0);
    unbounded_and_unfiltered.filters.families.clear();
    assert_eq!(
        scan(&unbounded_and_unfiltered, support::records()?),
        Err(Error::InvalidBounds)
    );
    let mut unbounded_and_reversed = altered(reversed);
    unbounded_and_reversed.bounds.page_items = 0;
    assert_eq!(
        scan(&unbounded_and_reversed, support::records()?),
        Err(Error::InvalidBounds)
    );
    let mut reversed_and_unfiltered = altered(reversed);
    reversed_and_unfiltered.filters.families.clear();
    assert_eq!(
        scan(&reversed_and_unfiltered, support::records()?),
        Err(Error::InvalidTime)
    );
    Ok(())
}

// A plan's binding identities are public fields too: scan refuses a plan that
// binds an absent epoch, policy, filters, ordering, or prior-boundary identity
// rather than copying it into the page binding and continuation.
#[test]
fn scan_refuses_a_plan_that_binds_an_absent_identity() -> support::TestResult {
    use neural_stream_memory_ir_query_core::query::{plan, scan, ContinuationDraft, Error, Plan};

    let mut request = support::request()?;
    request.continuation = Some(support::continuation(ContinuationDraft {
        epoch: request.epoch,
        policy_identity: request.policy_identity,
        filters_identity: request.filters.identity,
        ordering_identity: support::policy().ordering_identity,
        last_content_identity: support::identity(9),
        last_artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(
            "page-boundary",
        )
        .map_err(|_error| "artifact id must validate")?,
    }));
    let planned = plan(request, support::policy()).map_err(|_error| "query must plan")?;
    let altered = |adjust: fn(&mut Plan)| {
        let mut altered = planned.clone();
        adjust(&mut altered);
        altered
    };

    // Control: the same plan with every identity present pages normally.
    let page = scan(&planned, support::records()?).map_err(|_error| "scan must succeed")?;
    let returned: Vec<_> = page
        .records
        .iter()
        .map(|record| record.artifact_id.as_str())
        .collect();
    assert_eq!(returned, ["evidence-a", "episode-b"]);
    assert_eq!(
        page.binding.boundary_content_identity,
        Some(support::identity(9))
    );

    for adjust in [
        (|plan: &mut Plan| plan.epoch = support::epoch(0)) as fn(&mut Plan),
        |plan: &mut Plan| plan.policy_identity = support::identity(0),
        |plan: &mut Plan| plan.filters.identity = support::identity(0),
        |plan: &mut Plan| plan.ordering_identity = support::identity(0),
        |plan: &mut Plan| {
            if let Some(boundary) = plan.continuation.as_mut() {
                boundary.last_content_identity = support::identity(0);
            }
        },
    ] {
        assert_eq!(
            scan(&altered(adjust), support::records()?),
            Err(Error::MissingIdentity)
        );
    }

    // An absent identity is reported before the bounds, as in planning.
    let mut unbound_and_unbounded = altered(|plan: &mut Plan| plan.epoch = support::epoch(0));
    unbound_and_unbounded.bounds.page_items = 0;
    assert_eq!(
        scan(&unbound_and_unbounded, support::records()?),
        Err(Error::MissingIdentity)
    );
    Ok(())
}

// A plan's continuation is a public field too: scan refuses one that names no
// identity or binds another epoch, policy, filters, or ordering, as planning
// does, rather than resuming one query's page boundary inside another.
#[test]
fn scan_refuses_a_continuation_bound_to_another_query() -> support::TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily;
    use neural_stream_memory_ir_contracts_core::Sensitivity;
    use neural_stream_memory_ir_query_core::query::{plan, scan, Continuation, Error, Page};

    let names = |page: &Page| -> Vec<String> {
        page.records
            .iter()
            .map(|record| record.artifact_id.as_str().to_owned())
            .collect()
    };

    // Epoch 2 holds the fixture records; its first page ends at episode-b.
    let first = plan(support::request()?, support::policy()).map_err(|_error| "query must plan")?;
    let draft = scan(&first, support::records()?)
        .map_err(|_error| "scan must succeed")?
        .continuation
        .ok_or("the first page must continue")?;
    // Epoch 7 adds episode-new, whose content identity sorts before episode-b.
    let mut later_records = support::records()?;
    later_records.push(support::record(
        "episode-new",
        12,
        ArtifactFamily::Episode,
        Sensitivity::Internal,
    )?);
    let mut later = support::request()?;
    later.epoch = support::epoch(7);
    let later_plan =
        plan(later.clone(), support::policy()).map_err(|_error| "epoch 7 must plan")?;

    // Control: epoch 7 resumes after its own first page.
    let own_first = scan(&later_plan, later_records.clone()).map_err(|_error| "epoch 7 scan")?;
    assert_eq!(names(&own_first), ["evidence-a", "episode-new"]);
    let mut resumed = later.clone();
    resumed.continuation = Some(support::continuation(
        own_first.continuation.ok_or("epoch 7 must continue")?,
    ));
    let resumed = plan(resumed, support::policy()).map_err(|_error| "resumed plan")?;
    let own_second = scan(&resumed, later_records.clone()).map_err(|_error| "resumed scan")?;
    assert_eq!(names(&own_second), ["episode-b", "episode-c"]);

    // Epoch 2's continuation in the epoch-7 plan, which planning refuses.
    let mut mixed = later;
    mixed.continuation = Some(support::continuation(draft.clone()));
    assert_eq!(
        plan(mixed, support::policy()),
        Err(Error::StaleContinuation)
    );
    let mut foreign = later_plan;
    foreign.continuation = Some(support::continuation(draft.clone()));
    assert_eq!(
        scan(&foreign, later_records.clone()),
        Err(Error::StaleContinuation)
    );

    // On epoch 2, the genuine continuation resumes after episode-b; one bound
    // to other filters, ordering, policy, or epoch, or naming no identity, is
    // refused.
    let mut continued = first;
    continued.continuation = Some(support::continuation(draft));
    let page = scan(&continued, support::records()?).map_err(|_error| "resumed scan")?;
    assert_eq!(names(&page), ["episode-c"]);
    for adjust in [
        (|boundary: &mut Continuation| boundary.filters_identity = support::identity(77))
            as fn(&mut Continuation),
        |boundary: &mut Continuation| boundary.ordering_identity = support::identity(78),
        |boundary: &mut Continuation| boundary.policy_identity = support::identity(79),
        |boundary: &mut Continuation| boundary.epoch = support::epoch(7),
        |boundary: &mut Continuation| boundary.identity = support::identity(0),
    ] {
        let mut stale = continued.clone();
        if let Some(boundary) = stale.continuation.as_mut() {
            adjust(boundary);
        }
        assert_eq!(
            scan(&stale, support::records()?),
            Err(Error::StaleContinuation)
        );
    }

    // As in planning, the continuation is checked after the absent identities
    // and the filter sets, and before the records.
    let mut unbound = foreign.clone();
    unbound.epoch = support::epoch(0);
    assert_eq!(
        scan(&unbound, later_records.clone()),
        Err(Error::MissingIdentity)
    );
    let mut unfiltered = foreign.clone();
    unfiltered.filters.families.clear();
    assert_eq!(
        scan(&unfiltered, later_records.clone()),
        Err(Error::InvalidFilters)
    );
    let mut duplicated = later_records;
    duplicated.push(duplicated[0].clone());
    assert_eq!(scan(&foreign, duplicated), Err(Error::StaleContinuation));
    Ok(())
}

#[test]
fn bounds_reject_a_page_wider_than_the_declared_total() -> support::TestResult {
    let mut inverted = support::request()?;
    inverted.bounds.page_items = 8;
    inverted.bounds.total_items = 4;
    assert_eq!(
        neural_stream_memory_ir_query_core::query::plan(inverted, support::policy()),
        Err(neural_stream_memory_ir_query_core::query::Error::InvalidBounds)
    );

    let mut over_total = support::request()?;
    over_total.bounds.total_items = support::policy().max_total_items + 1;
    assert_eq!(
        neural_stream_memory_ir_query_core::query::plan(over_total, support::policy()),
        Err(neural_stream_memory_ir_query_core::query::Error::InvalidBounds)
    );

    let mut over_page = support::request()?;
    over_page.bounds.page_items = support::policy().max_page_items + 1;
    over_page.bounds.total_items = u32::from(over_page.bounds.page_items);
    assert_eq!(
        neural_stream_memory_ir_query_core::query::plan(over_page, support::policy()),
        Err(neural_stream_memory_ir_query_core::query::Error::InvalidBounds)
    );

    // A declared total never narrows a page: with enough eligible records the
    // page still fills to `page_items`. The total binds the adapter window
    // through `policy.max_scan_items`, not the page.
    let request = support::request()?;
    let page_items = usize::from(request.bounds.page_items);
    let plan = neural_stream_memory_ir_query_core::query::plan(request, support::policy())
        .map_err(|_error| "query must plan")?;
    let page = neural_stream_memory_ir_query_core::query::scan(&plan, support::records()?)
        .map_err(|_error| "scan must succeed")?;
    assert_eq!(page.records.len(), page_items);
    assert!(page.truncated);
    Ok(())
}

// The policy maxima are inclusive: a request at exactly the declared bounds
// plans and pages normally.
#[test]
fn bounds_at_exactly_the_policy_maximum_plan_and_page() -> support::TestResult {
    let policy = support::policy();
    let mut request = support::request()?;
    request.bounds.page_items = policy.max_page_items;
    request.bounds.total_items = policy.max_total_items;
    let plan = neural_stream_memory_ir_query_core::query::plan(request, policy)
        .map_err(|_error| "maximum bounds must plan")?;
    assert_eq!(plan.bounds.page_items, policy.max_page_items);
    assert_eq!(plan.bounds.total_items, policy.max_total_items);
    let page = neural_stream_memory_ir_query_core::query::scan(&plan, support::records()?)
        .map_err(|_error| "maximum bounds must scan")?;
    assert_eq!(page.records.len(), 3);
    assert_eq!(page.exclusions.len(), 1);
    assert!(!page.truncated);
    assert!(page.complete);
    Ok(())
}

// The accelerator must reproduce every authoritative page fact, not only the
// record list: an unidentified adapter, a different continuation, a different
// completeness claim, or different exclusions all fall back.
#[test]
fn accelerator_pages_must_match_every_authoritative_field() -> support::TestResult {
    use neural_stream_memory_ir_query_core::query::{compare, Decision, Fallback, Kind};

    let plan =
        neural_stream_memory_ir_query_core::query::plan(support::request()?, support::policy())
            .map_err(|_error| "query must plan")?;
    let base = neural_stream_memory_ir_query_core::query::scan(&plan, support::records()?)
        .map_err(|_error| "base scan must succeed")?;
    let exact = neural_stream_memory_ir_query_core::query::Candidate {
        kind: Kind::Index,
        adapter_identity: support::identity(60),
        binding: base.binding.clone(),
        page: base.clone(),
    };
    assert_eq!(compare(&base, &exact), Decision::UseCandidate(Kind::Index));

    let mut anonymous = exact.clone();
    anonymous.adapter_identity = support::identity(0);
    assert_eq!(
        compare(&base, &anonymous),
        Decision::UseAuthoritative(Fallback::BindingMismatch)
    );

    let mut continued = exact.clone();
    continued.page.continuation = None;
    let mut truncated = exact.clone();
    truncated.page.truncated = !truncated.page.truncated;
    let mut incomplete = exact.clone();
    incomplete.page.complete = !incomplete.page.complete;
    let mut unexcluded = exact;
    unexcluded.page.exclusions.clear();
    for candidate in [continued, truncated, incomplete, unexcluded] {
        assert_eq!(
            compare(&base, &candidate),
            Decision::UseAuthoritative(Fallback::ResultMismatch)
        );
    }
    Ok(())
}

// A page does not depend on the order in which an adapter enumerates records:
// exclusions are listed by artifact identity and each returned record's fields
// by field class, so an accelerator that enumerates the same records in another
// order still reproduces the authoritative page.
#[test]
fn pages_do_not_depend_on_the_adapters_enumeration_order() -> support::TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily;
    use neural_stream_memory_ir_contracts_core::Sensitivity;
    use neural_stream_memory_ir_query_core::query::{
        compare, plan, scan, Candidate, Decision, ExclusionReason, Fallback, Field, Kind,
    };

    let planned =
        plan(support::request()?, support::policy()).map_err(|_error| "query must plan")?;
    let mut records = support::records()?;
    records.push(support::record(
        "outside-family",
        35,
        ArtifactFamily::Hypothesis,
        Sensitivity::Public,
    )?);
    let mut foreign_scope = support::record(
        "foreign-scope",
        36,
        ArtifactFamily::Episode,
        Sensitivity::Public,
    )?;
    foreign_scope.scope = support::text("other-scope")?;
    records.push(foreign_scope);
    let offering = |order: [Field; 3], records: &[_]| -> Vec<_> {
        records
            .iter()
            .cloned()
            .map(
                |mut record: neural_stream_memory_ir_query_core::query::Record| {
                    record.available_fields = order.to_vec();
                    record
                },
            )
            .collect()
    };
    let forward = offering([Field::Metadata, Field::Content, Field::Identity], &records);
    let mut reversed = offering([Field::Content, Field::Metadata, Field::Identity], &records);
    reversed.reverse();

    let base = scan(&planned, forward).map_err(|_error| "forward scan must succeed")?;
    let excluded: Vec<_> = base
        .exclusions
        .iter()
        .map(|item| (item.artifact_id.as_str(), item.reason))
        .collect();
    assert_eq!(
        excluded,
        [
            ("evidence-secret", ExclusionReason::Sensitivity),
            ("foreign-scope", ExclusionReason::Scope),
            ("outside-family", ExclusionReason::Family),
        ]
    );
    let offered: Vec<_> = base
        .records
        .iter()
        .map(|record| (record.artifact_id.as_str(), record.available_fields.clone()))
        .collect();
    let canonical = vec![Field::Identity, Field::Metadata, Field::Content];
    assert_eq!(
        offered,
        [
            ("evidence-a", canonical.clone()),
            ("episode-b", canonical.clone()),
        ]
    );

    let enumerated = scan(&planned, reversed.clone()).map_err(|_error| "reversed scan")?;
    assert_eq!(enumerated, base);
    let accelerated = Candidate {
        kind: Kind::Index,
        adapter_identity: support::identity(60),
        binding: base.binding.clone(),
        page: enumerated,
    };
    assert_eq!(
        compare(&base, &accelerated),
        Decision::UseCandidate(Kind::Index)
    );

    // Order is normalized, content is not: a record offering one field fewer
    // still differs from the authoritative page.
    let mut narrower = reversed;
    for record in &mut narrower {
        record
            .available_fields
            .retain(|field| *field != Field::Content);
    }
    let narrowed = Candidate {
        page: scan(&planned, narrower).map_err(|_error| "narrower scan")?,
        ..accelerated
    };
    assert_eq!(
        compare(&base, &narrowed),
        Decision::UseAuthoritative(Fallback::ResultMismatch)
    );
    Ok(())
}

// A query may not widen its own ceiling, page under a foreign ordering, or claim
// an empty time window.
#[test]
fn filters_cannot_widen_sensitivity_change_ordering_or_empty_the_window() -> support::TestResult {
    use neural_stream_memory_ir_contracts_core::Sensitivity;
    use neural_stream_memory_ir_query_core::query::{plan, Error};

    let mut widened = support::request()?;
    widened.filters.sensitivity_ceiling = Sensitivity::Restricted;
    assert_eq!(
        plan(widened, support::policy()),
        Err(Error::AuthorityDenied)
    );

    let mut empty_window = support::request()?;
    empty_window.filters.valid_time.until = empty_window.filters.valid_time.from;
    assert_eq!(
        plan(empty_window, support::policy()),
        Err(Error::InvalidTime)
    );

    let mut paginated = support::request()?;
    paginated.continuation = Some(support::continuation(
        neural_stream_memory_ir_query_core::query::ContinuationDraft {
            epoch: paginated.epoch,
            policy_identity: paginated.policy_identity,
            filters_identity: paginated.filters.identity,
            ordering_identity: support::identity(42),
            last_content_identity: support::identity(60),
            last_artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(
                "page-boundary",
            )
            .map_err(|_error| "artifact id must validate")?,
        },
    ));
    assert_eq!(
        plan(paginated, support::policy()),
        Err(Error::StaleContinuation)
    );
    Ok(())
}

// A record lacking a requested field is excluded, and a record whose validity
// interval only touches the query window does not overlap it.
#[test]
fn records_without_requested_fields_or_overlapping_time_are_excluded() -> support::TestResult {
    use neural_stream_memory_ir_query_core::query::{plan, scan, ExclusionReason};

    let planned =
        plan(support::request()?, support::policy()).map_err(|_error| "query must plan")?;
    let mut partial = support::record(
        "partial",
        31,
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
        neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
    )?;
    partial
        .available_fields
        .retain(|field| *field != neural_stream_memory_ir_query_core::query::Field::Metadata);
    let mut touching = support::record(
        "touching",
        32,
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
        neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
    )?;
    touching.valid_time.from = Some(10);
    touching.valid_time.until = planned.filters.valid_time.from;
    let page = scan(&planned, vec![partial, touching]).map_err(|_error| "scan must succeed")?;
    assert!(page.records.is_empty());
    assert_eq!(page.exclusions.len(), 2);
    assert!(page
        .exclusions
        .iter()
        .any(|item| item.reason == ExclusionReason::FieldUnavailable));
    assert!(page
        .exclusions
        .iter()
        .any(|item| item.reason == ExclusionReason::Time));
    Ok(())
}

// A record's valid-time window is half-open and may not run backward: a
// backward window is refused, whatever else holds for the record and in
// whichever order the adapter lists it, and an empty window contains no
// instant, so it overlaps no query window.
#[test]
fn backward_record_windows_are_refused_and_empty_ones_overlap_nothing() -> support::TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily;
    use neural_stream_memory_ir_contracts_core::Sensitivity;
    use neural_stream_memory_ir_query_core::query::{plan, scan, Error, ExclusionReason, Record};

    let planned =
        plan(support::request()?, support::policy()).map_err(|_error| "query must plan")?;
    assert_eq!(
        (
            planned.filters.valid_time.from,
            planned.filters.valid_time.until
        ),
        (Some(50), Some(250))
    );
    let windowed = |name: &str,
                    family: ArtifactFamily,
                    from: i64,
                    until: i64|
     -> Result<Record, &'static str> {
        let mut record = support::record(name, 40, family, Sensitivity::Internal)?;
        record.valid_time.from = Some(from);
        record.valid_time.until = Some(until);
        Ok(record)
    };

    // Inside the query window, spanning it, after it, and on an ineligible
    // record.
    for (family, from, until) in [
        (ArtifactFamily::Episode, 200, 100),
        (ArtifactFamily::Episode, 240, 60),
        (ArtifactFamily::Episode, 400, 300),
        (ArtifactFamily::Hypothesis, 200, 100),
    ] {
        let mut records = support::records()?;
        records.push(windowed("backward", family, from, until)?);
        assert_eq!(scan(&planned, records.clone()), Err(Error::InvalidTime));
        records.reverse();
        assert_eq!(scan(&planned, records), Err(Error::InvalidTime));
    }

    // An empty window inside the query window, at its end, and under a query
    // without a window.
    let mut unwindowed = support::request()?;
    unwindowed.filters.valid_time.from = None;
    unwindowed.filters.valid_time.until = None;
    let unwindowed = plan(unwindowed, support::policy()).map_err(|_error| "query must plan")?;
    for (query, at) in [(&planned, 100), (&planned, 249), (&unwindowed, 100)] {
        let page = scan(
            query,
            vec![windowed("empty", ArtifactFamily::Episode, at, at)?],
        )
        .map_err(|_error| "an empty window must scan")?;
        assert!(page.records.is_empty());
        let excluded: Vec<_> = page
            .exclusions
            .iter()
            .map(|item| (item.artifact_id.as_str(), item.reason))
            .collect();
        assert_eq!(excluded, [("empty", ExclusionReason::Time)]);
    }

    // Controls: a forward window overlaps, even one instant long, with or
    // without a query window.
    for (query, from, until) in [
        (&planned, 100, 200),
        (&planned, 100, 101),
        (&unwindowed, 100, 101),
    ] {
        let page = scan(
            query,
            vec![windowed("forward", ArtifactFamily::Episode, from, until)?],
        )
        .map_err(|_error| "a forward window must scan")?;
        let returned: Vec<_> = page
            .records
            .iter()
            .map(|record| record.artifact_id.as_str())
            .collect();
        assert_eq!(returned, ["forward"]);
        assert!(page.exclusions.is_empty());
    }

    // An absent content identity is reported before a backward window, in
    // either listing order.
    let mut unbound = windowed("unbound", ArtifactFamily::Episode, 100, 200)?;
    unbound.content_identity = support::identity(0);
    let mut records = vec![
        windowed("backward", ArtifactFamily::Episode, 200, 100)?,
        unbound,
    ];
    assert_eq!(scan(&planned, records.clone()), Err(Error::MissingIdentity));
    records.reverse();
    assert_eq!(scan(&planned, records), Err(Error::MissingIdentity));
    Ok(())
}

// An adapter record may not list the same field twice.
#[test]
fn a_record_with_duplicate_fields_is_rejected_before_selection() -> support::TestResult {
    use neural_stream_memory_ir_query_core::query::{plan, scan, Error, Field};

    let planned =
        plan(support::request()?, support::policy()).map_err(|_error| "query must plan")?;
    let mut duplicated = support::record(
        "duplicated",
        33,
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
        neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
    )?;
    duplicated.available_fields = vec![Field::Identity, Field::Identity];
    assert_eq!(
        scan(&planned, vec![duplicated]),
        Err(Error::DuplicateRecord)
    );
    Ok(())
}

// Policy bounds must cohere and carry bound identities, and filter sets must be
// duplicate-free.
#[test]
fn incoherent_policy_bounds_bound_identities_and_duplicate_filters_are_refused(
) -> support::TestResult {
    use neural_stream_memory_ir_query_core::query::{plan, Error};

    let mut narrow_scan = support::policy();
    narrow_scan.max_scan_items = narrow_scan.max_total_items - 1;
    assert_eq!(
        plan(support::request()?, narrow_scan),
        Err(Error::InvalidPolicy)
    );
    let mut unnamed = support::policy();
    unnamed.identity = support::identity(0);
    let mut anonymous = support::request()?;
    anonymous.policy_identity = support::identity(0);
    assert_eq!(plan(anonymous, unnamed), Err(Error::InvalidPolicy));
    let mut unorderable = support::policy();
    unorderable.ordering_identity = support::identity(0);
    assert_eq!(
        plan(support::request()?, unorderable),
        Err(Error::InvalidPolicy)
    );

    let mut duplicated = support::request()?;
    duplicated
        .filters
        .families
        .push(duplicated.filters.families[0]);
    assert_eq!(
        plan(duplicated, support::policy()),
        Err(Error::InvalidFilters)
    );

    let mut duplicate_status = support::request()?;
    duplicate_status
        .filters
        .statuses
        .push(duplicate_status.filters.statuses[0]);
    assert_eq!(
        plan(duplicate_status, support::policy()),
        Err(Error::InvalidFilters)
    );
    let mut duplicate_field = support::request()?;
    duplicate_field
        .filters
        .fields
        .push(duplicate_field.filters.fields[0]);
    assert_eq!(
        plan(duplicate_field, support::policy()),
        Err(Error::InvalidFilters)
    );

    let mut exact_maxima = support::request()?;
    let mut maximum_policy = support::policy();
    maximum_policy.max_families = exact_maxima.filters.families.len() as u16;
    maximum_policy.max_statuses = exact_maxima.filters.statuses.len() as u16;
    maximum_policy.max_fields = exact_maxima.filters.fields.len() as u16;
    maximum_policy.max_authority_scopes = 1;
    exact_maxima.authority.allowed_scopes = vec![exact_maxima.filters.scope.clone()];
    assert!(plan(exact_maxima, maximum_policy).is_ok());

    let mut no_families = support::request()?;
    no_families.filters.families.clear();
    assert_eq!(
        plan(no_families, support::policy()),
        Err(Error::InvalidFilters)
    );
    let mut no_fields = support::request()?;
    no_fields.filters.fields.clear();
    assert_eq!(
        plan(no_fields, support::policy()),
        Err(Error::InvalidFilters)
    );
    let mut no_statuses = support::request()?;
    no_statuses.filters.statuses.clear();
    assert_eq!(
        plan(no_statuses, support::policy()),
        Err(Error::InvalidFilters)
    );

    let mut duplicate_scope = support::request()?;
    duplicate_scope
        .authority
        .allowed_scopes
        .push(duplicate_scope.filters.scope.clone());
    assert_eq!(
        plan(duplicate_scope, support::policy()),
        Err(Error::AuthorityDenied)
    );
    Ok(())
}

// Authority lists, like filter sets, name each value once: a repeated allowed
// field class is denied, as a repeated scope is, whether or not the query
// requests it.
#[test]
fn authority_that_repeats_a_field_class_is_denied() -> support::TestResult {
    use neural_stream_memory_ir_query_core::query::{plan, Error, Field};

    let granting = |fields: Vec<Field>| -> Result<_, &'static str> {
        let mut request = support::request()?;
        request.authority.allowed_fields = fields;
        Ok(plan(request, support::policy()))
    };
    for repeated in [
        vec![Field::Identity, Field::Metadata, Field::Identity],
        vec![
            Field::Identity,
            Field::Metadata,
            Field::Content,
            Field::Content,
        ],
    ] {
        assert_eq!(granting(repeated)?, Err(Error::AuthorityDenied));
    }

    // Control: the same field classes once each plan.
    assert_eq!(
        granting(vec![Field::Identity, Field::Metadata, Field::Content])?
            .map(|planned| planned.authority_decision_identity),
        Ok(support::identity(4))
    );
    Ok(())
}

// A continuation is bound to the request epoch and filter identity, and a page
// must ask for at least one item.
#[test]
fn stale_continuations_and_zero_page_sizes_are_refused() -> support::TestResult {
    use neural_stream_memory_ir_query_core::query::{plan, Error};

    let base = support::continuation(
        neural_stream_memory_ir_query_core::query::ContinuationDraft {
            epoch: support::epoch(99),
            policy_identity: support::policy().identity,
            filters_identity: support::identity(5),
            ordering_identity: support::policy().ordering_identity,
            last_content_identity: support::identity(60),
            last_artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(
                "page-boundary",
            )
            .map_err(|_error| "artifact id must validate")?,
        },
    );
    let mut foreign_epoch = support::request()?;
    foreign_epoch.continuation = Some(base.clone());
    assert_eq!(
        plan(foreign_epoch, support::policy()),
        Err(Error::StaleContinuation)
    );
    let mut foreign_filters = support::request()?;
    foreign_filters.continuation = Some(neural_stream_memory_ir_query_core::query::Continuation {
        epoch: support::epoch(2),
        filters_identity: support::identity(99),
        ..base.clone()
    });
    assert_eq!(
        plan(foreign_filters, support::policy()),
        Err(Error::StaleContinuation)
    );
    let mut zero_page = support::request()?;
    zero_page.bounds.page_items = 0;
    assert_eq!(
        plan(zero_page, support::policy()),
        Err(Error::InvalidBounds)
    );
    Ok(())
}

// A record starting exactly at the query end does not overlap, and a page that
// exhausts the records is complete rather than truncated.
#[test]
fn touching_intervals_and_full_pages_are_not_truncated() -> support::TestResult {
    use neural_stream_memory_ir_query_core::query::{plan, scan, ExclusionReason};

    let planned =
        plan(support::request()?, support::policy()).map_err(|_error| "query must plan")?;
    let mut touching = support::record(
        "touching-end",
        34,
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
        neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
    )?;
    touching.valid_time.from = planned.filters.valid_time.until;
    touching.valid_time.until = Some(400);
    let page = scan(&planned, vec![touching]).map_err(|_error| "scan must succeed")?;
    assert!(page.records.is_empty());
    assert!(page
        .exclusions
        .iter()
        .any(|item| item.reason == ExclusionReason::Time));

    let mut full = support::request()?;
    full.bounds.page_items = 2;
    full.bounds.total_items = 2;
    let planned = plan(full, support::policy()).map_err(|_error| "query must plan")?;
    let records: Vec<_> = support::records()?
        .into_iter()
        .filter(|record| {
            record.artifact_id.as_str() == "evidence-a"
                || record.artifact_id.as_str() == "episode-c"
        })
        .collect();
    let page = scan(&planned, records).map_err(|_error| "scan must succeed")?;
    assert_eq!(page.records.len(), 2);
    assert!(!page.truncated);
    assert!(page.complete);
    assert!(page.continuation.is_none());
    Ok(())
}

// Family, scope and status exclusions are each reported with their own reason.
#[test]
fn family_scope_and_status_exclusions_are_reported() -> support::TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily;
    use neural_stream_memory_ir_contracts_core::{ArtifactStatus, Sensitivity};
    use neural_stream_memory_ir_query_core::query::{plan, scan, ExclusionReason};

    let planned =
        plan(support::request()?, support::policy()).map_err(|_error| "query must plan")?;
    let outside_family = support::record(
        "outside-family",
        35,
        ArtifactFamily::Hypothesis,
        Sensitivity::Public,
    )?;
    let mut foreign_scope = support::record(
        "foreign-scope",
        36,
        ArtifactFamily::Episode,
        Sensitivity::Public,
    )?;
    foreign_scope.scope = support::text("other-scope")?;
    let mut retired = support::record("retired", 37, ArtifactFamily::Episode, Sensitivity::Public)?;
    retired.status = ArtifactStatus::Superseded;
    let page = scan(&planned, vec![outside_family, foreign_scope, retired])
        .map_err(|_error| "scan must succeed")?;
    assert!(page.records.is_empty());
    for reason in [
        ExclusionReason::Family,
        ExclusionReason::Scope,
        ExclusionReason::Status,
    ] {
        assert!(
            page.exclusions.iter().any(|item| item.reason == reason),
            "missing exclusion {reason:?}"
        );
    }
    Ok(())
}

// The continuation boundary is the last selected record, so a later page never
// repeats it — including when content identities tie and only the artifact id
// distinguishes the records.
#[test]
fn continuations_resume_after_the_last_selected_record() -> support::TestResult {
    use neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily;
    use neural_stream_memory_ir_contracts_core::Sensitivity;
    use neural_stream_memory_ir_query_core::query::{plan, scan};

    let mut first_request = support::request()?;
    first_request.bounds.page_items = 2;
    first_request.bounds.total_items = 8;
    let first_records = vec![
        support::record("alpha", 40, ArtifactFamily::Episode, Sensitivity::Internal)?,
        support::record("beta", 40, ArtifactFamily::Episode, Sensitivity::Internal)?,
        support::record("gamma", 41, ArtifactFamily::Episode, Sensitivity::Internal)?,
    ];
    let first = scan(
        &plan(first_request, support::policy()).map_err(|_error| "query must plan")?,
        first_records,
    )
    .map_err(|_error| "scan must succeed")?;
    assert_eq!(first.records.len(), 2);
    let boundary = first
        .continuation
        .clone()
        .ok_or("a truncated page must continue")?;

    let mut second_request = support::request()?;
    second_request.bounds.page_items = 2;
    second_request.bounds.total_items = 8;
    second_request.continuation = Some(support::continuation(boundary));
    let second_records = vec![
        support::record("alpha", 40, ArtifactFamily::Episode, Sensitivity::Internal)?,
        support::record("beta", 40, ArtifactFamily::Episode, Sensitivity::Internal)?,
        support::record("gamma", 41, ArtifactFamily::Episode, Sensitivity::Internal)?,
    ];
    let second = scan(
        &plan(second_request, support::policy()).map_err(|_error| "query must plan")?,
        second_records,
    )
    .map_err(|_error| "scan must succeed")?;
    let resumed: Vec<_> = second
        .records
        .iter()
        .map(|record| record.artifact_id.as_str())
        .collect();
    assert_eq!(resumed, ["gamma"]);
    Ok(())
}

// Recall binds only an episode-only, field-narrowing proposal; anything wider is
// refused rather than silently planned.
#[test]
fn recall_requires_episode_only_and_field_narrowing_requests() -> support::TestResult {
    use neural_stream_memory_ir_query_core::query::{plan_recall, Error};

    let mut mixed_families = support::recall_request()?;
    mixed_families
        .filters
        .families
        .push(neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence);
    let proposal = support::proposal(
        "task:alpha",
        neural_stream_memory_ir_contracts_core::Sensitivity::Public,
    )?;
    assert_eq!(
        plan_recall(mixed_families, &proposal, support::policy()),
        Err(Error::RecallExpansion)
    );

    let mut widened = support::proposal(
        "task:alpha",
        neural_stream_memory_ir_contracts_core::Sensitivity::Public,
    )?;
    widened
        .fields
        .push(neural_stream_memory_ir_query_core::query::Field::Content);
    assert_eq!(
        plan_recall(support::recall_request()?, &widened, support::policy()),
        Err(Error::RecallExpansion)
    );
    Ok(())
}

// A recall proposal names each field class once, like the request's filter
// sets; a proposal that also widens the request is reported as an expansion.
#[test]
fn recall_proposals_that_repeat_a_field_class_are_refused() -> support::TestResult {
    use neural_stream_memory_ir_contracts_core::Sensitivity;
    use neural_stream_memory_ir_query_core::query::{plan_recall, Error, Field};

    let proposing = |fields: Vec<Field>| -> Result<_, &'static str> {
        let mut proposal = support::proposal("task:alpha", Sensitivity::Public)?;
        proposal.fields = fields;
        Ok(plan_recall(
            support::recall_request()?,
            &proposal,
            support::policy(),
        ))
    };
    for repeated in [
        vec![Field::Identity, Field::Metadata, Field::Identity],
        vec![Field::Identity, Field::Metadata, Field::Metadata],
    ] {
        assert_eq!(proposing(repeated)?, Err(Error::InvalidFilters));
    }

    // Controls: the same field classes once each, or one of them, are admitted
    // and plan the request's own filters.
    for distinct in [
        vec![Field::Identity, Field::Metadata],
        vec![Field::Metadata],
    ] {
        assert_eq!(
            proposing(distinct)?.map(|planned| planned.filters.fields),
            Ok(support::fields())
        );
    }

    assert_eq!(
        proposing(vec![Field::Content, Field::Content])?,
        Err(Error::RecallExpansion)
    );
    Ok(())
}

// The page binding records the exact plan facts and the continuation boundary it
// resumed after.
#[test]
fn page_binding_records_plan_identities_and_the_resume_boundary() -> support::TestResult {
    use neural_stream_memory_ir_query_core::query::{plan, scan, ContinuationDraft};

    let mut request = support::request()?;
    request.continuation = Some(support::continuation(ContinuationDraft {
        epoch: request.epoch,
        policy_identity: request.policy_identity,
        filters_identity: request.filters.identity,
        ordering_identity: support::policy().ordering_identity,
        last_content_identity: support::identity(60),
        last_artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(
            "page-boundary",
        )
        .map_err(|_error| "artifact id must validate")?,
    }));
    let planned = plan(request, support::policy()).map_err(|_error| "query must plan")?;
    let page = scan(&planned, support::records()?).map_err(|_error| "scan must succeed")?;
    assert_eq!(page.binding.epoch, planned.epoch);
    assert_eq!(page.binding.policy_identity, planned.policy_identity);
    assert_eq!(page.binding.filters_identity, planned.filters.identity);
    assert_eq!(page.binding.ordering_identity, planned.ordering_identity);
    assert_eq!(
        page.binding.boundary_content_identity,
        Some(support::identity(60))
    );
    assert_eq!(
        page.binding
            .boundary_artifact_id
            .as_ref()
            .map(neural_stream_memory_ir_contracts_core::ArtifactId::as_str),
        Some("page-boundary")
    );
    Ok(())
}

// The candidate page carries its own binding and eligible count; either
// differing from the authoritative page denies the accelerator.
#[test]
fn a_candidate_page_with_a_foreign_binding_or_count_denies() -> support::TestResult {
    use neural_stream_memory_ir_query_core::query::{
        plan, scan, Candidate, Decision, Fallback, Kind,
    };

    let planned =
        plan(support::request()?, support::policy()).map_err(|_error| "query must plan")?;
    let base = scan(&planned, support::records()?).map_err(|_error| "base scan must succeed")?;
    let exact = Candidate {
        kind: Kind::Index,
        adapter_identity: support::identity(60),
        binding: base.binding.clone(),
        page: base.clone(),
    };
    let mut rebound = exact.clone();
    rebound.page.binding.filters_identity = support::identity(55);
    assert_eq!(
        neural_stream_memory_ir_query_core::query::compare(&base, &rebound),
        Decision::UseAuthoritative(Fallback::BindingMismatch)
    );
    let mut recounted = exact;
    recounted.page.eligible_items = base.eligible_items.saturating_add(1);
    assert_eq!(
        neural_stream_memory_ir_query_core::query::compare(&base, &recounted),
        Decision::UseAuthoritative(Fallback::ResultMismatch)
    );
    Ok(())
}

// An authoritative page bound to an absent identity admits no accelerator,
// even one that reproduces it exactly: the binding cannot match.
#[test]
fn an_authoritative_page_bound_to_an_absent_identity_admits_no_accelerator() -> support::TestResult
{
    use neural_stream_memory_ir_query_core::query::{
        compare, plan, scan, Binding, Candidate, Decision, Fallback, Kind,
    };

    let planned =
        plan(support::request()?, support::policy()).map_err(|_error| "query must plan")?;
    let base = scan(&planned, support::records()?).map_err(|_error| "base scan must succeed")?;
    // The authoritative page under `adjust`ed binding, and a cache candidate
    // that mirrors it exactly.
    let mirrored = |adjust: fn(&mut Binding)| {
        let mut page = base.clone();
        adjust(&mut page.binding);
        let candidate = Candidate {
            kind: Kind::Cache,
            adapter_identity: support::identity(61),
            binding: page.binding.clone(),
            page: page.clone(),
        };
        compare(&page, &candidate)
    };

    // Controls: the planned binding, and a present prior boundary.
    let present_boundary = |binding: &mut Binding| {
        binding.boundary_content_identity = Some(support::identity(60));
        binding.boundary_artifact_id =
            neural_stream_memory_ir_contracts_core::ArtifactId::parse("page-boundary").ok();
    };
    assert_eq!(mirrored(|_binding| {}), Decision::UseCandidate(Kind::Cache));
    assert_eq!(
        mirrored(present_boundary),
        Decision::UseCandidate(Kind::Cache)
    );

    for adjust in [
        (|binding: &mut Binding| binding.epoch = support::epoch(0)) as fn(&mut Binding),
        |binding: &mut Binding| binding.policy_identity = support::identity(0),
        |binding: &mut Binding| binding.filters_identity = support::identity(0),
        |binding: &mut Binding| binding.ordering_identity = support::identity(0),
        |binding: &mut Binding| {
            binding.boundary_content_identity = Some(support::identity(0));
            binding.boundary_artifact_id =
                neural_stream_memory_ir_contracts_core::ArtifactId::parse("page-boundary").ok();
        },
    ] {
        assert_eq!(
            mirrored(adjust),
            Decision::UseAuthoritative(Fallback::BindingMismatch)
        );
    }
    Ok(())
}

// A scan at exactly the declared scan limit is accepted; one more is refused.
#[test]
fn a_scan_at_exactly_the_declared_limit_is_accepted() -> support::TestResult {
    use neural_stream_memory_ir_query_core::query::{plan, scan, Error, Record};

    let mut policy = support::policy();
    policy.max_scan_items = 4;
    policy.max_total_items = 4;
    let mut request = support::request()?;
    request.bounds.total_items = 4;
    request.bounds.page_items = 4;
    let planned = plan(request, policy).map_err(|_error| "exact limit must plan")?;

    let template = support::records()?
        .into_iter()
        .next()
        .ok_or("fixture record")?;
    let records: Vec<Record> = (0..4)
        .map(|index| {
            let mut record = template.clone();
            record.artifact_id =
                neural_stream_memory_ir_contracts_core::ArtifactId::parse(format!("a-{index}"))
                    .unwrap_or_else(|_error| template.artifact_id.clone());
            record.content_identity = support::identity(index + 1);
            record
        })
        .collect();
    let page = scan(&planned, records.clone()).map_err(|_error| "exact limit must scan")?;
    assert_eq!(page.records.len(), 4);

    let mut over = records;
    let mut extra = template;
    extra.artifact_id = neural_stream_memory_ir_contracts_core::ArtifactId::parse("a-extra")
        .unwrap_or_else(|_error| extra.artifact_id.clone());
    extra.content_identity = support::identity(9);
    over.push(extra);
    assert_eq!(scan(&planned, over), Err(Error::ScanLimitExceeded));
    Ok(())
}

// A continuation names its own page and the boundary content; either identity
// being absent makes the continuation stale.
#[test]
fn an_absent_continuation_identity_or_boundary_is_stale() -> support::TestResult {
    use neural_stream_memory_ir_query_core::query::{plan, ContinuationDraft, Error};

    let base = support::request()?;
    let draft = ContinuationDraft {
        epoch: base.epoch,
        policy_identity: base.policy_identity,
        filters_identity: base.filters.identity,
        ordering_identity: support::policy().ordering_identity,
        last_content_identity: support::identity(60),
        last_artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse("boundary")
            .map_err(|_error| "artifact id must validate")?,
    };

    let mut unbound_self = base.clone();
    let mut continuation = support::continuation(draft.clone());
    continuation.identity = support::identity(0);
    unbound_self.continuation = Some(continuation);
    assert_eq!(
        plan(unbound_self, support::policy()),
        Err(Error::StaleContinuation)
    );

    let mut unbound_boundary = base;
    let mut continuation = support::continuation(draft);
    continuation.last_content_identity = support::identity(0);
    unbound_boundary.continuation = Some(continuation);
    assert_eq!(
        plan(unbound_boundary, support::policy()),
        Err(Error::StaleContinuation)
    );
    Ok(())
}

// Filter and authority collections are non-empty and capped by the policy, so a
// wider request than the policy declares is refused.
#[test]
fn filter_and_scope_counts_are_capped_by_the_policy() -> support::TestResult {
    use neural_stream_memory_ir_contracts_core::{contracts::ArtifactFamily, ArtifactStatus};
    use neural_stream_memory_ir_query_core::query::{plan, Error};

    let mut one_family = support::policy();
    one_family.max_families = 1;
    assert_eq!(
        plan(support::request()?, one_family),
        Err(Error::InvalidFilters)
    );

    let mut one_status = support::policy();
    one_status.max_statuses = 1;
    assert_eq!(
        plan(support::request()?, one_status),
        Err(Error::InvalidFilters)
    );

    let mut one_field = support::policy();
    one_field.max_fields = 1;
    assert_eq!(
        plan(support::request()?, one_field),
        Err(Error::InvalidFilters)
    );

    let mut empty_statuses = support::request()?;
    empty_statuses.filters.statuses.clear();
    assert_eq!(
        plan(empty_statuses, support::policy()),
        Err(Error::InvalidFilters)
    );

    let mut one_scope_policy = support::policy();
    one_scope_policy.max_authority_scopes = 1;
    let mut two_scopes = support::request()?;
    let extra = support::text("task:beta")?;
    two_scopes.authority.allowed_scopes.push(extra);
    assert_eq!(
        plan(two_scopes, one_scope_policy),
        Err(Error::AuthorityDenied)
    );

    // A single family and status within the caps still plans.
    let mut narrow = support::request()?;
    narrow.filters.families = vec![ArtifactFamily::Episode];
    narrow.filters.statuses = vec![ArtifactStatus::Active];
    assert!(plan(narrow, support::policy()).is_ok());
    Ok(())
}

// Authority admission binds the principal, the observation window (inclusive at
// the grant instant, exclusive at expiry), a present decision identity, the read
// right, and every requested field.
#[test]
fn authority_binds_principal_window_decision_right_and_fields() -> support::TestResult {
    use neural_stream_memory_ir_query_core::query::{plan, Error, Field};

    let mut foreign_principal = support::request()?;
    foreign_principal.authority.principal_identity = support::identity(12);
    assert_eq!(
        plan(foreign_principal, support::policy()),
        Err(Error::AuthorityExpired)
    );

    let mut early = support::request()?;
    early.current_time = Some(99);
    let mut expired = support::request()?;
    expired.current_time = Some(200);
    for offered in [early, expired] {
        assert_eq!(
            plan(offered, support::policy()),
            Err(Error::AuthorityExpired)
        );
    }
    let mut at_grant = support::request()?;
    at_grant.current_time = Some(100);
    assert!(plan(at_grant, support::policy()).is_ok());

    let mut anonymous = support::request()?;
    anonymous.authority.decision_identity = support::identity(0);
    assert_eq!(
        plan(anonymous, support::policy()),
        Err(Error::AuthorityExpired)
    );

    let mut unreadable = support::request()?;
    unreadable.authority.can_read = false;
    assert_eq!(
        plan(unreadable, support::policy()),
        Err(Error::AuthorityDenied)
    );

    let mut unfielded = support::request()?;
    unfielded
        .authority
        .allowed_fields
        .retain(|field| *field != Field::Metadata);
    assert_eq!(
        plan(unfielded, support::policy()),
        Err(Error::AuthorityDenied)
    );
    Ok(())
}

// The policy identity must match the request, and every declared collection and
// page bound must be positive.
#[test]
fn mismatched_or_zero_policy_limits_are_refused() -> support::TestResult {
    use neural_stream_memory_ir_query_core::query::{plan, Error};

    let mut foreign = support::request()?;
    foreign.policy_identity = support::identity(41);
    assert_eq!(
        plan(foreign, support::policy()),
        Err(Error::PolicyIdentityMismatch)
    );

    for adjust in [
        (|policy: &mut neural_stream_memory_ir_query_core::query::Policy| {
            policy.max_page_items = 0;
        }) as fn(&mut neural_stream_memory_ir_query_core::query::Policy),
        |policy: &mut neural_stream_memory_ir_query_core::query::Policy| {
            policy.max_total_items = 0;
        },
        |policy: &mut neural_stream_memory_ir_query_core::query::Policy| {
            policy.max_authority_scopes = 0;
        },
        |policy: &mut neural_stream_memory_ir_query_core::query::Policy| {
            policy.max_families = 0;
        },
        |policy: &mut neural_stream_memory_ir_query_core::query::Policy| {
            policy.max_statuses = 0;
        },
        |policy: &mut neural_stream_memory_ir_query_core::query::Policy| {
            policy.max_fields = 0;
        },
    ] {
        let mut policy = support::policy();
        adjust(&mut policy);
        assert_eq!(plan(support::request()?, policy), Err(Error::InvalidPolicy));
    }
    Ok(())
}

// A zero filter identity names no content-bound filter, and a zero total declares an
// empty result window; each is refused before planning.
#[test]
fn zero_filter_identity_and_zero_total_are_refused() -> support::TestResult {
    use neural_stream_memory_ir_query_core::query::{plan, Error};

    let mut zero_filter_identity = support::request()?;
    zero_filter_identity.filters.identity = support::identity(0);
    assert_eq!(
        plan(zero_filter_identity, support::policy()),
        Err(Error::MissingIdentity)
    );

    let mut zero_total = support::request()?;
    zero_total.bounds.total_items = 0;
    assert_eq!(
        plan(zero_total, support::policy()),
        Err(Error::InvalidBounds)
    );
    Ok(())
}

// The authority's allowed scopes must contain the scope the query asks for, not
// merely be a well-formed non-empty list.
#[test]
fn a_query_scope_outside_the_granted_scopes_is_denied() -> support::TestResult {
    use neural_stream_memory_ir_query_core::query::{plan, Error};

    let mut request = support::request()?;
    request.filters.scope = support::text("task:other")?;
    assert_eq!(
        plan(request, support::policy()),
        Err(Error::AuthorityDenied)
    );

    let mut narrowed = support::policy();
    narrowed.max_authority_scopes = 1;
    let mut two_scopes = support::request()?;
    two_scopes
        .authority
        .allowed_scopes
        .push(support::text("task:other")?);
    assert_eq!(plan(two_scopes, narrowed), Err(Error::AuthorityDenied));
    Ok(())
}
