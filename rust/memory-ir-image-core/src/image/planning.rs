#[derive(Clone, Copy)]
struct Usage {
    artifacts: usize,
    context_tokens: u32,
    belief: usize,
    experience: usize,
}

/// Build one deterministic ephemeral task-memory image plan.
pub fn plan(
    input: super::model::Request,
    policy: super::model::Policy,
) -> Result<super::model::Plan, super::issue::Error> {
    let current_time_secs = super::checks::request(&input, policy)?;
    let mut exclusions = alloc::vec::Vec::with_capacity(input.candidates.len());
    let mut eligible = alloc::collections::BTreeSet::new();
    for candidate in &input.candidates {
        if let Some(reason) =
            super::checks::admission_reason(&input, candidate, policy, current_time_secs)
        {
            exclusions.push(super::model::Exclusion {
                artifact_id: candidate.artifact_id.clone(),
                reason,
            });
        } else {
            eligible.insert(candidate.artifact_id.clone());
        }
    }
    let edge_bound = if eligible.is_empty() {
        Some(0)
    } else {
        input
            .candidates
            .iter()
            .try_fold(input.candidates.len(), |count, candidate| {
                count.checked_add(candidate.dependencies.len())
            })
    };
    let mut order: alloc::vec::Vec<usize> = (0..input.candidates.len()).collect();
    order.sort_by(|left, right| rank(&input.candidates[*left], &input.candidates[*right]));
    let mut selected_ids = alloc::collections::BTreeSet::new();
    let mut selected = alloc::vec::Vec::with_capacity(input.candidates.len());
    let mut usage = Usage {
        artifacts: 0,
        context_tokens: 0,
        belief: 0,
        experience: 0,
    };
    for index in order {
        select_root(SelectInput {
            index,
            edge_bound,
            request: &input,
            eligible: &eligible,
            selected_ids: &mut selected_ids,
            selected: &mut selected,
            exclusions: &mut exclusions,
            usage: &mut usage,
        })?;
    }
    exclusions.sort_by(|left, right| left.artifact_id.cmp(&right.artifact_id));
    let views = super::views::derive(&input, &selected, policy)?;
    debug_assert_eq!(selected.len(), selected_ids.len());
    debug_assert!(selected.len() <= usize::from(input.budget.artifact_items));
    Ok(super::model::Plan {
        task_identity: input.task.task_identity,
        state_identity: input.task.state_identity,
        principal_identity: input.principal_identity,
        authority_decision_identity: input.authority.decision_identity,
        policy_identity: input.policy_identity,
        ordering_identity: policy.ordering_identity,
        selected,
        exclusions,
        views,
        context_tokens: usage.context_tokens,
        ephemeral: true,
        effect_authority: false,
    })
}

struct SelectInput<'a> {
    index: usize,
    edge_bound: Option<usize>,
    request: &'a super::model::Request,
    eligible: &'a alloc::collections::BTreeSet<neural_stream_memory_ir_contracts_core::ArtifactId>,
    selected_ids:
        &'a mut alloc::collections::BTreeSet<neural_stream_memory_ir_contracts_core::ArtifactId>,
    selected: &'a mut alloc::vec::Vec<super::model::Selected>,
    exclusions: &'a mut alloc::vec::Vec<super::model::Exclusion>,
    usage: &'a mut Usage,
}

fn select_root(input: SelectInput<'_>) -> Result<(), super::issue::Error> {
    debug_assert!(input.index < input.request.candidates.len());
    let candidate = &input.request.candidates[input.index];
    debug_assert!(!candidate.provenance.is_empty());
    if !input.eligible.contains(&candidate.artifact_id)
        || input.selected_ids.contains(&candidate.artifact_id)
    {
        return Ok(());
    }
    let Some(bundle) = super::dependency::bundle(
        input.index,
        input.edge_bound,
        &input.request.candidates,
        input.eligible,
        input.selected_ids,
    ) else {
        input.exclusions.push(super::model::Exclusion {
            artifact_id: candidate.artifact_id.clone(),
            reason: super::model::ExclusionReason::UnmetDependency,
        });
        return Ok(());
    };
    if !fits(&bundle, input.request, input.selected_ids, input.usage)? {
        input.exclusions.push(super::model::Exclusion {
            artifact_id: candidate.artifact_id.clone(),
            reason: super::model::ExclusionReason::Budget,
        });
        return Ok(());
    }
    for bundle_index in bundle {
        let item = &input.request.candidates[bundle_index];
        if input.selected_ids.insert(item.artifact_id.clone()) {
            *input.usage = charge(item, *input.usage)?;
            input.selected.push(selected(item));
        }
    }
    Ok(())
}

fn fits(
    bundle: &[usize],
    request: &super::model::Request,
    selected: &alloc::collections::BTreeSet<neural_stream_memory_ir_contracts_core::ArtifactId>,
    usage: &Usage,
) -> Result<bool, super::issue::Error> {
    let mut added_artifacts = 0_usize;
    let mut added_tokens = 0_u32;
    let mut added_belief = 0_usize;
    let mut added_experience = 0_usize;
    for index in bundle {
        let candidate = &request.candidates[*index];
        if selected.contains(&candidate.artifact_id) {
            continue;
        }
        added_artifacts = added_artifacts.saturating_add(1);
        added_tokens = added_tokens
            .checked_add(candidate.context_tokens)
            .ok_or(super::issue::Error::BudgetOverflow)?;
        if candidate.use_class == super::model::Use::Experience {
            added_experience = added_experience.saturating_add(1);
        } else {
            added_belief = added_belief.saturating_add(1);
        }
    }
    let is_artifact_fit = usage.artifacts.saturating_add(added_artifacts)
        <= usize::from(request.budget.artifact_items);
    let is_token_fit = usage
        .context_tokens
        .checked_add(added_tokens)
        .is_some_and(|value| value <= request.budget.context_tokens);
    let is_belief_fit =
        usage.belief.saturating_add(added_belief) <= usize::from(request.budget.belief_items);
    let is_experience_fit = usage.experience.saturating_add(added_experience)
        <= usize::from(request.budget.experience_items);
    let is_primary_budget_fit = is_artifact_fit && is_token_fit;
    let is_view_budget_fit = is_belief_fit && is_experience_fit;
    debug_assert!(added_artifacts <= bundle.len());
    debug_assert!(added_belief.saturating_add(added_experience) <= added_artifacts);
    Ok(is_primary_budget_fit && is_view_budget_fit)
}

fn charge(
    candidate: &super::model::Candidate,
    mut usage: Usage,
) -> Result<Usage, super::issue::Error> {
    usage.artifacts = usage.artifacts.saturating_add(1);
    usage.context_tokens = usage
        .context_tokens
        .checked_add(candidate.context_tokens)
        .ok_or(super::issue::Error::BudgetOverflow)?;
    if candidate.use_class == super::model::Use::Experience {
        usage.experience = usage.experience.saturating_add(1);
    } else {
        usage.belief = usage.belief.saturating_add(1);
    }
    Ok(usage)
}

fn selected(candidate: &super::model::Candidate) -> super::model::Selected {
    let mut provenance = candidate.provenance.clone();
    provenance.sort_unstable();
    debug_assert!(provenance.windows(2).all(|pair| pair[0] < pair[1]));
    super::model::Selected {
        artifact_id: candidate.artifact_id.clone(),
        content_identity: candidate.content_identity,
        family: candidate.family,
        use_class: candidate.use_class,
        context_tokens: candidate.context_tokens,
        provenance,
    }
}

fn rank(left: &super::model::Candidate, right: &super::model::Candidate) -> core::cmp::Ordering {
    right
        .relevance_ppm
        .cmp(&left.relevance_ppm)
        .then_with(|| left.content_identity.cmp(&right.content_identity))
        .then_with(|| left.artifact_id.cmp(&right.artifact_id))
}
