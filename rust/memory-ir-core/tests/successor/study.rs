#[test]
fn actual_compiler_counts_work_and_keeps_memory_separate_from_answers(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    let task = neural_stream_memory_ir_core::successor::study::task(0, 1)?;
    let naive = neural_stream_memory_ir_core::successor::study::compile(
        neural_stream_memory_ir_core::successor::study::Program {
            retrieval: 0,
            proposal: 0,
        },
        &task.input,
    )?;
    let trusted = neural_stream_memory_ir_core::successor::study::compile(
        neural_stream_memory_ir_core::successor::study::Program {
            retrieval: 1,
            proposal: 0,
        },
        &task.input,
    )?;
    assert_ne!(naive.memory, trusted.memory);
    assert_eq!(naive.answer, trusted.answer);
    assert_eq!(naive.examinations, 4);
    assert_eq!(trusted.memory, task.expected);
    let conflict = neural_stream_memory_ir_core::successor::study::task(0, 3)?;
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::compile(
            neural_stream_memory_ir_core::successor::study::Program {
                retrieval: 2,
                proposal: 0
            },
            &conflict.input
        )?
        .memory,
        None
    );
    Ok(())
}

// Evidence lists admit the exact maximum and reject the first oversized list.
#[test]
fn compiler_record_count_boundary_is_pinned() {
    use neural_stream_memory_ir_core::successor::study::{compile, Input, Program, Record};
    use neural_stream_memory_ir_core::successor::Error;

    let record = Record {
        key: 1,
        value: 2,
        sequence: 1,
        is_verified: true,
        is_retracted: false,
    };
    let program = Program {
        retrieval: 0,
        proposal: 0,
    };
    assert!(compile(
        program,
        &Input {
            key: 1,
            records: vec![record; 8]
        }
    )
    .is_ok());
    assert_eq!(
        compile(
            program,
            &Input {
                key: 1,
                records: vec![record; 9]
            }
        ),
        Err(Error::InvalidCount)
    );
}

#[test]
fn explicit_draws_preserve_family_slots_and_incomplete_search_stays_closed(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    let parent = neural_stream_memory_ir_core::successor::study::Program {
        retrieval: 0,
        proposal: 1,
    };
    let branches =
        neural_stream_memory_ir_core::successor::study::propose(parent, Some([0, 1, 2, 255]))?;
    assert_eq!(
        branches,
        neural_stream_memory_ir_core::successor::study::propose(parent, Some([0, 1, 2, 255]))?
    );
    assert_eq!(branches[0].family, branches[2].family);
    assert_ne!(branches[0].family, branches[1].family);
    assert!(neural_stream_memory_ir_core::successor::study::propose(parent, None).is_err());
    assert!(
        neural_stream_memory_ir_core::successor::study::close_portfolios(&branches, &branches)
            .is_err()
    );
    assert!(neural_stream_memory_ir_core::successor::study::admit_split(3, false).is_err());
    assert!(neural_stream_memory_ir_core::successor::study::admit_split(3, true).is_ok());
    Ok(())
}

// Retrieval portfolio slots must change the retrieval component, not proposal.
#[test]
fn retrieval_branches_change_only_the_retrieval_component() {
    use neural_stream_memory_ir_core::successor::study::{propose, Program};

    let parent = Program {
        retrieval: 0,
        proposal: 0,
    };
    let branches = propose(parent, Some([0, 1, 2, 255])).expect("recorded draws");
    for index in [0, 2] {
        assert_ne!(branches[index].program.retrieval, parent.retrieval);
        assert_eq!(branches[index].program.proposal, parent.proposal);
    }
}

#[test]
fn better_worker_is_not_automatically_a_better_ancestor() {
    use neural_stream_memory_ir_core::successor::study::Score;

    let parent = neural_stream_memory_ir_core::successor::study::Score {
        tasks: 8,
        memory_correct: 4,
        answer_correct: 4,
    };
    let better = neural_stream_memory_ir_core::successor::study::Score {
        memory_correct: 8,
        answer_correct: 8,
        ..parent
    };
    assert!(
        !neural_stream_memory_ir_core::successor::study::evaluate_gate(
            [parent; 4],
            [better; 4],
            neural_stream_memory_ir_core::successor::study::Gains {
                parent: 12,
                candidate: 8
            }
        )
    );
    assert!(
        neural_stream_memory_ir_core::successor::study::evaluate_gate(
            [parent; 4],
            [better; 4],
            neural_stream_memory_ir_core::successor::study::Gains {
                parent: 8,
                candidate: 12
            }
        )
    );
    assert!(
        !neural_stream_memory_ir_core::successor::study::evaluate_gate(
            [better; 4],
            [parent; 4],
            neural_stream_memory_ir_core::successor::study::Gains {
                parent: 8,
                candidate: 12
            }
        )
    );
    assert!(
        neural_stream_memory_ir_core::successor::study::prescreen_prunes(
            neural_stream_memory_ir_core::successor::study::Score {
                memory_correct: 0,
                ..parent
            }
        )
    );
    assert!(
        neural_stream_memory_ir_core::successor::study::preserves_quality(
            Score {
                tasks: 32,
                memory_correct: 0,
                answer_correct: 0,
            },
            Score {
                tasks: 32,
                memory_correct: 0,
                answer_correct: 0,
            }
        )
    );
}

// Selection requires a comparable task count and strict memory gain; quality may not regress.
#[test]
fn successor_selection_and_quality_reject_noncomparable_or_regressed_scores() {
    use neural_stream_memory_ir_core::successor::study::{prefer, preserves_quality, Score};

    let incumbent = Score {
        tasks: 8,
        memory_correct: 4,
        answer_correct: 4,
    };
    assert!(!prefer(
        Score {
            tasks: 9,
            memory_correct: 5,
            answer_correct: 4,
        },
        incumbent
    ));
    assert!(!prefer(
        Score {
            memory_correct: 4,
            ..incumbent
        },
        incumbent
    ));
    assert!(prefer(
        Score {
            memory_correct: incumbent.tasks,
            ..incumbent
        },
        incumbent
    ));

    assert!(!preserves_quality(
        incumbent,
        Score {
            memory_correct: 3,
            ..incumbent
        }
    ));
    assert!(!preserves_quality(
        incumbent,
        Score {
            answer_correct: 3,
            ..incumbent
        }
    ));
}

// Quality comparisons reject empty, oversized, and mismatched cohorts.
#[test]
fn quality_cohort_guards_are_pinned() {
    use neural_stream_memory_ir_core::successor::study::{preserves_quality, Score};

    let candidate = Score {
        tasks: 8,
        memory_correct: 4,
        answer_correct: 4,
    };
    assert!(!preserves_quality(
        Score {
            tasks: 0,
            memory_correct: 0,
            answer_correct: 0
        },
        Score {
            tasks: 0,
            memory_correct: 0,
            answer_correct: 0
        }
    ));
    assert!(!preserves_quality(
        Score {
            tasks: 33,
            memory_correct: 1,
            answer_correct: 1
        },
        Score {
            tasks: 33,
            memory_correct: 1,
            answer_correct: 1
        }
    ));
    assert!(!preserves_quality(
        candidate,
        Score {
            tasks: 9,
            ..candidate
        }
    ));
    assert!(!preserves_quality(
        Score {
            tasks: 8,
            memory_correct: 9,
            answer_correct: 4
        },
        candidate
    ));
    assert!(!preserves_quality(
        Score {
            tasks: 8,
            memory_correct: 4,
            answer_correct: 9
        },
        candidate
    ));
}

#[test]
fn disjoint_merge_needs_new_replay_and_risk_cannot_reject(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    let base = neural_stream_memory_ir_core::successor::study::Program {
        retrieval: 0,
        proposal: 0,
    };
    let left = neural_stream_memory_ir_core::successor::study::Program {
        retrieval: 1,
        ..base
    };
    let right = neural_stream_memory_ir_core::successor::study::Program {
        proposal: 1,
        ..base
    };
    assert!(neural_stream_memory_ir_core::successor::study::merge(base, left, left).is_err());
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::merge(base, left, right)?.program(),
        neural_stream_memory_ir_core::successor::study::Program {
            retrieval: 1,
            proposal: 1
        }
    );
    let risk = neural_stream_memory_ir_core::successor::study::Risk {
        cohort: crate::fixtures::id(10),
        samples: 3,
        rejections: 3,
    };
    assert_eq!(risk.rejections, 3);
    assert!(neural_stream_memory_ir_core::successor::study::admit_program(left).is_ok());
    Ok(())
}

// Gains may only be summed from the same full-development task set, and a merge
// must combine two distinct single-field branches.
#[test]
fn productivity_refuses_incomparable_scores_and_merge_needs_single_field_branches(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    use neural_stream_memory_ir_core::successor::study::{
        close_portfolios, merge, Branch, Program, Score,
    };
    use neural_stream_memory_ir_core::successor::Error;

    let parent = Program {
        retrieval: 0,
        proposal: 0,
    };
    let mut eight: Vec<Branch> =
        neural_stream_memory_ir_core::successor::study::propose(parent, Some([0, 1, 2, 255]))?
            .to_vec();
    eight.extend(
        neural_stream_memory_ir_core::successor::study::propose(parent, Some([3, 4, 5, 6]))?
            .to_vec(),
    );
    let root = Score {
        tasks: 8,
        memory_correct: 4,
        answer_correct: 4,
    };
    let mut wrong_tasks = eight.clone();
    wrong_tasks[0].score = Some(Score {
        tasks: 9,
        memory_correct: 8,
        answer_correct: 8,
    });
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::productivity(root, &wrong_tasks),
        Err(Error::ReplayMismatch)
    );
    let seven = eight[..7].to_vec();
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::productivity(root, &seven),
        Err(Error::InvalidCount)
    );
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::productivity(
            Score { tasks: 0, ..root },
            &eight
        ),
        Err(Error::InvalidCount)
    );
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::productivity(
            Score {
                memory_correct: 9,
                ..root
            },
            &eight
        ),
        Err(Error::ReplayMismatch)
    );
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::productivity(
            Score {
                answer_correct: 9,
                ..root
            },
            &eight
        ),
        Err(Error::ReplayMismatch)
    );
    let valid_eight = eight.clone();
    let mut equal_memory = valid_eight.clone();
    for branch in &mut equal_memory {
        branch.score = Some(Score {
            tasks: 32,
            memory_correct: 32,
            answer_correct: 0,
        });
    }
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::productivity(
            Score {
                tasks: 32,
                memory_correct: 32,
                answer_correct: 0
            },
            &equal_memory
        ),
        Ok(0)
    );
    let mut equal_answer = valid_eight.clone();
    for branch in &mut equal_answer {
        branch.score = Some(Score {
            tasks: 32,
            memory_correct: 0,
            answer_correct: 0,
        });
    }
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::productivity(
            Score {
                tasks: 32,
                memory_correct: 0,
                answer_correct: 32
            },
            &equal_answer
        ),
        Ok(0)
    );
    let mut answer_impossible = valid_eight.clone();
    answer_impossible[0].score = Some(Score {
        tasks: 8,
        memory_correct: 0,
        answer_correct: 9,
    });
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::productivity(root, &answer_impossible),
        Ok(0)
    );
    let mut impossible = eight;
    impossible[0].score = Some(Score {
        tasks: 8,
        memory_correct: 9,
        answer_correct: 8,
    });
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::productivity(root, &impossible),
        Err(Error::ReplayMismatch)
    );
    let mut exact_branch_score = valid_eight.clone();
    exact_branch_score[0].score = Some(Score {
        tasks: 8,
        memory_correct: 8,
        answer_correct: 8,
    });
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::productivity(root, &exact_branch_score),
        Ok(4)
    );
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::productivity(
            Score {
                tasks: 33,
                memory_correct: 0,
                answer_correct: 0
            },
            &impossible
        ),
        Err(Error::InvalidCount)
    );

    let both = Program {
        retrieval: 1,
        proposal: 1,
    };
    let right = Program {
        proposal: 2,
        ..parent
    };
    assert_eq!(merge(parent, both, right).err(), Some(Error::MergeConflict));
    assert_eq!(
        merge(parent, parent, right).err(),
        Some(Error::MergeConflict)
    );
    let mut portfolio =
        neural_stream_memory_ir_core::successor::study::propose(parent, Some([0, 1, 2, 3]))?
            .to_vec();
    portfolio.extend(neural_stream_memory_ir_core::successor::study::propose(
        parent,
        Some([4, 5, 6, 7]),
    )?);
    assert_eq!(close_portfolios(&portfolio, &portfolio), Ok(()));
    assert_eq!(
        close_portfolios(&portfolio[..7], &portfolio),
        Err(Error::InvalidPlan)
    );
    assert_eq!(
        close_portfolios(&portfolio, &portfolio[..7]),
        Err(Error::InvalidPlan)
    );
    assert_eq!(
        merge(
            parent,
            Program {
                retrieval: 1,
                proposal: 1
            },
            right
        )
        .err(),
        Some(Error::MergeConflict)
    );
    assert_eq!(
        merge(
            parent,
            Program {
                retrieval: 1,
                proposal: 0,
            },
            Program {
                retrieval: 1,
                proposal: 1,
            },
        )
        .err(),
        Some(Error::MergeConflict)
    );
    Ok(())
}

// The selection-family split stays closed until both portfolios close, an
// inconsistent candidate score never out-ranks a consistent incumbent, and
// productivity must improve strictly.
#[test]
fn split_access_selection_consistency_and_strict_gains_are_pinned() {
    use neural_stream_memory_ir_core::successor::study::{
        admit_split, evaluate_gate, prefer, Gains, Score,
    };
    use neural_stream_memory_ir_core::successor::Error;

    assert_eq!(admit_split(2, false), Err(Error::AccessDenied));
    assert_eq!(admit_split(2, true), Ok(()));
    assert_eq!(admit_split(1, false), Ok(()));

    let incumbent = Score {
        tasks: 8,
        memory_correct: 4,
        answer_correct: 4,
    };
    let impossible = Score {
        memory_correct: 9,
        answer_correct: 8,
        ..incumbent
    };
    assert!(!prefer(impossible, incumbent));
    assert!(prefer(
        Score {
            memory_correct: 5,
            ..incumbent
        },
        incumbent
    ));
    // Every answer correct is consistent; one more answer than tasks is not.
    assert!(prefer(
        Score {
            memory_correct: 5,
            answer_correct: 8,
            ..incumbent
        },
        incumbent
    ));
    assert!(!prefer(
        Score {
            memory_correct: 5,
            answer_correct: 9,
            ..incumbent
        },
        incumbent
    ));
    // A cohort of 32 tasks is the largest replay; 33 is none.
    for (tasks, is_preferred) in [(32, true), (33, false)] {
        let incumbent = Score {
            tasks,
            memory_correct: 4,
            answer_correct: 4,
        };
        assert_eq!(
            prefer(
                Score {
                    memory_correct: 5,
                    ..incumbent
                },
                incumbent
            ),
            is_preferred
        );
    }

    let improved = Score {
        memory_correct: 5,
        answer_correct: 5,
        ..incumbent
    };
    assert!(!evaluate_gate(
        [incumbent; 4],
        [improved; 4],
        Gains {
            parent: 8,
            candidate: 8,
        }
    ));
    assert!(evaluate_gate(
        [incumbent; 4],
        [improved; 4],
        Gains {
            parent: 8,
            candidate: 9,
        }
    ));
}

// The finite grammar rejects out-of-range values, equal sequences keep the
// earlier record, and eight examinations are within the declared limit.
#[test]
fn grammar_range_tie_break_and_examination_bound_are_pinned(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    use neural_stream_memory_ir_contracts_core::ItemCount;
    use neural_stream_memory_ir_core::successor::study::{
        admit_program, compile, complete, Contract, Input, Observation, Output, Program, Record,
        Work,
    };
    use neural_stream_memory_ir_core::successor::Error;

    assert_eq!(
        admit_program(Program {
            retrieval: 3,
            proposal: 0
        })
        .err(),
        Some(Error::SurfaceMismatch)
    );
    assert_eq!(
        admit_program(Program {
            retrieval: 0,
            proposal: 3
        })
        .err(),
        Some(Error::SurfaceMismatch)
    );

    let key = 7;
    let tied = Input {
        key,
        records: vec![
            Record {
                key,
                value: 3,
                sequence: 1,
                is_verified: true,
                is_retracted: false,
            },
            Record {
                key,
                value: 5,
                sequence: 1,
                is_verified: true,
                is_retracted: false,
            },
        ],
    };
    let output = compile(
        Program {
            retrieval: 1,
            proposal: 0,
        },
        &tied,
    )?;
    assert_eq!(output.memory, Some(3));

    let contract = Contract {
        experiment: crate::fixtures::id(70),
        evidence: crate::fixtures::id(71),
        tasks: crate::fixtures::id(72),
        tools: crate::fixtures::id(73),
        mocks: crate::fixtures::id(74),
        roots: neural_stream_memory_ir_core::successor::TrustRoots {
            goals: crate::fixtures::id(50),
            evaluator: crate::fixtures::id(51),
            hidden_tasks: crate::fixtures::id(52),
            budget: crate::fixtures::id(53),
            authority: crate::fixtures::id(54),
            signing: crate::fixtures::id(55),
            promotion: crate::fixtures::id(56),
        },
        call_limit_count: ItemCount::from_items(1),
        examination_limit_count: ItemCount::from_items(8),
    };
    let observed = Observation {
        contract,
        program: Program {
            retrieval: 0,
            proposal: 0,
        },
        outputs: vec![Output {
            memory: Some(2),
            answer: Some(2),
            examinations: 8,
        }],
        work: Work {
            calls: 1,
            examinations: 8,
            model_calls: 0,
            tool_calls: 0,
        },
    };
    assert_eq!(complete(&observed), Ok(()));
    Ok(())
}

// Raw payloads never enter a view, counters are disclosed only for public spans,
// and both the item limit and the raw-byte bound are enforced.
#[test]
fn trace_views_redact_protected_spans_and_respect_bounds(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    use neural_stream_memory_ir_contracts_core::ContentIdentity;
    use neural_stream_memory_ir_contracts_core::ItemCount;
    use neural_stream_memory_ir_core::successor::study::{trace_view, Disclosure};
    use neural_stream_memory_ir_core::successor::Error;

    let span =
        |byte: u8, disclosure: Disclosure| neural_stream_memory_ir_core::successor::study::Span {
            evidence: crate::fixtures::id(byte),
            disclosure,
            raw: vec![byte; 4],
            parent_count: u32::from(byte),
            candidate_count: u32::from(byte) + 1,
        };
    let spans = vec![
        span(10, Disclosure::PublicCounter),
        span(11, Disclosure::Credential),
        span(12, Disclosure::Hidden),
    ];
    assert_eq!(
        trace_view(&spans, false, ItemCount::from_items(3)),
        Err(Error::AccessDenied)
    );
    assert_eq!(
        trace_view(&spans, true, ItemCount::from_items(0)),
        Err(Error::InvalidCount)
    );
    let views = trace_view(&spans, true, ItemCount::from_items(3))?;
    assert_eq!(views.len(), 3);
    assert_eq!(views[0].counters, Some((10, 11)));
    assert_eq!(views[1].counters, None);
    assert_eq!(views[2].counters, None);
    assert_eq!(views[2].evidence, crate::fixtures::id(12));

    let limited = trace_view(&spans, true, ItemCount::from_items(2))?;
    assert_eq!(limited.len(), 2);
    let sixteen: Vec<_> = (1..17).map(|byte| span(byte, Disclosure::Hidden)).collect();
    assert_eq!(
        trace_view(&sixteen, true, ItemCount::from_items(16))?.len(),
        16
    );
    let seventeen: Vec<_> = (1..18).map(|byte| span(byte, Disclosure::Hidden)).collect();
    assert_eq!(
        trace_view(&seventeen, true, ItemCount::from_items(16)),
        Err(Error::InvalidCount)
    );
    assert_eq!(
        trace_view(&spans, true, ItemCount::from_items(17)).err(),
        Some(Error::InvalidCount)
    );

    let mut heavy = span(13, Disclosure::PublicCounter);
    heavy.raw = vec![0; 1024];
    assert_eq!(
        trace_view(&[heavy.clone()], true, ItemCount::from_items(1))?.len(),
        1
    );
    heavy.raw = vec![0; 1025];
    assert_eq!(
        trace_view(&[heavy], true, ItemCount::from_items(1)),
        Err(Error::InvalidCount)
    );
    let mut absent = span(14, Disclosure::PublicCounter);
    absent.evidence = ContentIdentity::from_digest([0; 32]);
    assert_eq!(
        trace_view(&[absent], true, ItemCount::from_items(1)),
        Err(Error::MissingIdentity)
    );
    Ok(())
}

// Spans name distinct evidence in ascending order: one identity cannot be both
// disclosed and hidden, and the bounded prefix depends only on the spans
// supplied, not on their order.
#[test]
fn trace_views_need_distinct_evidence_in_ascending_order(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    use neural_stream_memory_ir_contracts_core::ItemCount;
    use neural_stream_memory_ir_core::successor::study::{trace_view, Disclosure, Span};
    use neural_stream_memory_ir_core::successor::Error;

    let span = |byte: u8, disclosure: Disclosure| Span {
        evidence: crate::fixtures::id(byte),
        disclosure,
        raw: Vec::new(),
        parent_count: 5,
        candidate_count: 6,
    };
    let ascending = [
        span(1, Disclosure::PublicCounter),
        span(2, Disclosure::Hidden),
        span(3, Disclosure::PublicCounter),
    ];
    let prefix = trace_view(&ascending, true, ItemCount::from_items(2))?;
    assert_eq!(
        prefix.iter().map(|view| view.evidence).collect::<Vec<_>>(),
        [crate::fixtures::id(1), crate::fixtures::id(2)]
    );
    let mut descending = ascending.clone();
    descending.reverse();
    let disputed = [
        span(10, Disclosure::PublicCounter),
        span(10, Disclosure::Hidden),
    ];
    for spans in [&descending[..], &disputed[..]] {
        assert_eq!(
            trace_view(spans, true, ItemCount::from_items(2)),
            Err(Error::InvalidReferences)
        );
    }

    // Every span is validated before the order, as for other evidence lists:
    // an absent identity is reported as missing, not as out of order.
    let mut absent = span(1, Disclosure::PublicCounter);
    absent.evidence = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);
    assert_eq!(
        trace_view(
            &[span(2, Disclosure::PublicCounter), absent],
            true,
            ItemCount::from_items(2)
        ),
        Err(Error::MissingIdentity)
    );
    Ok(())
}

// The advisory risk summary counts only retained branches of the named family
// and bounds the cohort it can speak for.
#[test]
fn advisory_risk_is_family_bound_and_counted(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    use neural_stream_memory_ir_core::successor::study::{
        surface_risk, Branch, Family, Program, Score,
    };
    use neural_stream_memory_ir_core::successor::Error;

    let program = Program {
        retrieval: 0,
        proposal: 0,
    };
    let branch = |family: Family, score: Option<Score>| Branch {
        parent: program,
        program,
        family,
        score,
    };
    let passed = Score {
        tasks: 4,
        memory_correct: 3,
        answer_correct: 3,
    };
    let branches = vec![
        branch(Family::Retrieval, Some(passed)),
        branch(Family::Retrieval, None),
        branch(Family::Proposal, None),
    ];
    let risk = surface_risk(crate::fixtures::id(20), &branches, Family::Retrieval)?;
    assert_eq!(risk.samples, 2);
    assert_eq!(risk.rejections, 1);
    let none = surface_risk(crate::fixtures::id(20), &branches, Family::Proposal)?;
    assert_eq!(none.samples, 1);
    assert_eq!(none.rejections, 1);
    assert_eq!(
        surface_risk(
            neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]),
            &branches,
            Family::Retrieval
        ),
        Err(Error::MissingIdentity)
    );
    let mut oversized = branches.clone();
    while oversized.len() <= 8 {
        oversized.push(branch(Family::Retrieval, None));
    }
    assert!(surface_risk(crate::fixtures::id(20), &oversized[..8], Family::Retrieval).is_ok());
    assert_eq!(
        surface_risk(crate::fixtures::id(20), &oversized, Family::Retrieval),
        Err(Error::InvalidCount)
    );
    Ok(())
}

// A replay is bounded by its contract and never vacuous: an empty input list is
// refused, and both budgets stop the run.
#[test]
fn replay_refuses_empty_inputs_and_stops_at_each_budget(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    use neural_stream_memory_ir_contracts_core::ItemCount;
    use neural_stream_memory_ir_core::successor::study::{replay, Contract, Program};
    use neural_stream_memory_ir_core::successor::Error;

    let contract = |calls: u64, examinations: u64| Contract {
        experiment: crate::fixtures::id(70),
        evidence: crate::fixtures::id(71),
        tasks: crate::fixtures::id(72),
        tools: crate::fixtures::id(73),
        mocks: crate::fixtures::id(74),
        roots: neural_stream_memory_ir_core::successor::TrustRoots {
            goals: crate::fixtures::id(50),
            evaluator: crate::fixtures::id(51),
            hidden_tasks: crate::fixtures::id(52),
            budget: crate::fixtures::id(53),
            authority: crate::fixtures::id(54),
            signing: crate::fixtures::id(55),
            promotion: crate::fixtures::id(56),
        },
        call_limit_count: ItemCount::from_items(calls),
        examination_limit_count: ItemCount::from_items(examinations),
    };
    let program = Program {
        retrieval: 0,
        proposal: 0,
    };
    let tasks = [
        neural_stream_memory_ir_core::successor::study::task(0, 1)?,
        neural_stream_memory_ir_core::successor::study::task(1, 0)?,
        neural_stream_memory_ir_core::successor::study::task(2, 0)?,
    ];
    let inputs: Vec<_> = tasks.iter().map(|task| task.input.clone()).collect();

    assert_eq!(
        replay(program, &[], contract(2, 64)),
        Err(Error::InvalidCount)
    );
    assert!(replay(program, &inputs[..2], contract(2, 64)).is_ok());
    assert_eq!(
        replay(program, &inputs, contract(2, 64)),
        Err(Error::BudgetExceeded)
    );
    assert_eq!(
        replay(program, &inputs[..1], contract(2, 3)),
        Err(Error::BudgetExceeded)
    );
    assert!(replay(program, &inputs[..1], contract(2, 4)).is_ok());
    let max_inputs: Vec<_> = (0..32)
        .map(|index| {
            neural_stream_memory_ir_core::successor::study::task(index % 8, 0)
                .map(|task| task.input)
        })
        .collect::<Result<_, _>>()?;
    let maximum_observation = replay(program, &max_inputs, contract(32, 128))?;
    assert_eq!(maximum_observation.outputs.len(), 32);
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::complete(&maximum_observation),
        Ok(())
    );
    let mut too_many = max_inputs.clone();
    too_many.push(max_inputs[0].clone());
    assert_eq!(
        replay(program, &too_many, contract(32, 32)),
        Err(Error::InvalidCount)
    );
    Ok(())
}

// Scoring counts tasks, memory matches and answer matches separately, and an
// oracle of the wrong length is refused.
#[test]
fn scoring_counts_tasks_memory_and_answers_independently(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    use neural_stream_memory_ir_contracts_core::ItemCount;
    use neural_stream_memory_ir_core::successor::study::{replay, score, Contract, Program};
    use neural_stream_memory_ir_core::successor::Error;

    let contract = Contract {
        experiment: crate::fixtures::id(70),
        evidence: crate::fixtures::id(71),
        tasks: crate::fixtures::id(72),
        tools: crate::fixtures::id(73),
        mocks: crate::fixtures::id(74),
        roots: neural_stream_memory_ir_core::successor::TrustRoots {
            goals: crate::fixtures::id(50),
            evaluator: crate::fixtures::id(51),
            hidden_tasks: crate::fixtures::id(52),
            budget: crate::fixtures::id(53),
            authority: crate::fixtures::id(54),
            signing: crate::fixtures::id(55),
            promotion: crate::fixtures::id(56),
        },
        call_limit_count: ItemCount::from_items(2),
        examination_limit_count: ItemCount::from_items(64),
    };
    let program = Program {
        retrieval: 1,
        proposal: 0,
    };
    let inputs = vec![
        neural_stream_memory_ir_core::successor::study::task(0, 0)?.input,
        neural_stream_memory_ir_core::successor::study::task(1, 0)?.input,
    ];
    let observation = replay(program, &inputs, contract)?;
    let exact: Vec<_> = observation
        .outputs
        .iter()
        .map(|output| output.memory)
        .collect();
    let perfect = score(&observation, &exact)?;
    assert_eq!(perfect.tasks, 2);
    assert_eq!(perfect.memory_correct, 2);
    assert_eq!(perfect.answer_correct, 2);

    // Same residue, different memory value: the answer still matches.
    let residue = observation.outputs[0]
        .memory
        .map(|value| value.saturating_add(7));
    let mut residue_oracle = exact.clone();
    residue_oracle[0] = residue;
    let residue_scored = score(&observation, &residue_oracle)?;
    assert_eq!(residue_scored.tasks, 2);
    assert_eq!(residue_scored.memory_correct, 1);
    assert_eq!(residue_scored.answer_correct, 2);

    // Different residue: both counts lose that task.
    let mut wrong_oracle = exact.clone();
    wrong_oracle[0] = observation.outputs[0]
        .memory
        .map(|value| value.saturating_add(1));
    let wrong = score(&observation, &wrong_oracle)?;
    assert_eq!(wrong.memory_correct, 1);
    assert_eq!(wrong.answer_correct, 1);

    let mut short_oracle = exact;
    short_oracle.pop();
    assert_eq!(
        score(&observation, &short_oracle),
        Err(Error::ReplayMismatch)
    );
    Ok(())
}

// Each split selects only its declared family band from the complete task set.
#[test]
fn task_selection_partitions_the_full_task_set_by_family(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    use neural_stream_memory_ir_core::successor::study::{select_tasks, task};
    use neural_stream_memory_ir_core::successor::Error;

    let mut tasks = Vec::new();
    for family in 0_u16..8 {
        for pattern in 0_u8..4 {
            tasks.push(task(family, pattern)?);
        }
    }
    let development = select_tasks(&tasks, 0, false)?;
    assert_eq!(development.len(), 2);
    assert_eq!(&development[..], &tasks[..2]);

    let short = select_tasks(&tasks, 1, false)?;
    assert_eq!(short.len(), 8);
    assert!(short.iter().all(|task| task.family < 2));
    let selection = select_tasks(&tasks, 2, true)?;
    assert_eq!(selection.len(), 8);
    assert!(selection.iter().all(|task| (2..4).contains(&task.family)));
    let final_set = select_tasks(&tasks, 3, true)?;
    assert_eq!(final_set.len(), 16);
    assert!(final_set.iter().all(|task| task.family >= 4));
    let everything = select_tasks(&tasks, 4, true)?;
    assert_eq!(everything.len(), 32);

    assert_eq!(
        select_tasks(&tasks[..31], 0, false),
        Err(Error::InvalidCount)
    );
    Ok(())
}

// The task set must be exactly the preregistered cohort, each incident once in
// any order, and the prescreen is the same two development incidents whatever
// the order: reordered, the set cannot hand it selection or final tasks while
// the portfolios are open.
#[test]
fn task_selection_needs_the_cohort_and_prescreens_only_development_tasks(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    use neural_stream_memory_ir_core::successor::study::{select_tasks, task, Task};
    use neural_stream_memory_ir_core::successor::Error;

    let mut cohort = Vec::new();
    for family in 0_u16..8 {
        for pattern in 0_u8..4 {
            cohort.push(task(family, pattern)?);
        }
    }
    let mut reversed = cohort.clone();
    reversed.reverse();
    assert_eq!(reversed[0].family, 7);
    assert_eq!(
        select_tasks(&reversed, 0, false)?,
        [task(0, 0)?, task(0, 1)?]
    );

    // An incident that differs from its cohort task only in its oracle.
    let variant = |family: u16, pattern: u8, oracle: u16| -> Result<Task, Error> {
        let mut variant = task(family, pattern)?;
        variant.expected = Some(oracle);
        Ok(variant)
    };
    let mut repeated = cohort.clone();
    repeated[1] = repeated[0].clone();
    let mut skewed = cohort.clone();
    skewed[0] = variant(4, 0, 1_000)?;
    let mut unknown = cohort.clone();
    unknown[0].family = 8;
    // The last incident, task(7, 3), with another oracle.
    let mut reoracled = cohort.clone();
    reoracled[31] = variant(7, 3, 1_000)?;
    // Family 0 as four readings of one incident, each with its own oracle.
    let mut one_incident = cohort.clone();
    for (slot, oracle) in one_incident[..4].iter_mut().zip(1_000_u16..) {
        *slot = variant(0, 0, oracle)?;
    }
    // Final family 4 replaced by development incidents relabelled into it.
    let mut relabelled = cohort.clone();
    for (slot, pattern) in relabelled[16..20].iter_mut().zip(0_u8..) {
        *slot = task(0, pattern)?;
        slot.family = 4;
    }
    // Thirty-two distinct final tasks: every development and selection band
    // would be empty.
    let mut final_only = Vec::new();
    for family in 4_u16..8 {
        for pattern in 0_u8..4 {
            final_only.push(task(family, pattern)?);
            final_only.push(variant(family, pattern, 1_000)?);
        }
    }
    for tasks in [
        &repeated,
        &skewed,
        &unknown,
        &reoracled,
        &one_incident,
        &relabelled,
        &final_only,
    ] {
        assert_eq!(tasks.len(), 32);
        for (split, is_closed) in [(0, false), (1, false), (2, true), (3, true), (4, true)] {
            assert_eq!(
                select_tasks(tasks, split, is_closed),
                Err(Error::InvalidCount)
            );
        }
    }
    Ok(())
}

// An observation that reports zero examinations never replayed anything.
#[test]
fn zero_examination_outputs_are_not_a_complete_replay(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    let task = neural_stream_memory_ir_core::successor::study::task(0, 1)?;
    let program = neural_stream_memory_ir_core::successor::study::Program {
        retrieval: 1,
        proposal: 0,
    };
    let observation = neural_stream_memory_ir_core::successor::study::replay(
        program,
        core::slice::from_ref(&task.input),
        neural_stream_memory_ir_core::successor::study::Contract {
            experiment: crate::fixtures::id(1),
            evidence: crate::fixtures::id(2),
            tasks: crate::fixtures::id(3),
            tools: crate::fixtures::id(4),
            mocks: crate::fixtures::id(5),
            roots: crate::fixtures::context().snapshot.roots,
            call_limit_count: neural_stream_memory_ir_contracts_core::ItemCount::from_items(32),
            examination_limit_count: neural_stream_memory_ir_contracts_core::ItemCount::from_items(
                128,
            ),
        },
    )?;
    let mut vacuous = observation.clone();
    vacuous.outputs[0].examinations = 0;
    vacuous.work.examinations = 0;
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::complete(&vacuous),
        Err(neural_stream_memory_ir_core::successor::Error::ReplayMismatch)
    );
    Ok(())
}

// Corpus tasks admit only eight families and four patterns, and split ids stop at
// four; one more of either is refused.
#[test]
fn corpus_tasks_and_splits_are_bounded() {
    use neural_stream_memory_ir_core::successor::study::{admit_split, task};
    use neural_stream_memory_ir_core::successor::Error;

    assert!(task(7, 3).is_ok());
    assert_eq!(task(8, 0), Err(Error::InvalidCount));
    assert_eq!(task(0, 4), Err(Error::InvalidCount));
    assert!(admit_split(4, true).is_ok());
    assert_eq!(admit_split(5, true), Err(Error::InvalidPlan));
}

// A view-fed proposal accepts at most sixteen retained views; one more is refused
// before any validation or branch generation.
#[test]
fn propose_with_view_bounds_its_views() {
    use neural_stream_memory_ir_core::successor::study::{propose_with_view, Program, TraceView};
    use neural_stream_memory_ir_core::successor::Error;

    let parent = Program {
        retrieval: 2,
        proposal: 0,
    };
    let view = TraceView {
        evidence: crate::fixtures::id(21),
        counters: Some((1, 2)),
    };
    assert!(propose_with_view(parent, Some([1, 2, 3, 4]), &[view; 16]).is_ok());
    assert_eq!(
        propose_with_view(parent, Some([1, 2, 3, 4]), &[view; 17]),
        Err(Error::InvalidCount)
    );
}

// Assessment detects any changed output, an empty observation is incomplete, and a
// contract cannot widen the reviewed call ceiling.
#[test]
fn assessment_completeness_and_contract_limits_are_exact(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    use neural_stream_memory_ir_contracts_core::ItemCount;
    use neural_stream_memory_ir_core::successor::study::{
        assess, complete, replay, Contract, Observation, Output, Program, Work,
    };
    use neural_stream_memory_ir_core::successor::Error;

    let contract = Contract {
        experiment: crate::fixtures::id(70),
        evidence: crate::fixtures::id(71),
        tasks: crate::fixtures::id(72),
        tools: crate::fixtures::id(73),
        mocks: crate::fixtures::id(74),
        roots: crate::fixtures::context().snapshot.roots,
        call_limit_count: ItemCount::from_items(32),
        examination_limit_count: ItemCount::from_items(128),
    };
    let program = Program {
        retrieval: 1,
        proposal: 0,
    };
    let inputs = vec![neural_stream_memory_ir_core::successor::study::task(0, 0)?.input];
    let observed = replay(program, &inputs, contract)?;
    assert_eq!(assess(&observed, program, &inputs, contract), Ok(()));

    let mut changed = observed.clone();
    changed.outputs[0].answer = Some(999);
    assert_eq!(
        assess(&changed, program, &inputs, contract),
        Err(Error::ReplayMismatch)
    );

    let empty = Observation {
        outputs: Vec::new(),
        work: Work::default(),
        ..observed.clone()
    };
    assert_eq!(complete(&empty), Err(Error::InvalidCount));

    let mut too_many_outputs = observed.clone();
    too_many_outputs.outputs = vec![observed.outputs[0]; 33];
    too_many_outputs.work.calls = 33;
    too_many_outputs.work.examinations = 33;
    assert_eq!(complete(&too_many_outputs), Err(Error::InvalidCount));

    let mut over_calls = observed.clone();
    over_calls.outputs.push(observed.outputs[0]);
    over_calls.work.calls = 2;
    over_calls.work.examinations = over_calls
        .outputs
        .iter()
        .map(|output| output.examinations)
        .sum();
    over_calls.contract.call_limit_count = ItemCount::from_items(1);
    assert_eq!(complete(&over_calls), Err(Error::BudgetExceeded));

    let mut over_examinations = observed.clone();
    over_examinations.outputs[0].examinations = 8;
    over_examinations.work.examinations = 8;
    over_examinations.contract.examination_limit_count = ItemCount::from_items(7);
    assert_eq!(complete(&over_examinations), Err(Error::BudgetExceeded));

    let wide = Contract {
        call_limit_count: ItemCount::from_items(33),
        ..contract
    };
    assert_eq!(replay(program, &inputs, wide), Err(Error::BudgetExceeded));
    let wide_examinations = Contract {
        examination_limit_count: ItemCount::from_items(129),
        ..contract
    };
    assert_eq!(
        replay(program, &inputs, wide_examinations),
        Err(Error::BudgetExceeded)
    );

    let mut extra = observed.clone();
    extra.outputs.push(Output {
        memory: Some(1),
        answer: Some(1),
        examinations: 8,
    });
    extra.work.calls = 2;
    extra.work.examinations = extra.outputs.iter().map(|output| output.examinations).sum();
    assert_eq!(complete(&extra), Ok(()));
    let mut different_length = observed.clone();
    different_length.outputs.push(observed.outputs[0]);
    different_length.work.calls = 2;
    different_length.work.examinations = different_length
        .outputs
        .iter()
        .map(|output| output.examinations)
        .sum();
    assert_eq!(
        neural_stream_memory_ir_core::successor::study::compare(&observed, &different_length),
        Err(Error::ReplayMismatch)
    );
    assert_eq!(
        complete(&Observation {
            outputs: vec![Output {
                memory: Some(1),
                answer: Some(1),
                examinations: 9,
            }],
            work: Work {
                calls: 1,
                examinations: 9,
                ..Work::default()
            },
            ..observed
        }),
        Err(Error::ReplayMismatch)
    );
    Ok(())
}

// Recorded draws reproduce exact branches: each branch moves its own component by
// one plus the parity of its draw and the parent's proposal, modulo three, so no
// branch repeats its parent.
#[test]
fn recorded_draws_reproduce_exact_branch_programs() {
    use neural_stream_memory_ir_core::successor::study::{propose, Program};

    let parent = Program {
        retrieval: 0,
        proposal: 1,
    };
    let branches = propose(parent, Some([0, 1, 2, 3])).expect("recorded draws");
    let programs = branches.map(|branch| (branch.program.retrieval, branch.program.proposal));
    assert_eq!(programs, [(2, 1), (0, 2), (2, 1), (0, 2)]);
}

fn identity_bound_contract() -> neural_stream_memory_ir_core::successor::study::Contract {
    use neural_stream_memory_ir_contracts_core::ItemCount;
    use neural_stream_memory_ir_core::successor::study::Contract;

    Contract {
        experiment: crate::fixtures::id(70),
        evidence: crate::fixtures::id(71),
        tasks: crate::fixtures::id(72),
        tools: crate::fixtures::id(73),
        mocks: crate::fixtures::id(74),
        roots: crate::fixtures::context().snapshot.roots,
        call_limit_count: ItemCount::from_items(32),
        examination_limit_count: ItemCount::from_items(128),
    }
}

// The compiler must reject an unsupported grammar even for otherwise valid input.
#[test]
fn compile_rejects_an_unsupported_program() {
    use neural_stream_memory_ir_core::successor::study::{compile, task, Program};
    use neural_stream_memory_ir_core::successor::Error;

    let input = task(0, 0).expect("valid fixed task").input;
    assert_eq!(
        compile(
            Program {
                retrieval: 3,
                proposal: 0,
            },
            &input
        ),
        Err(Error::SurfaceMismatch)
    );
}

// Replay validates the program before its later empty-input refusal.
#[test]
fn replay_rejects_an_unsupported_program_before_empty_inputs() {
    use neural_stream_memory_ir_core::successor::study::{replay, Program};
    use neural_stream_memory_ir_core::successor::Error;

    assert_eq!(
        replay(
            Program {
                retrieval: 0,
                proposal: 3,
            },
            &[],
            identity_bound_contract()
        ),
        Err(Error::SurfaceMismatch)
    );
}

// Comparison validates the parent's bound contract before comparing either observation.
#[test]
fn comparison_requires_parent_contract_identities(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    use neural_stream_memory_ir_core::successor::study::{compare, replay, task, Program};
    use neural_stream_memory_ir_core::successor::Error;

    let input = task(0, 0)?.input;
    let candidate = replay(
        Program {
            retrieval: 1,
            proposal: 0,
        },
        core::slice::from_ref(&input),
        identity_bound_contract(),
    )?;
    let mut parent = candidate.clone();
    parent.contract.experiment = crate::fixtures::id(0);
    assert_eq!(compare(&parent, &candidate), Err(Error::MissingIdentity));
    Ok(())
}

// Comparison requires both observations to be complete, not just the candidate.
#[test]
fn comparison_requires_a_complete_parent_observation(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    use neural_stream_memory_ir_core::successor::study::{compare, replay, task, Program};
    use neural_stream_memory_ir_core::successor::Error;

    let input = task(0, 0)?.input;
    let candidate = replay(
        Program {
            retrieval: 1,
            proposal: 0,
        },
        core::slice::from_ref(&input),
        identity_bound_contract(),
    )?;
    let mut parent = candidate.clone();
    parent.outputs[0].answer = Some(999);
    assert_eq!(compare(&parent, &candidate), Err(Error::ReplayMismatch));
    Ok(())
}

// Equal, complete observations produce a successful comparison result.
#[test]
fn complete_equal_observations_compare_successfully(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    use neural_stream_memory_ir_core::successor::study::{compare, replay, task, Program};

    let input = task(0, 0)?.input;
    let observation = replay(
        Program {
            retrieval: 1,
            proposal: 0,
        },
        core::slice::from_ref(&input),
        identity_bound_contract(),
    )?;
    assert_eq!(compare(&observation, &observation), Ok(()));
    Ok(())
}

// Completeness checks all contract identities before validating observed work.
#[test]
fn complete_requires_contract_identities(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    use neural_stream_memory_ir_core::successor::study::{complete, replay, task, Program};
    use neural_stream_memory_ir_core::successor::Error;

    let input = task(0, 0)?.input;
    let mut observation = replay(
        Program {
            retrieval: 1,
            proposal: 0,
        },
        core::slice::from_ref(&input),
        identity_bound_contract(),
    )?;
    observation.contract.experiment = crate::fixtures::id(0);
    assert_eq!(complete(&observation), Err(Error::MissingIdentity));
    Ok(())
}

// Scoring refuses an internally inconsistent observation before consulting its oracle.
#[test]
fn scoring_requires_a_complete_observation(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    use neural_stream_memory_ir_core::successor::study::{replay, score, task, Program};
    use neural_stream_memory_ir_core::successor::Error;

    let input = task(0, 0)?.input;
    let mut observation = replay(
        Program {
            retrieval: 1,
            proposal: 0,
        },
        core::slice::from_ref(&input),
        identity_bound_contract(),
    )?;
    observation.outputs[0].answer = Some(999);
    let oracle = [observation.outputs[0].memory];
    assert_eq!(score(&observation, &oracle), Err(Error::ReplayMismatch));
    Ok(())
}

// Every contract identity, including the experiment, is required for replay.
#[test]
fn replay_requires_experiment_identity(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    use neural_stream_memory_ir_core::successor::study::{replay, task, Program};
    use neural_stream_memory_ir_core::successor::Error;

    let input = task(0, 0)?.input;
    let mut contract = identity_bound_contract();
    contract.experiment = crate::fixtures::id(0);
    assert_eq!(
        replay(
            Program {
                retrieval: 1,
                proposal: 0,
            },
            core::slice::from_ref(&input),
            contract
        ),
        Err(Error::MissingIdentity)
    );
    Ok(())
}

// Every trust root, including goals, is required for replay.
#[test]
fn replay_requires_trust_root_identities(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    use neural_stream_memory_ir_core::successor::study::{replay, task, Program};
    use neural_stream_memory_ir_core::successor::Error;

    let input = task(0, 0)?.input;
    let mut contract = identity_bound_contract();
    contract.roots.goals = crate::fixtures::id(0);
    assert_eq!(
        replay(
            Program {
                retrieval: 1,
                proposal: 0,
            },
            core::slice::from_ref(&input),
            contract
        ),
        Err(Error::MissingIdentity)
    );
    Ok(())
}

// A proposal cannot rotate from a compiler outside the finite admitted grammar.
#[test]
fn proposal_rejects_an_unsupported_parent_program() {
    use neural_stream_memory_ir_core::successor::study::{propose, Program};
    use neural_stream_memory_ir_core::successor::Error;

    assert_eq!(
        propose(
            Program {
                retrieval: 3,
                proposal: 0,
            },
            Some([0, 1, 2, 3])
        ),
        Err(Error::SurfaceMismatch)
    );
}

// A view with an absent evidence identity cannot inform portfolio proposals.
#[test]
fn proposal_views_require_evidence_identities() {
    use neural_stream_memory_ir_core::successor::study::{propose_with_view, Program, TraceView};
    use neural_stream_memory_ir_core::successor::Error;

    let view = TraceView {
        evidence: crate::fixtures::id(0),
        counters: Some((1, 2)),
    };
    assert_eq!(
        propose_with_view(
            Program {
                retrieval: 1,
                proposal: 0,
            },
            Some([0, 1, 2, 3]),
            &[view]
        ),
        Err(Error::MissingIdentity)
    );
}

// Productivity validates every retained branch's compiler before counting gains.
#[test]
fn productivity_rejects_an_unsupported_branch_program() {
    use neural_stream_memory_ir_core::successor::study::{
        productivity, Branch, Family, Program, Score,
    };
    use neural_stream_memory_ir_core::successor::Error;

    let parent = Program {
        retrieval: 0,
        proposal: 0,
    };
    let valid = Branch {
        parent,
        program: parent,
        family: Family::Retrieval,
        score: None,
    };
    let mut branches = [valid; 8];
    branches[0].program.retrieval = 3;
    assert_eq!(
        productivity(
            Score {
                tasks: 8,
                memory_correct: 4,
                answer_correct: 4,
            },
            &branches
        ),
        Err(Error::SurfaceMismatch)
    );

    // A branch proposed by a compiler outside the grammar is refused as well.
    let mut branches = [valid; 8];
    branches[7].parent.proposal = 3;
    assert_eq!(
        productivity(
            Score {
                tasks: 8,
                memory_correct: 4,
                answer_correct: 4,
            },
            &branches
        ),
        Err(Error::SurfaceMismatch)
    );
}

// Merge admission validates the common base compiler before inspecting its changes.
#[test]
fn merge_rejects_an_unsupported_base_program() {
    use neural_stream_memory_ir_core::successor::study::{merge, Program};
    use neural_stream_memory_ir_core::successor::Error;

    let base = Program {
        retrieval: 3,
        proposal: 0,
    };
    assert_eq!(
        merge(
            base,
            Program {
                retrieval: 0,
                proposal: 0,
            },
            Program {
                retrieval: 0,
                proposal: 1,
            }
        )
        .map(|plan| plan.program()),
        Err(Error::SurfaceMismatch)
    );
}

// Merge admission validates the left branch compiler before combining it.
#[test]
fn merge_rejects_an_unsupported_left_program() {
    use neural_stream_memory_ir_core::successor::study::{merge, Program};
    use neural_stream_memory_ir_core::successor::Error;

    let base = Program {
        retrieval: 0,
        proposal: 0,
    };
    assert_eq!(
        merge(
            base,
            Program {
                retrieval: 3,
                proposal: 0,
            },
            Program {
                retrieval: 0,
                proposal: 1,
            }
        )
        .map(|plan| plan.program()),
        Err(Error::SurfaceMismatch)
    );
}

// Merge admission validates the right branch compiler before combining it.
#[test]
fn merge_rejects_an_unsupported_right_program() {
    use neural_stream_memory_ir_core::successor::study::{merge, Program};
    use neural_stream_memory_ir_core::successor::Error;

    let base = Program {
        retrieval: 0,
        proposal: 0,
    };
    assert_eq!(
        merge(
            base,
            Program {
                retrieval: 1,
                proposal: 0,
            },
            Program {
                retrieval: 0,
                proposal: 3,
            }
        )
        .map(|plan| plan.program()),
        Err(Error::SurfaceMismatch)
    );
}

// Both a retrieval-only left change and a proposal-only left change are mergeable.
#[test]
fn merge_accepts_each_left_change_alternative() {
    use neural_stream_memory_ir_core::successor::study::{merge, Program};

    let base = Program {
        retrieval: 0,
        proposal: 0,
    };
    let retrieval = Program {
        retrieval: 1,
        ..base
    };
    let proposal = Program {
        proposal: 1,
        ..base
    };
    let combined = Program {
        retrieval: 1,
        proposal: 1,
    };
    assert_eq!(
        merge(base, retrieval, proposal).map(|plan| plan.program()),
        Ok(combined)
    );
    assert_eq!(
        merge(base, proposal, retrieval).map(|plan| plan.program()),
        Ok(combined)
    );
}

// Both a retrieval-only right change and a proposal-only right change are mergeable.
#[test]
fn merge_accepts_each_right_change_alternative() {
    use neural_stream_memory_ir_core::successor::study::{merge, Program};

    let base = Program {
        retrieval: 0,
        proposal: 0,
    };
    let retrieval = Program {
        retrieval: 1,
        ..base
    };
    let proposal = Program {
        proposal: 1,
        ..base
    };
    let combined = Program {
        retrieval: 1,
        proposal: 1,
    };
    assert_eq!(
        merge(base, retrieval, proposal).map(|plan| plan.program()),
        Ok(combined)
    );
    assert_eq!(
        merge(base, proposal, retrieval).map(|plan| plan.program()),
        Ok(combined)
    );
}

// Task selection rejects unsupported split IDs before applying the catch-all band.
#[test]
fn task_selection_rejects_an_unsupported_split(
) -> Result<(), neural_stream_memory_ir_core::successor::Error> {
    use neural_stream_memory_ir_core::successor::study::{select_tasks, task};
    use neural_stream_memory_ir_core::successor::Error;

    let tasks = (0_u16..32)
        .map(|index| task(index % 8, u8::try_from(index % 4).unwrap_or(0)))
        .collect::<Result<Vec<_>, Error>>()?;
    assert_eq!(select_tasks(&tasks, 5, true), Err(Error::InvalidPlan));
    Ok(())
}

// Portfolio closure validates every retained branch compiler before accepting both sets.
#[test]
fn portfolio_closure_rejects_an_unsupported_branch_program() {
    use neural_stream_memory_ir_core::successor::study::{
        close_portfolios, Branch, Family, Program,
    };
    use neural_stream_memory_ir_core::successor::Error;

    let program = Program {
        retrieval: 0,
        proposal: 0,
    };
    let branch = Branch {
        parent: program,
        program,
        family: Family::Retrieval,
        score: None,
    };
    let parent = [branch; 8];
    let mut candidate = parent;
    candidate[0].program.retrieval = 3;
    assert_eq!(
        close_portfolios(&parent, &candidate),
        Err(Error::SurfaceMismatch)
    );

    // So is a branch whose proposing compiler is outside the grammar.
    let mut candidate = parent;
    candidate[7].parent.retrieval = 3;
    assert_eq!(close_portfolios(&parent, &parent), Ok(()));
    assert_eq!(
        close_portfolios(&parent, &candidate),
        Err(Error::SurfaceMismatch)
    );
}
