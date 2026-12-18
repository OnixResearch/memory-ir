// Admitted corpora contain every split, and non-final visibility excludes Final, so both empty
// development/selection results and a non-final result containing Final are unreachable.
#[test]
fn corpus_freezes_complete_diffs_and_hides_final_families() -> crate::support::TestResult {
    let corpus = neural_stream_memory_ir_core::patch::admit_corpus(corpus_draft())?;
    let development = neural_stream_memory_ir_core::patch::examples_for_phase(
        &corpus,
        neural_stream_memory_ir_core::patch::EvaluationPhase::Development,
    )?;
    let selection = neural_stream_memory_ir_core::patch::examples_for_phase(
        &corpus,
        neural_stream_memory_ir_core::patch::EvaluationPhase::Selection,
    )?;
    let final_examples = neural_stream_memory_ir_core::patch::examples_for_phase(
        &corpus,
        neural_stream_memory_ir_core::patch::EvaluationPhase::Final,
    )?;
    assert_eq!(development.len(), 1);
    assert_eq!(selection.len(), 2);
    assert_eq!(final_examples.len(), 3);
    assert!(development
        .iter()
        .all(|example| example.split != neural_stream_memory_ir_core::patch::DatasetSplit::Final));
    Ok(())
}

#[test]
fn incident_family_leakage_and_incomplete_examples_fail_closed() {
    let mut leaked = corpus_draft();
    leaked.examples[2].family = leaked.examples[0].family;
    assert_eq!(
        neural_stream_memory_ir_core::patch::admit_corpus(leaked),
        Err(neural_stream_memory_ir_core::patch::PatchError::FamilyLeakage)
    );

    let mut incomplete = corpus_draft();
    incomplete.examples[1]
        .trajectories
        .retain(|row| row.succeeded);
    assert_eq!(
        neural_stream_memory_ir_core::patch::admit_corpus(incomplete),
        Err(neural_stream_memory_ir_core::patch::PatchError::CorpusInvalid)
    );
}

pub fn corpus_draft() -> neural_stream_memory_ir_core::patch::CorpusDraft {
    neural_stream_memory_ir_core::patch::CorpusDraft {
        identity: neural_stream_memory_ir_core::patch::CorpusIdentity::from_content(
            crate::support::id(70),
        ),
        examples: vec![
            example(ExampleSeed {
                split: neural_stream_memory_ir_core::patch::DatasetSplit::Development,
                family_byte: 71,
                base_byte: 80,
                is_counterexample: false,
            }),
            example(ExampleSeed {
                split: neural_stream_memory_ir_core::patch::DatasetSplit::Selection,
                family_byte: 72,
                base_byte: 90,
                is_counterexample: true,
            }),
            example(ExampleSeed {
                split: neural_stream_memory_ir_core::patch::DatasetSplit::Final,
                family_byte: 73,
                base_byte: 100,
                is_counterexample: false,
            }),
        ],
    }
}

#[derive(Clone, Copy)]
struct ExampleSeed {
    split: neural_stream_memory_ir_core::patch::DatasetSplit,
    family_byte: u8,
    base_byte: u8,
    is_counterexample: bool,
}

fn example(seed: ExampleSeed) -> neural_stream_memory_ir_core::patch::CorpusExample {
    neural_stream_memory_ir_core::patch::CorpusExample {
        identity: crate::support::id(seed.base_byte),
        family: neural_stream_memory_ir_core::patch::FamilyIdentity::from_content(
            crate::support::id(seed.family_byte),
        ),
        split: seed.split,
        memory_before: neural_stream_memory_ir_core::patch::SnapshotIdentity::from_content(
            crate::support::id(seed.base_byte.saturating_add(1)),
        ),
        events: vec![crate::support::id(seed.base_byte.saturating_add(2))],
        trajectories: vec![
            neural_stream_memory_ir_core::patch::IncidentTrajectory {
                identity: crate::support::id(seed.base_byte.saturating_add(3)),
                succeeded: true,
            },
            neural_stream_memory_ir_core::patch::IncidentTrajectory {
                identity: crate::support::id(seed.base_byte.saturating_add(4)),
                succeeded: false,
            },
        ],
        memory_after: neural_stream_memory_ir_core::patch::SnapshotIdentity::from_content(
            crate::support::id(seed.base_byte.saturating_add(5)),
        ),
        patch_oracle: neural_stream_memory_ir_core::patch::ProposalIdentity::from_content(
            crate::support::id(seed.base_byte.saturating_add(6)),
        ),
        trust: neural_stream_memory_ir_core::patch::TrustLabel::Reviewed,
        compiler: neural_stream_memory_ir_core::patch::CompilerIdentity::from_content(
            crate::support::id(3),
        ),
        policy: crate::support::id(4),
        is_counterexample: seed.is_counterexample,
    }
}

// A corpus is only admitted under a reviewed identity; the absent digest names
// no corpus even when every example and split is complete.
#[test]
fn absent_corpus_identity_is_refused() {
    let mut unnamed = corpus_draft();
    unnamed.identity =
        neural_stream_memory_ir_core::patch::CorpusIdentity::from_content(crate::support::id(0));
    assert_eq!(
        neural_stream_memory_ir_core::patch::admit_corpus(unnamed),
        Err(neural_stream_memory_ir_core::patch::PatchError::InvalidIdentity { field: "corpus" })
    );
}

// A corpus is at least three examples, contains a counterexample, and every
// example carries a present identity and at least one unique event.
#[test]
fn corpus_size_counterexample_and_example_facts_fail_closed() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::patch::{admit_corpus, PatchError};

    let mut too_small = corpus_draft();
    too_small.examples.truncate(2);
    assert_eq!(
        admit_corpus(too_small),
        Err(PatchError::InvalidCount {
            field: "corpus-examples"
        })
    );

    let mut no_counterexample = corpus_draft();
    for example in &mut no_counterexample.examples {
        example.is_counterexample = false;
    }
    assert_eq!(
        admit_corpus(no_counterexample),
        Err(PatchError::CorpusInvalid)
    );

    let mut unnamed_example = corpus_draft();
    unnamed_example.examples[0].identity = crate::support::id(0);
    assert_eq!(
        admit_corpus(unnamed_example),
        Err(PatchError::CorpusInvalid)
    );

    let mut eventless = corpus_draft();
    eventless.examples[0].events.clear();
    assert_eq!(admit_corpus(eventless), Err(PatchError::CorpusInvalid));

    let mut repeated_events = corpus_draft();
    let mut anonymous_event = corpus_draft();
    anonymous_event.examples[0].events = vec![crate::support::id(0)];
    assert_eq!(
        admit_corpus(anonymous_event),
        Err(PatchError::CorpusInvalid)
    );

    let first_event = repeated_events.examples[0].events[0];
    repeated_events.examples[0].events.push(first_event);
    assert_eq!(
        admit_corpus(repeated_events),
        Err(PatchError::CorpusInvalid)
    );
    Ok(())
}

// Example and trajectory identities are present and distinct, and the corpus
// covers every split; dropping any one split refuses it.
#[test]
fn corpus_identities_trajectories_and_splits_fail_closed() {
    use neural_stream_memory_ir_core::patch::{admit_corpus, DatasetSplit, PatchError};

    let mut repeated_example = corpus_draft();
    repeated_example.examples[1].identity = repeated_example.examples[0].identity;
    assert_eq!(
        admit_corpus(repeated_example),
        Err(PatchError::CorpusInvalid)
    );

    let mut anonymous_trajectory = corpus_draft();
    anonymous_trajectory.examples[0].trajectories[0].identity = crate::support::id(0);
    assert_eq!(
        admit_corpus(anonymous_trajectory),
        Err(PatchError::CorpusInvalid)
    );

    let mut repeated_trajectory = corpus_draft();
    let first = repeated_trajectory.examples[0].trajectories[0].identity;
    repeated_trajectory.examples[0].trajectories[1].identity = first;
    assert_eq!(
        admit_corpus(repeated_trajectory),
        Err(PatchError::CorpusInvalid)
    );

    for (index, replacement) in [
        (0, DatasetSplit::Selection),
        (1, DatasetSplit::Final),
        (2, DatasetSplit::Development),
    ] {
        let mut uncovered = corpus_draft();
        uncovered.examples[index].split = replacement;
        assert_eq!(
            admit_corpus(uncovered),
            Err(PatchError::CorpusInvalid),
            "example {index} moved to {replacement:?}"
        );
    }
}

// Event admission accepts 128 distinct events and refuses the first excess.
#[test]
fn event_count_limit_is_inclusive() {
    use neural_stream_memory_ir_core::patch::{admit_corpus, PatchError};

    let mut at_limit = corpus_draft();
    at_limit.examples[0].events = (1..=128_u8).map(crate::support::id).collect();
    assert!(admit_corpus(at_limit.clone()).is_ok());

    at_limit.examples[0].events.push(crate::support::id(129));
    assert_eq!(admit_corpus(at_limit), Err(PatchError::CorpusInvalid));
}

// A family may repeat within one split without constituting cross-split leakage.
#[test]
fn same_family_repeats_are_allowed_within_one_split() {
    use neural_stream_memory_ir_core::patch::{admit_corpus, DatasetSplit};

    let mut draft = corpus_draft();
    let mut repeated = example(ExampleSeed {
        split: DatasetSplit::Development,
        family_byte: 71,
        base_byte: 110,
        is_counterexample: false,
    });
    repeated.family = draft.examples[0].family;
    draft.examples.push(repeated);
    assert!(admit_corpus(draft).is_ok());
}

// Corpus admission accepts exactly 128 examples and refuses the first excess.
#[test]
fn corpus_maximum_is_inclusive() {
    use neural_stream_memory_ir_core::patch::{admit_corpus, PatchError};

    let mut at_limit = corpus_draft();
    at_limit.examples.extend((0..125_u8).map(|offset| {
        example(ExampleSeed {
            split: match offset % 3 {
                0 => neural_stream_memory_ir_core::patch::DatasetSplit::Development,
                1 => neural_stream_memory_ir_core::patch::DatasetSplit::Selection,
                _ => neural_stream_memory_ir_core::patch::DatasetSplit::Final,
            },
            family_byte: offset.wrapping_add(120),
            base_byte: offset.wrapping_add(110),
            is_counterexample: false,
        })
    }));
    assert_eq!(at_limit.examples.len(), 128);
    assert!(admit_corpus(at_limit.clone()).is_ok());
    at_limit.examples.push(example(ExampleSeed {
        split: neural_stream_memory_ir_core::patch::DatasetSplit::Development,
        family_byte: 246,
        base_byte: 236,
        is_counterexample: false,
    }));
    assert_eq!(
        admit_corpus(at_limit),
        Err(PatchError::InvalidCount {
            field: "corpus-examples"
        })
    );
}

// Trajectory admission accepts 64 mixed outcomes and rejects excess count,
// missing success, and missing failure as distinct rules.
#[test]
fn trajectory_count_and_both_outcome_classes_are_required() {
    use neural_stream_memory_ir_core::patch::{admit_corpus, IncidentTrajectory, PatchError};

    let trajectories = |count: u8, succeeded: bool| {
        (1..=count)
            .map(|identity| IncidentTrajectory {
                identity: crate::support::id(identity),
                succeeded,
            })
            .collect::<Vec<_>>()
    };
    let mut at_limit = trajectories(64, true);
    at_limit[63].succeeded = false;
    let mut accepted = corpus_draft();
    accepted.examples[0].trajectories = at_limit;
    assert!(admit_corpus(accepted).is_ok());

    let mut over_limit = trajectories(65, true);
    over_limit[64].succeeded = false;
    let mut count_invalid = corpus_draft();
    count_invalid.examples[0].trajectories = over_limit;
    assert_eq!(admit_corpus(count_invalid), Err(PatchError::CorpusInvalid));
    let mut missing_success = corpus_draft();
    missing_success.examples[0].trajectories = trajectories(2, false);
    assert_eq!(
        admit_corpus(missing_success),
        Err(PatchError::CorpusInvalid)
    );
    let mut missing_failure = corpus_draft();
    missing_failure.examples[0].trajectories = trajectories(2, true);
    assert_eq!(
        admit_corpus(missing_failure),
        Err(PatchError::CorpusInvalid)
    );
}
