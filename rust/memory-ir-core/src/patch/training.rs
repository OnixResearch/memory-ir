/// Admit one immutable memory-diff corpus with family-disjoint splits.
pub fn admit_corpus(draft: super::CorpusDraft) -> Result<super::Corpus, super::PatchError> {
    // The absent digest names no corpus, so an admitted corpus must carry a
    // reviewed identity even when every example is complete.
    super::validation::validate_identity(draft.identity.content_identity(), "corpus")?;
    if draft.examples.len() < 3 || draft.examples.len() > 128 {
        return Err(super::PatchError::InvalidCount {
            field: "corpus-examples",
        });
    }
    validate_examples(&draft.examples)?;
    validate_family_splits(&draft.examples)?;
    if !draft
        .examples
        .iter()
        .any(|example| example.is_counterexample)
    {
        return Err(super::PatchError::CorpusInvalid);
    }
    debug_assert!(draft
        .examples
        .iter()
        .any(|example| { example.split == super::DatasetSplit::Final }));
    debug_assert!(draft
        .examples
        .iter()
        .any(|example| example.is_counterexample));
    Ok(super::Corpus::admitted(draft.identity, draft.examples))
}

/// Return only examples visible in the requested phase.
pub fn examples_for_phase(
    corpus: &super::Corpus,
    phase: super::EvaluationPhase,
) -> Result<alloc::vec::Vec<&super::CorpusExample>, super::PatchError> {
    let examples: alloc::vec::Vec<_> = corpus
        .examples()
        .iter()
        .filter(|example| split_visible(example.split, phase))
        .collect();
    if examples.is_empty() {
        return Err(super::PatchError::FinalDataUnavailable);
    }
    if phase != super::EvaluationPhase::Final
        && examples
            .iter()
            .any(|example| example.split == super::DatasetSplit::Final)
    {
        return Err(super::PatchError::FinalDataUnavailable);
    }
    Ok(examples)
}

fn validate_examples(examples: &[super::CorpusExample]) -> Result<(), super::PatchError> {
    let mut identities = alloc::vec::Vec::with_capacity(examples.len());
    for example in examples {
        validate_example(example)?;
        if identities.contains(&example.identity) {
            return Err(super::PatchError::CorpusInvalid);
        }
        identities.push(example.identity);
    }
    Ok(())
}

pub fn validate_example(example: &super::CorpusExample) -> Result<(), super::PatchError> {
    let required = [
        example.identity,
        example.family.content_identity(),
        example.memory_before.content_identity(),
        example.memory_after.content_identity(),
        example.patch_oracle.content_identity(),
        example.compiler.content_identity(),
        example.policy,
    ];
    let has_invalid_required = required
        .iter()
        .any(|identity| identity.digest_bytes() == [0; 32]);
    let is_event_count_invalid = example.events.is_empty() || example.events.len() > 128;
    let has_invalid_event = example
        .events
        .iter()
        .any(|identity| identity.digest_bytes() == [0; 32]);
    if has_invalid_required || is_event_count_invalid {
        return Err(super::PatchError::CorpusInvalid);
    }
    if has_duplicate(&example.events) || has_invalid_event {
        return Err(super::PatchError::CorpusInvalid);
    }
    debug_assert!(!example.events.is_empty());
    debug_assert!(example.events.len() <= 128);
    validate_trajectories(&example.trajectories)
}

pub fn validate_trajectories(
    trajectories: &[super::IncidentTrajectory],
) -> Result<(), super::PatchError> {
    let is_count_invalid = trajectories.len() < 2 || trajectories.len() > 64;
    let has_success = trajectories.iter().any(|trajectory| trajectory.succeeded);
    let has_failure = trajectories.iter().any(|trajectory| !trajectory.succeeded);
    let has_invalid_identity = trajectories
        .iter()
        .any(|trajectory| trajectory.identity.digest_bytes() == [0; 32]);
    if is_count_invalid || !has_success || !has_failure {
        return Err(super::PatchError::CorpusInvalid);
    }
    if has_invalid_identity {
        return Err(super::PatchError::CorpusInvalid);
    }
    let identities: alloc::vec::Vec<_> = trajectories
        .iter()
        .map(|trajectory| trajectory.identity)
        .collect();
    if has_duplicate(&identities) {
        return Err(super::PatchError::CorpusInvalid);
    }
    debug_assert!(has_success);
    debug_assert!(has_failure);
    Ok(())
}

pub fn validate_family_splits(examples: &[super::CorpusExample]) -> Result<(), super::PatchError> {
    for (index, left) in examples.iter().enumerate() {
        if examples[index.saturating_add(1)..]
            .iter()
            .any(|right| right.family == left.family && right.split != left.split)
        {
            return Err(super::PatchError::FamilyLeakage);
        }
    }
    let has_each_split = [
        super::DatasetSplit::Development,
        super::DatasetSplit::Selection,
        super::DatasetSplit::Final,
    ]
    .iter()
    .all(|split| examples.iter().any(|example| example.split == *split));
    if !has_each_split {
        return Err(super::PatchError::CorpusInvalid);
    }
    debug_assert!(examples.len() >= 3);
    debug_assert!(has_each_split);
    Ok(())
}

pub fn split_visible(split: super::DatasetSplit, phase: super::EvaluationPhase) -> bool {
    if phase == super::EvaluationPhase::Development {
        return split == super::DatasetSplit::Development;
    }
    if phase == super::EvaluationPhase::Selection {
        return split != super::DatasetSplit::Final;
    }
    true
}

fn has_duplicate<T: Eq>(values: &[T]) -> bool {
    values
        .iter()
        .enumerate()
        .any(|(index, value)| values[index.saturating_add(1)..].contains(value))
}
