/// Validate the exact epoch and both policy contexts before any query port call:
/// the query plan, and the image policy, budget, authority and task progress,
/// without candidates.
pub fn prepare(
    request: super::model::Request,
) -> Result<super::model::Prepared, super::model::Error> {
    let Some(epoch) = request.epoch else {
        return Err(super::model::Error::MissingEpoch);
    };
    if epoch.content_identity().digest_bytes() == [0; 32] {
        return Err(super::model::Error::MissingEpoch);
    }
    if request.query.epoch != epoch {
        return Err(super::model::Error::EpochMismatch);
    }
    let query_time = request
        .query
        .current_time
        .ok_or(super::model::Error::BoundaryMismatch)?;
    let image = &request.image;
    let is_same_principal = image.principal_identity == request.query.principal_identity
        && image.authority.principal_identity == request.query.principal_identity;
    let is_same_time =
        image.current_time == request.query.current_time && request.as_of_record_time <= query_time;
    let is_same_scope = image.task.scope == request.query.filters.scope
        && image.authority.allowed_scopes.contains(&image.task.scope)
        && image
            .authority
            .allowed_scopes
            .iter()
            .all(|scope| request.query.authority.allowed_scopes.contains(scope));
    let is_narrow_sensitivity =
        image.authority.sensitivity_ceiling <= request.query.filters.sensitivity_ceiling;
    let is_request_bound = is_same_principal && is_same_time;
    let is_authority_narrow = is_same_scope && is_narrow_sensitivity;
    if !is_request_bound || !is_authority_narrow {
        return Err(super::model::Error::BoundaryMismatch);
    }
    let is_link_authorized = image.authority.can_link
        && image.authority.observed_at <= query_time
        && query_time < image.authority.valid_until;
    let is_image_policy_bound = image.policy_identity == request.image_policy.identity;
    if !is_link_authorized || !is_image_policy_bound {
        return Err(super::model::Error::BoundaryMismatch);
    }
    let query_plan =
        neural_stream_memory_ir_query_core::query::plan(request.query, request.query_policy)
            .map_err(super::model::Error::Query)?;
    validate_image_context(&request.image, request.image_policy)?;
    debug_assert_eq!(query_plan.epoch, epoch);
    debug_assert_eq!(
        query_plan.principal_identity,
        request.image.principal_identity
    );
    Ok(super::model::Prepared {
        query_plan,
        image: request.image,
        image_policy: request.image_policy,
        as_of_record_time: request.as_of_record_time,
    })
}

/// Run the accepted image admission over the request without its candidates,
/// so the image policy, budget, authority and task progress are refused before
/// the query port is called. Candidates are admitted only against the returned
/// page.
fn validate_image_context(
    image: &neural_stream_memory_ir_image_core::image::Request,
    policy: neural_stream_memory_ir_image_core::image::Policy,
) -> Result<(), super::model::Error> {
    let context = neural_stream_memory_ir_image_core::image::Request {
        task: image.task.clone(),
        principal_identity: image.principal_identity,
        authority: image.authority.clone(),
        current_time: image.current_time,
        candidates: alloc::vec::Vec::new(),
        budget: image.budget,
        policy_identity: image.policy_identity,
    };
    neural_stream_memory_ir_image_core::image::plan(context, policy)
        .map(|_| ())
        .map_err(super::model::Error::Image)
}

/// Admit typed candidates in exactly the query page's stable record order
/// through the existing image policy. Candidates not in page order are rejected
/// rather than matched or reordered before image admission and ranking.
///
/// A page supplied directly to this pure function is only checked for internal
/// consistency (its binding, counts, scan bound, prior boundary and distinct
/// exclusions), not scan authenticity. The shell obtains it via `query::execute`.
pub fn complete(
    prepared: super::model::Prepared,
    page: neural_stream_memory_ir_query_core::query::Page,
) -> Result<super::model::Plan, super::model::Error> {
    let binding = &page.binding;
    let query = &prepared.query_plan;
    let is_snapshot_bound = binding.epoch == query.epoch
        && binding.policy_identity == query.policy_identity
        && binding.filters_identity == query.filters.identity
        && binding.ordering_identity == query.ordering_identity;
    let is_prior_content_bound = binding.boundary_content_identity
        == query
            .continuation
            .as_ref()
            .map(|value| value.last_content_identity);
    let is_prior_artifact_bound = binding.boundary_artifact_id.as_ref()
        == query
            .continuation
            .as_ref()
            .map(|value| &value.last_artifact_id);
    let is_page_bound = is_snapshot_bound && is_prior_content_bound && is_prior_artifact_bound;
    let is_page_state_consistent = !page.truncated || !page.complete;
    if !is_page_bound || !is_page_state_consistent || !is_scan_consistent(&page, query) {
        return Err(super::model::Error::PageMismatch);
    }
    debug_assert_eq!(binding.epoch, query.epoch);
    let image_request = &prepared.image;
    let is_count_exact = page.records.len() == image_request.candidates.len();
    let is_count_bounded = page.records.len() <= usize::from(query.bounds.page_items)
        && image_request.candidates.len() <= usize::from(prepared.image_policy.max_candidates);
    let is_ordered = !page.records.windows(2).any(|pair| {
        (pair[0].content_identity, &pair[0].artifact_id)
            >= (pair[1].content_identity, &pair[1].artifact_id)
    });
    if !is_count_exact || !is_count_bounded || !is_ordered {
        return Err(super::model::Error::CandidateMismatch);
    }
    debug_assert!(page.records.len() <= usize::from(query.bounds.page_items));
    for (record, candidate) in page.records.iter().zip(&image_request.candidates) {
        let is_identity_exact = candidate.artifact_id == record.artifact_id
            && candidate.content_identity == record.content_identity;
        let is_metadata_exact = candidate.family == record.family
            && candidate.status == record.status
            && candidate.scope == record.scope
            && candidate.sensitivity == record.sensitivity
            && candidate.valid_time == record.valid_time;
        if !is_identity_exact || !is_metadata_exact {
            return Err(super::model::Error::CandidateMismatch);
        }
    }
    let (image, selected_dependencies) = selected_image(prepared.image, prepared.image_policy)?;
    Ok(super::model::Plan {
        epoch: prepared.query_plan.epoch,
        as_of_record_time: prepared.as_of_record_time,
        valid_time: prepared.query_plan.filters.valid_time,
        query: prepared.query_plan,
        query_exclusions: page.exclusions,
        query_records: page.records,
        selected_dependencies,
        query_truncated: page.truncated,
        query_complete: page.complete,
        image,
    })
}

/// The page reads as one scan of distinct records under this plan: it is
/// consistent on its own, and its eligible and excluded rows fit the scan bound.
fn is_scan_consistent(
    page: &neural_stream_memory_ir_query_core::query::Page,
    query: &neural_stream_memory_ir_query_core::query::Plan,
) -> bool {
    let is_scan_bounded = u32::try_from(page.exclusions.len())
        .ok()
        .and_then(|excluded| page.eligible_items.checked_add(excluded))
        .is_some_and(|scanned| scanned <= query.max_scan_items);
    is_scan_bounded && is_page_consistent(page)
}

/// The page alone reads as one scan of distinct records: its binding names no
/// absent epoch, policy, filters or ordering identity, eligible items count
/// every returned record and equal them on a complete page, every record
/// follows the page's prior boundary, which names both of its identities, its
/// content identity not the absent one, or neither, and each exclusion names
/// an artifact scanned only once. The lineage validators require it of their
/// pages as well.
pub(super) fn is_page_consistent(page: &neural_stream_memory_ir_query_core::query::Page) -> bool {
    let binding = &page.binding;
    let is_binding_present = [
        binding.epoch.content_identity(),
        binding.policy_identity,
        binding.filters_identity,
        binding.ordering_identity,
    ]
    .iter()
    .all(|identity| identity.digest_bytes() != [0; 32]);
    let is_count_consistent = u32::try_from(page.records.len()).is_ok_and(|returned| {
        returned <= page.eligible_items && (!page.complete || returned == page.eligible_items)
    });
    let is_after_boundary = match (
        binding.boundary_content_identity,
        &binding.boundary_artifact_id,
    ) {
        (Some(content), Some(artifact)) if content.digest_bytes() != [0; 32] => page
            .records
            .iter()
            .all(|record| (record.content_identity, &record.artifact_id) > (content, artifact)),
        (None, None) => true,
        _ => false,
    };
    if !is_binding_present || !is_count_consistent || !is_after_boundary {
        return false;
    }
    let mut scanned: alloc::collections::BTreeSet<_> = page
        .records
        .iter()
        .map(|record| &record.artifact_id)
        .collect();
    page.exclusions
        .iter()
        .all(|exclusion| scanned.insert(&exclusion.artifact_id))
}

type Dependencies = alloc::vec::Vec<(
    neural_stream_memory_ir_contracts_core::ArtifactId,
    alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ArtifactId>,
)>;

fn selected_image(
    request: neural_stream_memory_ir_image_core::image::Request,
    policy: neural_stream_memory_ir_image_core::image::Policy,
) -> Result<
    (
        neural_stream_memory_ir_image_core::image::Plan,
        Dependencies,
    ),
    super::model::Error,
> {
    let dependencies: Dependencies = request
        .candidates
        .iter()
        .map(|candidate| {
            (
                candidate.artifact_id.clone(),
                candidate.dependencies.clone(),
            )
        })
        .collect();
    let image = neural_stream_memory_ir_image_core::image::plan(request, policy)
        .map_err(super::model::Error::Image)?;
    let selected = dependencies
        .into_iter()
        .filter(|(artifact, _)| {
            image
                .selected
                .iter()
                .any(|item| &item.artifact_id == artifact)
        })
        .collect::<Dependencies>();
    debug_assert_eq!(selected.len(), image.selected.len());
    debug_assert!(selected.iter().all(|(artifact, _)| image
        .selected
        .iter()
        .any(|item| &item.artifact_id == artifact)));
    Ok((image, selected))
}
