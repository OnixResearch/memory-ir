mod admission;
mod continuation;
mod coverage;
mod generation;
#[path = "admission/invalidation.rs"]
mod invalidation;
mod lineage;
mod support;
#[path = "coverage/zoom.rs"]
mod zoom;

fn page() -> support::Fixture<neural_stream_memory_ir_query_core::query::Page> {
    let request = support::request()?;
    let plan =
        neural_stream_memory_ir_query_core::query::plan(request.query, support::query_policy())
            .map_err(|_| "fixture query plan")?;
    neural_stream_memory_ir_query_core::query::scan(&plan, support::records()?)
        .map_err(|_| "fixture scan")
}

// r[verify summary_zoom.boundary.ambient_current_repository_is_requested]
#[test]
fn explicit_epoch_and_current_authority_precede_any_page() -> support::TestResult {
    let mut missing = support::request()?;
    missing.epoch = None;
    let mut zero = support::request()?;
    zero.epoch = Some(support::epoch(0));
    let mut wrong = support::request()?;
    wrong.epoch = Some(support::epoch(9));
    let mut expired = support::request()?;
    expired.query.authority.valid_until = 50;
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::prepare(missing),
        Err(neural_stream_memory_ir_core::summary_zoom::Error::MissingEpoch)
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::prepare(zero),
        Err(neural_stream_memory_ir_core::summary_zoom::Error::MissingEpoch)
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::prepare(wrong),
        Err(neural_stream_memory_ir_core::summary_zoom::Error::EpochMismatch)
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::prepare(expired),
        Err(neural_stream_memory_ir_core::summary_zoom::Error::Query(
            neural_stream_memory_ir_query_core::query::Error::AuthorityExpired
        ))
    );
    Ok(())
}

// r[verify summary_zoom.boundary.explicit_inputs_are_replayed]
#[test]
fn identical_values_replay_selected_and_excluded_candidates() -> support::TestResult {
    let first = neural_stream_memory_ir_core::summary_zoom::complete(
        neural_stream_memory_ir_core::summary_zoom::prepare(support::request()?)
            .map_err(|_| "prepare")?,
        page()?,
    )
    .map_err(|_| "complete")?;
    let second = neural_stream_memory_ir_core::summary_zoom::complete(
        neural_stream_memory_ir_core::summary_zoom::prepare(support::request()?)
            .map_err(|_| "prepare")?,
        page()?,
    )
    .map_err(|_| "complete")?;
    assert_eq!(first, second);
    assert_eq!(first.epoch, support::epoch(2));
    assert_eq!(first.as_of_record_time, 45);
    assert_eq!(first.valid_time, support::time());
    assert!(first.query_complete);
    assert!(!first.query_truncated);
    assert_eq!(first.image.selected.len(), 1);
    assert_eq!(first.image.selected[0].artifact_id.as_str(), "source-a");
    assert_eq!(first.image.exclusions.len(), 1);
    assert_eq!(
        first.image.exclusions[0].reason,
        neural_stream_memory_ir_image_core::image::ExclusionReason::Conflict
    );
    Ok(())
}

// r[verify summary_zoom.boundary.explicit_inputs_are_replayed]
#[test]
fn candidate_membership_must_match_query_page() -> support::TestResult {
    let mut extra = support::request()?;
    extra
        .image
        .candidates
        .push(extra.image.candidates[0].clone());
    let prepared =
        neural_stream_memory_ir_core::summary_zoom::prepare(extra).map_err(|_| "prepare")?;
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::complete(prepared, page()?),
        Err(neural_stream_memory_ir_core::summary_zoom::Error::CandidateMismatch)
    );
    let mut missing = support::request()?;
    missing.image.candidates.pop();
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::complete(
            neural_stream_memory_ir_core::summary_zoom::prepare(missing).map_err(|_| "prepare")?,
            page()?,
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::Error::CandidateMismatch)
    );
    let mut duplicate = support::request()?;
    duplicate.image.candidates[1] = duplicate.image.candidates[0].clone();
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::complete(
            neural_stream_memory_ir_core::summary_zoom::prepare(duplicate)
                .map_err(|_| "prepare")?,
            page()?,
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::Error::CandidateMismatch)
    );
    Ok(())
}

// r[verify summary_zoom.boundary.explicit_inputs_are_replayed]
#[test]
fn candidate_order_must_match_query_page() -> support::TestResult {
    let mut swapped = support::request()?;
    swapped.image.candidates.swap(0, 1);
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::complete(
            neural_stream_memory_ir_core::summary_zoom::prepare(swapped).map_err(|_| "prepare")?,
            page()?,
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::Error::CandidateMismatch)
    );
    let mut forged_duplicate = page()?;
    forged_duplicate.records[1] = forged_duplicate.records[0].clone();
    let mut matching_duplicates = support::request()?;
    matching_duplicates.image.candidates[1] = matching_duplicates.image.candidates[0].clone();
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::complete(
            neural_stream_memory_ir_core::summary_zoom::prepare(matching_duplicates)
                .map_err(|_| "prepare")?,
            forged_duplicate,
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::Error::CandidateMismatch)
    );
    let mut forged_order = page()?;
    forged_order.records.swap(0, 1);
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::complete(
            neural_stream_memory_ir_core::summary_zoom::prepare(support::request()?)
                .map_err(|_| "prepare")?,
            forged_order,
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::Error::CandidateMismatch)
    );
    Ok(())
}

// r[verify summary_zoom.boundary.explicit_inputs_are_replayed]
#[test]
fn candidate_metadata_must_match_query_page() -> support::TestResult {
    let mut metadata = support::request()?;
    metadata.image.candidates[0].content_identity = support::id(99);
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::complete(
            neural_stream_memory_ir_core::summary_zoom::prepare(metadata).map_err(|_| "prepare")?,
            page()?,
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::Error::CandidateMismatch)
    );
    let mut status = support::request()?;
    status.image.candidates[0].status =
        neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted;
    let mut scope = support::request()?;
    scope.image.candidates[0].scope =
        neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("fixture", "other")
            .map_err(|_| "scope")?;
    let mut sensitivity = support::request()?;
    sensitivity.image.candidates[0].sensitivity =
        neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    let mut valid_time = support::request()?;
    valid_time.image.candidates[0].valid_time.until = Some(79);
    for request in [status, scope, sensitivity, valid_time] {
        assert_eq!(
            neural_stream_memory_ir_core::summary_zoom::complete(
                neural_stream_memory_ir_core::summary_zoom::prepare(request)
                    .map_err(|_| "prepare")?,
                page()?,
            ),
            Err(neural_stream_memory_ir_core::summary_zoom::Error::CandidateMismatch)
        );
    }
    Ok(())
}

// r[verify summary_zoom.boundary.explicit_inputs_are_replayed]
#[test]
fn page_binding_and_partial_coverage_must_be_explicit() -> support::TestResult {
    let mut page = page()?;
    page.binding.epoch = support::epoch(90);
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::complete(
            neural_stream_memory_ir_core::summary_zoom::prepare(support::request()?)
                .map_err(|_| "prepare")?,
            page,
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::Error::PageMismatch)
    );
    let mut partial = support::request()?;
    partial.query.bounds.page_items = 1;
    partial
        .image
        .candidates
        .retain(|candidate| candidate.artifact_id.as_str() == "source-a");
    let query_plan = neural_stream_memory_ir_query_core::query::plan(
        partial.query.clone(),
        support::query_policy(),
    )
    .map_err(|_| "partial query")?;
    let page = neural_stream_memory_ir_query_core::query::scan(&query_plan, support::records()?)
        .map_err(|_| "partial scan")?;
    let plan = neural_stream_memory_ir_core::summary_zoom::complete(
        neural_stream_memory_ir_core::summary_zoom::prepare(partial).map_err(|_| "prepare")?,
        page,
    )
    .map_err(|_| "partial complete")?;
    assert!(plan.query_truncated);
    assert!(!plan.query_complete);
    assert_eq!(plan.image.selected.len(), 1);
    Ok(())
}

// r[verify summary_zoom.boundary.ambient_current_repository_is_requested]
#[test]
fn query_to_image_principal_scope_and_time_cannot_expand() -> support::TestResult {
    let mut principal = support::request()?;
    principal.image.principal_identity = support::id(99);
    let mut time = support::request()?;
    time.as_of_record_time = 51;
    let mut scope = support::request()?;
    scope.image.task.scope =
        neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("fixture", "other")
            .map_err(|_| "scope")?;
    let mut sensitivity = support::request()?;
    sensitivity.image.authority.sensitivity_ceiling =
        neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    let mut authority_scope = support::request()?;
    authority_scope.image.authority.allowed_scopes.push(
        neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("fixture", "other")
            .map_err(|_| "scope")?,
    );
    assert!(matches!(
        neural_stream_memory_ir_core::summary_zoom::prepare(principal),
        Err(neural_stream_memory_ir_core::summary_zoom::Error::BoundaryMismatch)
    ));
    assert!(matches!(
        neural_stream_memory_ir_core::summary_zoom::prepare(time),
        Err(neural_stream_memory_ir_core::summary_zoom::Error::BoundaryMismatch)
    ));
    assert!(matches!(
        neural_stream_memory_ir_core::summary_zoom::prepare(scope),
        Err(neural_stream_memory_ir_core::summary_zoom::Error::BoundaryMismatch)
    ));
    assert!(matches!(
        neural_stream_memory_ir_core::summary_zoom::prepare(sensitivity),
        Err(neural_stream_memory_ir_core::summary_zoom::Error::BoundaryMismatch)
    ));
    assert!(matches!(
        neural_stream_memory_ir_core::summary_zoom::prepare(authority_scope),
        Err(neural_stream_memory_ir_core::summary_zoom::Error::BoundaryMismatch)
    ));
    Ok(())
}

// Image principal, current time, and linking observation bind to the query instant.
#[test]
fn image_authority_principal_time_and_observation_must_match_query() -> support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::{prepare, Error};

    let mut authority_principal = support::request()?;
    authority_principal.image.authority.principal_identity = support::id(99);
    assert_eq!(prepare(authority_principal), Err(Error::BoundaryMismatch));

    let mut image_time = support::request()?;
    image_time.image.current_time = Some(49);
    assert_eq!(prepare(image_time), Err(Error::BoundaryMismatch));

    let mut future_authority = support::request()?;
    future_authority.image.authority.observed_at = 51;
    assert_eq!(prepare(future_authority), Err(Error::BoundaryMismatch));
    Ok(())
}

// The query instant itself is included by record cutoff and authority freshness.
#[test]
fn planning_accepts_exact_record_and_authority_instants() -> support::TestResult {
    let mut at_record_cutoff = support::request()?;
    at_record_cutoff.as_of_record_time = 50;
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::complete(
            neural_stream_memory_ir_core::summary_zoom::prepare(at_record_cutoff)
                .map_err(|_| "prepare")?,
            page()?,
        )
        .map(|plan| plan.as_of_record_time),
        Ok(50)
    );

    let mut authority_at_instant = support::request()?;
    authority_at_instant.image.authority.observed_at = 50;
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::complete(
            neural_stream_memory_ir_core::summary_zoom::prepare(authority_at_instant)
                .map_err(|_| "prepare")?,
            page()?,
        )
        .map(|plan| plan.query_records.len()),
        Ok(2)
    );
    Ok(())
}

// Scope equality, membership, and scope-set narrowing fail independently.
#[test]
fn image_scope_binding_rejects_each_independent_expansion() -> support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::{prepare, Error};

    let other =
        neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("fixture", "other")
            .map_err(|_| "scope")?;
    let mut task_scope = support::request()?;
    task_scope.image.task.scope = other.clone();
    task_scope.image.authority.allowed_scopes = vec![other.clone()];
    task_scope
        .query
        .authority
        .allowed_scopes
        .push(other.clone());
    assert_eq!(prepare(task_scope), Err(Error::BoundaryMismatch));

    let mut absent_scope = support::request()?;
    absent_scope.image.authority.allowed_scopes.clear();
    assert_eq!(prepare(absent_scope), Err(Error::BoundaryMismatch));

    // The task scope remains allowed; only the image authority's extra scope
    // lies outside the query authority's existing set.
    let mut broad_authority = support::request()?;
    broad_authority.image.authority.allowed_scopes.push(other);
    assert_eq!(prepare(broad_authority), Err(Error::BoundaryMismatch));
    Ok(())
}

// Page bindings include each independent policy identity and prior content boundary.
#[test]
fn planning_binds_policy_filter_order_and_prior_content() -> support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::{complete, prepare, Error};

    let mut wrong_policy = page()?;
    wrong_policy.binding.policy_identity = support::id(99);
    assert_eq!(
        complete(
            prepare(support::request()?).map_err(|_| "prepare")?,
            wrong_policy
        ),
        Err(Error::PageMismatch)
    );

    let mut wrong_filters = page()?;
    wrong_filters.binding.filters_identity = support::id(99);
    assert_eq!(
        complete(
            prepare(support::request()?).map_err(|_| "prepare")?,
            wrong_filters
        ),
        Err(Error::PageMismatch)
    );

    let mut wrong_ordering = page()?;
    wrong_ordering.binding.ordering_identity = support::id(99);
    assert_eq!(
        complete(
            prepare(support::request()?).map_err(|_| "prepare")?,
            wrong_ordering
        ),
        Err(Error::PageMismatch)
    );

    let mut request = support::request()?;
    request.query.continuation = Some(neural_stream_memory_ir_query_core::query::Continuation {
        identity: support::id(70),
        epoch: support::epoch(2),
        policy_identity: support::id(40),
        filters_identity: support::id(5),
        ordering_identity: support::id(41),
        last_content_identity: support::id(10),
        last_artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse("source-prior")
            .map_err(|_| "prior artifact")?,
    });
    let query = neural_stream_memory_ir_query_core::query::plan(
        request.query.clone(),
        support::query_policy(),
    )
    .map_err(|_| "query plan")?;
    let mut wrong_prior_content =
        neural_stream_memory_ir_query_core::query::scan(&query, support::records()?)
            .map_err(|_| "scan")?;
    wrong_prior_content.binding.boundary_content_identity = Some(support::id(99));
    assert_eq!(
        complete(
            prepare(request).map_err(|_| "prepare")?,
            wrong_prior_content,
        ),
        Err(Error::PageMismatch)
    );
    Ok(())
}

// Candidate identity and family are checked separately against their page row.
#[test]
fn planning_rejects_candidate_identity_and_family_drift() -> support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::{complete, prepare, Error};

    let mut wrong_artifact = support::request()?;
    wrong_artifact.image.candidates[0].artifact_id =
        support::record("unbound-artifact", 99)?.artifact_id;
    assert_eq!(
        complete(prepare(wrong_artifact).map_err(|_| "prepare")?, page()?,),
        Err(Error::CandidateMismatch)
    );

    let mut wrong_family = support::request()?;
    wrong_family.image.candidates[0].family =
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence;
    assert_eq!(
        complete(prepare(wrong_family).map_err(|_| "prepare")?, page()?),
        Err(Error::CandidateMismatch)
    );
    Ok(())
}

// The candidate-count cap is enforced even when the query page and image roster agree.
#[test]
fn planning_refuses_matching_candidate_rosters_over_the_image_cap() -> support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::{complete, prepare, Error};

    let mut request = support::request()?;
    let extra = support::record("source-c", 13)?;
    let mut candidate = request.image.candidates[0].clone();
    candidate.artifact_id = extra.artifact_id.clone();
    candidate.content_identity = extra.content_identity;
    request.image.candidates.push(candidate);
    request.query.bounds.page_items = 3;
    request.query.bounds.total_items = 3;
    request.query_policy.max_page_items = 3;
    request.query_policy.max_total_items = 3;
    request.query_policy.max_scan_items = 3;
    request.image.budget.artifact_items = 3;
    request.image.budget.context_tokens = 75;
    request.image.budget.experience_items = 3;

    let query = neural_stream_memory_ir_query_core::query::plan(
        request.query.clone(),
        request.query_policy,
    )
    .map_err(|_| "query plan")?;
    let mut records = support::records()?;
    records.push(extra);
    let page =
        neural_stream_memory_ir_query_core::query::scan(&query, records).map_err(|_| "scan")?;
    assert_eq!(page.records.len(), 3);
    assert_eq!(request.image.candidates.len(), 3);
    assert_eq!(
        complete(prepare(request).map_err(|_| "prepare")?, page),
        Err(Error::CandidateMismatch)
    );
    Ok(())
}
#[path = "admission/storage.rs"]
mod storage;
// r[verify summary_zoom_prospective.typed_length_stop_is_counted_but_never_admitted]
#[test]
fn length_stop_is_incorrect_and_cannot_pass_a_control() {
    let stop = neural_stream_memory_ir_core::summary_zoom::evaluation::ModelCompletion::Stop;
    let length = neural_stream_memory_ir_core::summary_zoom::evaluation::ModelCompletion::Length;

    assert_eq!(
        stop.disposition(false),
        neural_stream_memory_ir_core::summary_zoom::evaluation::CandidateDisposition::Validate,
    );
    assert_eq!(
        length.disposition(false),
        neural_stream_memory_ir_core::summary_zoom::evaluation::CandidateDisposition::Incorrect {
            control_pass: true
        },
    );
    assert_eq!(
        length.disposition(true),
        neural_stream_memory_ir_core::summary_zoom::evaluation::CandidateDisposition::Incorrect {
            control_pass: false
        },
    );
}

// Link authority, the image policy binding, page-state consistency, the candidate
// bound and the coarse visibility gate each fail closed on their own.
#[test]
fn link_authority_binding_and_partial_visibility_fail_closed() -> support::TestResult {
    use neural_stream_memory_ir_contracts_core::ContentIdentity;
    use neural_stream_memory_ir_core::summary_zoom::{complete, coverage, prepare, Error};

    let mut cannot_link = support::request()?;
    cannot_link.image.authority.can_link = false;
    assert_eq!(prepare(cannot_link).err(), Some(Error::BoundaryMismatch));

    let mut expired = support::request()?;
    expired.image.authority.valid_until = 50;
    assert_eq!(prepare(expired).err(), Some(Error::BoundaryMismatch));

    let mut foreign_policy = support::request()?;
    foreign_policy.image.policy_identity = ContentIdentity::from_digest([77; 32]);
    assert_eq!(prepare(foreign_policy).err(), Some(Error::BoundaryMismatch));

    // A page that claims to be both truncated and complete cannot be admitted.
    let mut truncated_request = support::request()?;
    truncated_request.query.bounds.page_items = 1;
    let truncated_plan = neural_stream_memory_ir_query_core::query::plan(
        truncated_request.query.clone(),
        support::query_policy(),
    )
    .map_err(|_| "plan")?;
    let mut truncated_page =
        neural_stream_memory_ir_query_core::query::scan(&truncated_plan, support::records()?)
            .map_err(|_| "scan")?;
    assert!(truncated_page.truncated);
    truncated_page.complete = true;
    assert_eq!(
        complete(
            prepare(truncated_request).map_err(|_| "prepare")?,
            truncated_page,
        )
        .err(),
        Some(Error::PageMismatch)
    );

    // The same two records planned under a one-item page exceed the page bound.
    let wide_request = support::request()?;
    let wide_plan = neural_stream_memory_ir_query_core::query::plan(
        wide_request.query.clone(),
        support::query_policy(),
    )
    .map_err(|_| "plan")?;
    let wide_page =
        neural_stream_memory_ir_query_core::query::scan(&wide_plan, support::records()?)
            .map_err(|_| "scan")?;
    let mut narrow_request = support::request()?;
    narrow_request.query.bounds.page_items = 1;
    assert_eq!(
        complete(prepare(narrow_request).map_err(|_| "prepare")?, wide_page,).err(),
        Some(Error::CandidateMismatch)
    );

    // The coarse view must also hide an incomplete query even when the projection
    // itself covered every supplied span.
    let base = complete(
        prepare(support::request()?).map_err(|_| "prepare")?,
        neural_stream_memory_ir_query_core::query::scan(
            &neural_stream_memory_ir_query_core::query::plan(
                support::request()?.query,
                support::query_policy(),
            )
            .map_err(|_| "plan")?,
            support::records()?,
        )
        .map_err(|_| "scan")?,
    )
    .map_err(|_| "complete")?;
    let leaves: Vec<coverage::Input> = base
        .query_records
        .iter()
        .map(|record| coverage::Input {
            artifact: record.artifact_id.clone(),
            leaf: Some(neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                child: support::id(record.content_identity.digest_bytes()[0].saturating_add(40)),
                source: record.content_identity,
                start_bytes: 0,
                end_bytes: 5,
                chronology: 10,
            }),
        })
        .collect();
    let spans = coverage::plan(
        &base,
        &leaves,
        coverage::Bounds {
            depth_count: 2,
            fanout_count: 2,
            leaf_count: 2,
            context_tokens: 50,
            total_work_count: 8,
        },
    )
    .map_err(|_| "coverage plan")?;
    let mut query_truncated = spans.clone();
    query_truncated.query_truncated = true;
    assert_eq!(
        coverage::visibility(&query_truncated),
        coverage::Visibility::Unavailable
    );
    assert_eq!(
        coverage::visibility(&spans),
        coverage::Visibility::Available
    );
    Ok(())
}

// A page's counts agree with its records before they are trusted: eligible
// items cover every returned record and equal them on a complete page, and
// eligible items plus exclusions fit the plan's scan bound.
#[test]
fn page_counts_must_agree_with_its_records() -> support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::{complete, prepare, Error, Request};
    use neural_stream_memory_ir_query_core::query::{Exclusion, ExclusionReason, Page};

    let decide = |request: &Request, page: Page| -> support::Fixture<Result<bool, Error>> {
        Ok(
            complete(prepare(request.clone()).map_err(|_| "prepare")?, page)
                .map(|plan| plan.query_complete),
        )
    };
    // Four scanned rows are admitted, so only the changed count is wrong.
    let mut wide = support::request()?;
    wide.query_policy.max_scan_items = 4;
    assert_eq!(decide(&wide, page()?)?, Ok(true));

    let mut uncounted = page()?;
    uncounted.eligible_items = 3;
    assert_eq!(decide(&wide, uncounted.clone())?, Err(Error::PageMismatch));
    // A truncated page may count more eligible records than it returns.
    uncounted.truncated = true;
    uncounted.complete = false;
    assert_eq!(decide(&wide, uncounted.clone())?, Ok(false));
    uncounted.eligible_items = 1;
    assert_eq!(decide(&wide, uncounted)?, Err(Error::PageMismatch));

    let hidden = Exclusion {
        artifact_id: support::record("hidden", 55)?.artifact_id,
        reason: ExclusionReason::Sensitivity,
    };
    let mut excluded = page()?;
    excluded.exclusions.push(hidden.clone());
    assert_eq!(decide(&wide, excluded.clone())?, Ok(true));
    assert_eq!(
        decide(&support::request()?, excluded)?,
        Err(Error::PageMismatch)
    );

    // One returned record, two eligible and one excluded: three rows scanned.
    let mut partial = support::request()?;
    partial.query.bounds.page_items = 1;
    partial
        .image
        .candidates
        .retain(|candidate| candidate.artifact_id.as_str() == "source-a");
    let query = neural_stream_memory_ir_query_core::query::plan(
        partial.query.clone(),
        support::query_policy(),
    )
    .map_err(|_| "partial query")?;
    let mut truncated =
        neural_stream_memory_ir_query_core::query::scan(&query, support::records()?)
            .map_err(|_| "partial scan")?;
    assert_eq!((truncated.records.len(), truncated.eligible_items), (1, 2));
    truncated.exclusions.push(hidden);
    assert_eq!(
        decide(&partial, truncated.clone())?,
        Err(Error::PageMismatch)
    );
    partial.query_policy.max_scan_items = 3;
    assert_eq!(decide(&partial, truncated)?, Ok(false));
    Ok(())
}

// Every exclusion names a scanned artifact once and never one the page also
// returns, as a scan of distinct records produces.
#[test]
fn page_exclusions_name_distinct_unreturned_artifacts() -> support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::{complete, prepare, Error};
    use neural_stream_memory_ir_query_core::query::{Exclusion, ExclusionReason};

    let mut request = support::request()?;
    request.query_policy.max_scan_items = 4;
    let excluded = |reason: ExclusionReason, name: &str| -> support::Fixture<Exclusion> {
        Ok(Exclusion {
            artifact_id: support::record(name, 55)?.artifact_id,
            reason,
        })
    };
    let hidden = excluded(ExclusionReason::Sensitivity, "hidden")?;
    let cases = [
        (vec![hidden.clone()], Ok(true)),
        (
            vec![hidden.clone(), hidden.clone()],
            Err(Error::PageMismatch),
        ),
        (
            vec![hidden, excluded(ExclusionReason::Scope, "hidden")?],
            Err(Error::PageMismatch),
        ),
        (
            vec![excluded(ExclusionReason::Sensitivity, "source-a")?],
            Err(Error::PageMismatch),
        ),
        (
            vec![excluded(ExclusionReason::Status, "source-b")?],
            Err(Error::PageMismatch),
        ),
    ];
    for (exclusions, expected) in cases {
        let mut page = page()?;
        page.exclusions = exclusions;
        assert_eq!(
            complete(prepare(request.clone()).map_err(|_| "prepare")?, page)
                .map(|plan| plan.query_complete),
            expected
        );
    }
    Ok(())
}

// The image policy, budget, authority and task progress are admitted before
// any query port call, so a request the image linker would refuse never
// reaches a scan. Its candidates are still matched against the returned page
// afterwards.
#[test]
fn image_request_is_admitted_before_any_query_port_call() -> support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::{prepare, Error};
    use neural_stream_memory_ir_image_core::image::Error as ImageError;

    let epoch_of = |request| prepare(request).map(|prepared| prepared.query_plan().epoch);
    assert_eq!(epoch_of(support::request()?), Ok(support::epoch(2)));

    let absent = support::id(0);
    // The request and its policy agree on the absent identity.
    let mut policy = support::request()?;
    policy.image.policy_identity = absent;
    policy.image_policy.identity = absent;
    let mut ordering = support::request()?;
    ordering.image_policy.ordering_identity = absent;
    let mut relevance = support::request()?;
    relevance.image_policy.minimum_relevance_ppm = 1_000_001;
    let mut budget = support::request()?;
    budget.image.budget.context_tokens = 0;
    let mut decision = support::request()?;
    decision.image.authority.decision_identity = absent;
    let mut task = support::request()?;
    task.image.task.task_identity = absent;
    // A pending progress item with an identity and provenance is admitted.
    let mut progress = support::request()?;
    progress.image.task.progress = vec![neural_stream_memory_ir_image_core::image::ProgressItem {
        identity: support::id(90),
        state: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
            "fixture", "pending",
        )
        .map_err(|_| "progress state")?,
        complete: false,
        provenance: vec![support::id(91)],
    }];
    assert_eq!(epoch_of(progress.clone()), Ok(support::epoch(2)));
    let mut unnamed = progress.clone();
    unnamed.image.task.progress[0].identity = absent;
    let mut unsourced = progress;
    unsourced.image.task.progress[0].provenance.clear();
    for (request, refusal) in [
        (policy, ImageError::InvalidBounds),
        (ordering, ImageError::InvalidBounds),
        (relevance, ImageError::InvalidBounds),
        (budget, ImageError::InvalidBounds),
        (decision, ImageError::AuthorityDenied),
        (task, ImageError::AuthorityDenied),
        (unnamed, ImageError::InvalidInput),
        (unsourced, ImageError::InvalidInput),
    ] {
        assert_eq!(epoch_of(request), Err(Error::Image(refusal)));
    }
    Ok(())
}
