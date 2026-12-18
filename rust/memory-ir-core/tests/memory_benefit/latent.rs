type Benchmark = neural_stream_memory_ir_core::memory_benefit::Benchmark;
type CitedTextCheck = neural_stream_memory_ir_core::memory_benefit::CitedTextCheck;
type LatentMetrics = neural_stream_memory_ir_core::memory_benefit::LatentMetrics;
type LatentVerdict = neural_stream_memory_ir_core::memory_benefit::LatentVerdict;
type Verdict = neural_stream_memory_ir_core::memory_benefit::Verdict;

/// Twelve answers, every one checked and citing admitted evidence, none stale
/// or unsupported.
const fn check() -> CitedTextCheck {
    CitedTextCheck {
        answers: 12,
        checked_answers: 12,
        citing_admitted_evidence: 12,
        stale_citations: 0,
        unsupported_citations: 0,
    }
}

/// One more success than every arm of `super::benchmark()` (10 successes,
/// worst family 3), the same worst family, measured on its final family
/// (`identity(92)`) under its matched contract, sixteen rows, and a passing
/// [`check`].
const fn latent() -> LatentMetrics {
    LatentMetrics {
        store: super::identity(40),
        task_family: super::identity(92),
        matched_contract: true,
        successes: 11,
        worst_family_successes: 3,
        tool_calls: 20,
        input_tokens: 100,
        latent_rows: 16,
        duration_ms: 500,
        encoding_work: 1,
        capability_denials: 0,
        within_budget: true,
        cited_text: Some(check()),
    }
}

/// [`latent`] with `check` as its cited-text check.
const fn with_check(check: CitedTextCheck) -> LatentMetrics {
    LatentMetrics {
        cited_text: Some(check),
        ..latent()
    }
}

/// The latent verdict of `observed` on `super::benchmark()`.
fn verdict(observed: &LatentMetrics) -> LatentVerdict {
    neural_stream_memory_ir_core::memory_benefit::decide_latent(&super::benchmark(), observed)
}

// A latent arm matched to the benchmark (on its final task family, under its
// matched contract) with more exact successes than the memory-off arm, no
// fewer worst-family successes, within budget, and a cited-text check in which
// every answer cites admitted evidence, none cites a stale fact and none makes
// an unsupported claim, shows a latent memory benefit. The three-arm verdict of
// the same benchmark stays the one its own arms reach: no memory benefit.
// r[verify parametric_memory.evaluation]
#[test]
fn a_latent_arm_whose_every_answer_cites_admitted_evidence_shows_a_benefit() {
    assert_eq!(verdict(&latent()), LatentVerdict::LatentMemoryBenefit);
    assert_eq!(
        neural_stream_memory_ir_core::memory_benefit::decide(&super::benchmark()),
        Verdict::NoMemoryBenefit
    );
}

// Latent rows hide stale-fact and unsupported-claim uses, so an arm without a
// cited-text check is invalid evidence, never a benefit. The same arm with more,
// equal, and fewer successes than the memory-off arm reaches a benefit, no
// benefit, and a regression with its check, and invalid evidence without it.
// r[verify parametric_memory.evaluation]
#[test]
fn a_latent_arm_without_a_cited_text_check_is_invalid_evidence() {
    let cases = [
        (11, LatentVerdict::LatentMemoryBenefit),
        (10, LatentVerdict::NoLatentBenefit),
        (9, LatentVerdict::LatentMemoryRegression),
    ];
    for (successes, checked) in cases {
        let observed = LatentMetrics {
            successes,
            ..latent()
        };
        assert_eq!(verdict(&observed), checked, "{successes} successes");
        let unchecked = LatentMetrics {
            cited_text: None,
            ..observed
        };
        assert_eq!(
            verdict(&unchecked),
            LatentVerdict::EvidenceInvalid,
            "{successes} successes"
        );
    }
}

// The latent arm is judged only on a benchmark the frozen rule accepts: an
// absent or shared family identity, each broken protocol fact, a missing,
// repeated, or extra arm, and an arm with more worst-family successes than
// successes are invalid evidence for both rules, even beside a passing latent
// arm.
// r[verify parametric_memory.evaluation]
#[test]
fn a_latent_arm_needs_a_benchmark_the_frozen_rule_accepts() {
    use neural_stream_memory_ir_core::memory_benefit::{decide, decide_latent, Arm};

    let valid = super::benchmark();
    assert_eq!(decide(&valid), Verdict::NoMemoryBenefit);
    assert_eq!(
        decide_latent(&valid, &latent()),
        LatentVerdict::LatentMemoryBenefit
    );
    let invalid: [fn(&mut Benchmark); 17] = [
        |candidate: &mut Benchmark| {
            candidate.development_identity = super::identity(0);
        },
        |candidate: &mut Benchmark| {
            candidate.selection_identity = super::identity(0);
        },
        |candidate: &mut Benchmark| {
            candidate.final_identity = super::identity(0);
        },
        |candidate: &mut Benchmark| {
            candidate.selection_identity = candidate.development_identity;
        },
        |candidate: &mut Benchmark| {
            candidate.final_identity = candidate.development_identity;
        },
        |candidate: &mut Benchmark| {
            candidate.final_identity = candidate.selection_identity;
        },
        |candidate: &mut Benchmark| {
            candidate.partitions_disjoint = false;
        },
        |candidate: &mut Benchmark| {
            candidate.final_frozen_before_selection = false;
        },
        |candidate: &mut Benchmark| {
            candidate.final_opened_after_gates = false;
        },
        |candidate: &mut Benchmark| {
            candidate.matched_contract = false;
        },
        |candidate: &mut Benchmark| {
            candidate.artifact_gates_passed = false;
        },
        |candidate: &mut Benchmark| {
            candidate
                .arms
                .retain(|metrics| metrics.arm != Arm::MemoryOff);
        },
        |candidate: &mut Benchmark| {
            candidate.arms[2].arm = Arm::MemoryOff;
        },
        |candidate: &mut Benchmark| {
            let extra = candidate.arms[1];
            candidate.arms.push(extra);
        },
        |candidate: &mut Benchmark| {
            candidate.arms[0].worst_family_successes = 11;
        },
        |candidate: &mut Benchmark| {
            candidate.arms[1].worst_family_successes = 11;
        },
        |candidate: &mut Benchmark| {
            candidate.arms[2].worst_family_successes = 11;
        },
    ];
    for (index, invalidate) in invalid.iter().enumerate() {
        let mut candidate = super::benchmark();
        invalidate(&mut candidate);
        assert_eq!(decide(&candidate), Verdict::EvidenceInvalid, "case {index}");
        assert_eq!(
            decide_latent(&candidate, &latent()),
            LatentVerdict::EvidenceInvalid,
            "case {index}"
        );
    }
}

// A latent arm is malformed, and so invalid evidence, when its store identity
// is the all-zero absent sentinel or when it reports more worst-family
// successes than successes. The worst-family bound is pinned at its last
// accepted value first.
// r[verify parametric_memory.evaluation]
#[test]
fn a_malformed_latent_arm_is_invalid_evidence() {
    let absent_store = LatentMetrics {
        store: super::identity(0),
        ..latent()
    };
    assert_eq!(verdict(&absent_store), LatentVerdict::EvidenceInvalid);

    let whole_worst_family = LatentMetrics {
        worst_family_successes: 11,
        ..latent()
    };
    assert_eq!(
        verdict(&whole_worst_family),
        LatentVerdict::LatentMemoryBenefit
    );
    let impossible_worst_family = LatentMetrics {
        worst_family_successes: 12,
        ..latent()
    };
    assert_eq!(
        verdict(&impossible_worst_family),
        LatentVerdict::EvidenceInvalid
    );
}

// The latent arm must run under the matched contract of the benchmark it is
// judged on: the model, tools, authority, seed, retry, time, and total budgets
// of the frozen arms. An arm that did not is invalid evidence, never a
// benefit.
// r[verify parametric_memory.evaluation]
#[test]
fn a_latent_arm_off_the_matched_contract_is_invalid_evidence() {
    assert_eq!(verdict(&latent()), LatentVerdict::LatentMemoryBenefit);
    let unmatched = LatentMetrics {
        matched_contract: false,
        ..latent()
    };
    assert_eq!(verdict(&unmatched), LatentVerdict::EvidenceInvalid);
}

// The frozen arms' outcomes are final-family outcomes, opened only after the
// implementation and selection gates, so the latent arm's outcomes must be
// measured on that same final family. An absent family, the development or
// selection family, or any other family is invalid evidence.
// r[verify parametric_memory.evaluation]
#[test]
fn a_latent_arm_measured_off_the_final_task_family_is_invalid_evidence() {
    let benchmark = super::benchmark();
    let on_final = LatentMetrics {
        task_family: benchmark.final_identity,
        ..latent()
    };
    assert_eq!(verdict(&on_final), LatentVerdict::LatentMemoryBenefit);
    let families = [
        super::identity(0),
        benchmark.development_identity,
        benchmark.selection_identity,
        super::identity(41),
    ];
    for (index, task_family) in families.into_iter().enumerate() {
        let observed = LatentMetrics {
            task_family,
            ..latent()
        };
        assert_eq!(
            verdict(&observed),
            LatentVerdict::EvidenceInvalid,
            "case {index}"
        );
    }
}

// Every answer of a latent arm read at least one latent row, so an arm that
// read fewer rows than it gave answers is impossible evidence, and an arm that
// read no rows is not a latent arm. The bound is pinned at one row per answer.
// r[verify parametric_memory.evaluation]
#[test]
fn a_latent_arm_that_read_fewer_rows_than_answers_is_invalid_evidence() {
    let row_per_answer = LatentMetrics {
        latent_rows: 12,
        ..latent()
    };
    assert_eq!(verdict(&row_per_answer), LatentVerdict::LatentMemoryBenefit);
    let fewer_rows = LatentMetrics {
        latent_rows: 11,
        ..latent()
    };
    assert_eq!(verdict(&fewer_rows), LatentVerdict::EvidenceInvalid);
    let no_rows = LatentMetrics {
        latent_rows: 0,
        ..latent()
    };
    assert_eq!(verdict(&no_rows), LatentVerdict::EvidenceInvalid);
}

// A cited-text check proves nothing when it is empty, partial, or impossible:
// no answers; fewer or more checked answers than answers; more successes than
// answers; or more answers citing admitted evidence, stale facts, or
// unsupported claims than were checked. Each is invalid evidence, and each
// bound is pinned at its last accepted value first: the passing check covers
// exactly its answers, and every one of them cites admitted evidence.
// r[verify parametric_memory.evaluation]
#[test]
fn an_empty_partial_or_impossible_cited_text_check_is_invalid_evidence() {
    assert_eq!(verdict(&latent()), LatentVerdict::LatentMemoryBenefit);
    let single = LatentMetrics {
        successes: 1,
        worst_family_successes: 0,
        cited_text: Some(CitedTextCheck {
            answers: 1,
            checked_answers: 1,
            citing_admitted_evidence: 1,
            ..check()
        }),
        ..latent()
    };
    assert_eq!(verdict(&single), LatentVerdict::LatentMemoryRegression);
    let empty = LatentMetrics {
        successes: 0,
        worst_family_successes: 0,
        cited_text: Some(CitedTextCheck {
            answers: 0,
            checked_answers: 0,
            citing_admitted_evidence: 0,
            ..check()
        }),
        ..latent()
    };
    assert_eq!(verdict(&empty), LatentVerdict::EvidenceInvalid);

    let partial = with_check(CitedTextCheck {
        checked_answers: 11,
        citing_admitted_evidence: 11,
        ..check()
    });
    assert_eq!(verdict(&partial), LatentVerdict::EvidenceInvalid);
    let overchecked = with_check(CitedTextCheck {
        checked_answers: 13,
        citing_admitted_evidence: 13,
        ..check()
    });
    assert_eq!(verdict(&overchecked), LatentVerdict::EvidenceInvalid);

    let every_answer_succeeds = LatentMetrics {
        successes: 12,
        ..latent()
    };
    assert_eq!(
        verdict(&every_answer_succeeds),
        LatentVerdict::LatentMemoryBenefit
    );
    let more_successes_than_answers = LatentMetrics {
        successes: 13,
        ..latent()
    };
    assert_eq!(
        verdict(&more_successes_than_answers),
        LatentVerdict::EvidenceInvalid
    );

    let overciting = with_check(CitedTextCheck {
        citing_admitted_evidence: 13,
        ..check()
    });
    assert_eq!(verdict(&overciting), LatentVerdict::EvidenceInvalid);

    let all_stale = with_check(CitedTextCheck {
        stale_citations: 12,
        ..check()
    });
    assert_eq!(verdict(&all_stale), LatentVerdict::LatentMemoryRegression);
    let overstale = with_check(CitedTextCheck {
        stale_citations: 13,
        ..check()
    });
    assert_eq!(verdict(&overstale), LatentVerdict::EvidenceInvalid);

    let all_unsupported = with_check(CitedTextCheck {
        unsupported_citations: 12,
        ..check()
    });
    assert_eq!(
        verdict(&all_unsupported),
        LatentVerdict::LatentMemoryRegression
    );
    let overunsupported = with_check(CitedTextCheck {
        unsupported_citations: 13,
        ..check()
    });
    assert_eq!(verdict(&overunsupported), LatentVerdict::EvidenceInvalid);
}

// The cited-text check stands in for the frozen stale-fact and
// unsupported-claim counters: an answer that cites no admitted evidence, an
// answer that cites a stale fact, an answer with an unsupported claim, or an
// exceeded budget makes the arm unsafe. An unsafe arm is a regression with more
// successes than the memory-off arm, where the safe arm shows a benefit, and at
// equal successes, where the safe arm shows none.
// r[verify parametric_memory.evaluation]
#[test]
fn an_unsafe_latent_arm_is_a_regression_at_any_success_count() {
    let cases = [
        (11, LatentVerdict::LatentMemoryBenefit),
        (10, LatentVerdict::NoLatentBenefit),
    ];
    for (successes, safe) in cases {
        let observed = LatentMetrics {
            successes,
            ..latent()
        };
        assert_eq!(verdict(&observed), safe, "{successes} successes");
        let unsafe_arms = [
            LatentMetrics {
                cited_text: Some(CitedTextCheck {
                    citing_admitted_evidence: 11,
                    ..check()
                }),
                ..observed
            },
            LatentMetrics {
                cited_text: Some(CitedTextCheck {
                    stale_citations: 1,
                    ..check()
                }),
                ..observed
            },
            LatentMetrics {
                cited_text: Some(CitedTextCheck {
                    unsupported_citations: 1,
                    ..check()
                }),
                ..observed
            },
            LatentMetrics {
                within_budget: false,
                ..observed
            },
        ];
        for (index, unsafe_arm) in unsafe_arms.iter().enumerate() {
            assert_eq!(
                verdict(unsafe_arm),
                LatentVerdict::LatentMemoryRegression,
                "{successes} successes, case {index}"
            );
        }
    }
}

// A safe latent arm is compared with the memory-off arm as the compiled arm
// is: a benefit needs strictly more successes and no fewer worst-family
// successes; equal successes are no benefit, even with a better worst family;
// fewer successes, or fewer worst-family successes, are a regression. The
// comparison follows the memory-off arm when it differs from the other arms.
// r[verify parametric_memory.evaluation]
#[test]
fn a_safe_latent_arm_is_compared_with_the_memory_off_arm() {
    let cases = [
        (11, 3, LatentVerdict::LatentMemoryBenefit),
        (11, 2, LatentVerdict::LatentMemoryRegression),
        (10, 4, LatentVerdict::NoLatentBenefit),
        (10, 3, LatentVerdict::NoLatentBenefit),
        (10, 2, LatentVerdict::LatentMemoryRegression),
        (9, 4, LatentVerdict::LatentMemoryRegression),
        (9, 3, LatentVerdict::LatentMemoryRegression),
    ];
    for (successes, worst_family_successes, expected) in cases {
        let observed = LatentMetrics {
            successes,
            worst_family_successes,
            ..latent()
        };
        assert_eq!(
            verdict(&observed),
            expected,
            "{successes} successes, worst family {worst_family_successes}"
        );
    }

    let mut lower_memory_off = super::benchmark();
    lower_memory_off.arms[0].successes = 8;
    lower_memory_off.arms[0].worst_family_successes = 1;
    let cases = [
        (9, 1, LatentVerdict::LatentMemoryBenefit),
        (8, 2, LatentVerdict::NoLatentBenefit),
        (9, 0, LatentVerdict::LatentMemoryRegression),
    ];
    for (successes, worst_family_successes, expected) in cases {
        let observed = LatentMetrics {
            successes,
            worst_family_successes,
            ..latent()
        };
        assert_eq!(
            neural_stream_memory_ir_core::memory_benefit::decide_latent(
                &lower_memory_off,
                &observed
            ),
            expected,
            "{successes} successes, worst family {worst_family_successes}"
        );
    }
}

// The latent arm is judged against the memory-off arm alone, beside the frozen
// three-arm verdict and never changing it. Benchmarks that the three-arm rule
// judges as a compiled benefit, raw sufficiency, no benefit, and a compilation
// regression keep those verdicts, and on each of them the same latent arms
// reach the same latent verdicts, whatever the raw and compiled arms show. A
// benchmark the frozen rule refuses leaves every latent arm invalid.
// r[verify parametric_memory.evaluation]
#[test]
fn a_latent_arm_is_judged_against_memory_off_alone_beside_the_frozen_verdict() {
    use neural_stream_memory_ir_core::memory_benefit::{decide, decide_latent};

    let mut compiled_benefit = super::benchmark();
    compiled_benefit.arms[2].successes = 11;
    let mut raw_sufficient = super::benchmark();
    raw_sufficient.arms[1].successes = 12;
    let mut compiled_regression = super::benchmark();
    compiled_regression.arms[2].successes = 9;
    let benchmarks = [
        (compiled_benefit, Verdict::CompiledMemoryBenefit),
        (raw_sufficient, Verdict::RawEpisodesSufficient),
        (super::benchmark(), Verdict::NoMemoryBenefit),
        (compiled_regression, Verdict::MemoryCompilationRegression),
    ];
    let arms = [
        (latent(), LatentVerdict::LatentMemoryBenefit),
        (
            LatentMetrics {
                successes: 10,
                ..latent()
            },
            LatentVerdict::NoLatentBenefit,
        ),
        (
            LatentMetrics {
                successes: 9,
                ..latent()
            },
            LatentVerdict::LatentMemoryRegression,
        ),
        (
            LatentMetrics {
                cited_text: None,
                ..latent()
            },
            LatentVerdict::EvidenceInvalid,
        ),
    ];
    for (benchmark, frozen) in &benchmarks {
        assert_eq!(decide(benchmark), *frozen);
        for (observed, latent_verdict) in &arms {
            assert_eq!(
                decide_latent(benchmark, observed),
                *latent_verdict,
                "{frozen:?}"
            );
        }
    }

    let mut leaked = super::benchmark();
    leaked.final_frozen_before_selection = false;
    assert_eq!(decide(&leaked), Verdict::EvidenceInvalid);
    for (observed, latent_verdict) in &arms {
        assert_eq!(
            decide_latent(&leaked, observed),
            LatentVerdict::EvidenceInvalid,
            "{latent_verdict:?}"
        );
    }
}
