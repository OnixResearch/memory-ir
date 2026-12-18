//! Task memory image planning over the observed query page.

fn text(
    value: &str,
) -> Result<neural_stream_memory_ir_contracts_core::contracts::DomainText, super::super::Error> {
    neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("pilot", value)
        .map_err(|_error| super::super::Error::Fixture("domain text"))
}

/// Frozen image policy.
pub(super) const fn policy() -> neural_stream_memory_ir_image_core::image::Policy {
    neural_stream_memory_ir_image_core::image::Policy {
        identity: super::super::id(0x66),
        ordering_identity: super::super::id(0x67),
        max_candidates: 16,
        max_authority_scopes: 4,
        max_dependencies: 8,
        max_provenance: 8,
        minimum_relevance_ppm: 100,
        derive_views: true,
    }
}

fn candidate(
    record: &neural_stream_memory_ir_query_core::query::Record,
    results: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> neural_stream_memory_ir_image_core::image::Candidate {
    let is_claim = record.family
        == neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim;
    debug_assert!(!super::super::is_zero(results));
    debug_assert!(!super::super::is_zero(record.content_identity));
    neural_stream_memory_ir_image_core::image::Candidate {
        artifact_id: record.artifact_id.clone(),
        content_identity: record.content_identity,
        family: record.family,
        scope: record.scope.clone(),
        valid_time: record.valid_time,
        status: record.status,
        sensitivity: record.sensitivity,
        conflict: neural_stream_memory_ir_image_core::image::ConflictState::Resolved,
        use_authorized: true,
        use_class: if is_claim {
            neural_stream_memory_ir_image_core::image::Use::Belief
        } else {
            neural_stream_memory_ir_image_core::image::Use::Experience
        },
        topic_identity: super::super::bind(
            "neural-stream.pilot-topic.v1",
            &[record.content_identity],
        ),
        relevance_ppm: if is_claim { 900_000 } else { 500_000 },
        context_tokens: 40,
        dependencies: Vec::new(),
        provenance: vec![results],
    }
}

/// Build the image request for the observed query page.
///
/// # Errors
///
/// Returns a fixture error when frozen text fails validation.
pub(super) fn request(
    records: &[neural_stream_memory_ir_query_core::query::Record],
    results: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<neural_stream_memory_ir_image_core::image::Request, super::super::Error> {
    let scope = text(super::super::simulator::runtime::SCOPE)?;
    debug_assert!(!super::super::is_zero(results));
    debug_assert!(records.iter().all(|record| record.scope == scope));
    Ok(neural_stream_memory_ir_image_core::image::Request {
        task: neural_stream_memory_ir_image_core::image::TaskState {
            task_identity: super::super::id(0x70),
            state_identity: super::super::id(0x71),
            scope: scope.clone(),
            progress: vec![neural_stream_memory_ir_image_core::image::ProgressItem {
                identity: super::super::id(0x72),
                state: text("pilot-pending")?,
                complete: false,
                provenance: vec![super::super::id(0x73)],
            }],
        },
        principal_identity: super::super::id(0x61),
        authority: neural_stream_memory_ir_image_core::image::AuthorityFacts {
            decision_identity: super::super::id(0x69),
            principal_identity: super::super::id(0x61),
            can_link: true,
            allowed_scopes: vec![scope],
            sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
            observed_at: 100,
            valid_until: 200,
        },
        current_time: Some(110),
        candidates: records
            .iter()
            .map(|record| candidate(record, results))
            .collect(),
        budget: neural_stream_memory_ir_image_core::image::Budget {
            artifact_items: 8,
            context_tokens: 400,
            belief_items: 4,
            experience_items: 4,
            progress_items: 1,
        },
        policy_identity: super::super::id(0x66),
    })
}

/// Plan the ephemeral task image from the observed query page.
pub(super) fn assemble(run: &mut super::Run) -> Result<super::Step, super::super::Error> {
    let results = run
        .context
        .results
        .ok_or(super::super::Error::Fixture("query results"))?;
    let mut input = request(&run.context.records, results)?;
    if run.control == super::Control::StalePolicy {
        input.policy_identity = super::super::id(0x68);
    }
    let plan = match neural_stream_memory_ir_image_core::image::plan(input, policy()) {
        Ok(plan) => plan,
        Err(error) => return Ok(super::Step::Denied(format!("image:{error:?}"))),
    };
    let selected = plan
        .selected
        .iter()
        .map(|item| item.content_identity)
        .collect::<Vec<_>>();
    debug_assert!(plan.ephemeral);
    debug_assert!(!plan.effect_authority);
    let output = super::super::bind("neural-stream.pilot-image.v1", &selected);
    let detail = format!(
        "selected={} belief={} experience={}",
        plan.selected.len(),
        plan.views.belief.len(),
        plan.views.experience.len()
    );
    let authority = plan.authority_decision_identity;
    run.context.image = Some(plan);
    Ok(super::observed(
        [results, output, policy().identity, authority],
        detail,
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    // A newly planned progress item is incomplete until an observed transition completes it.
    fn request_marks_progress_incomplete() -> Result<(), super::super::super::Error> {
        let request = super::request(&[], super::super::super::id(0x41))?;
        assert!(!request.task.progress[0].complete);
        Ok(())
    }
}
