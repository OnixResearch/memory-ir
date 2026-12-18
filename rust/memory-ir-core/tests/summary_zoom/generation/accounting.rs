#[test]
fn observed_budget_charges_cached_prompts_and_refuses_missing_counts(
) -> Result<(), neural_stream_memory_ir_core::summary_zoom::evaluation::BudgetError> {
    let first = neural_stream_memory_ir_core::summary_zoom::evaluation::Budget::new().charge(
        Some(4000),
        Some(80),
        Some(3900),
    )?;
    assert_eq!(
        first.prompt_tokens.checked_add(first.output_tokens),
        Some(4080)
    );
    assert_eq!(first.cached_prompt_tokens, 3900);
    assert_eq!(
        first.charge(Some(4096), Some(80), Some(4096)),
        Err(neural_stream_memory_ir_core::summary_zoom::evaluation::BudgetError::Exceeded)
    );
    assert_eq!(
        first.charge(None, Some(1), Some(0)),
        Err(
            neural_stream_memory_ir_core::summary_zoom::evaluation::BudgetError::MissingObservation
        )
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::evaluation::Budget::new().charge(
            Some(4097),
            Some(1),
            Some(0)
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::evaluation::BudgetError::Exceeded)
    );
    assert!(
        neural_stream_memory_ir_core::summary_zoom::evaluation::Budget::new()
            .charge(Some(4096), Some(0), Some(0))
            .is_ok()
    );
    assert!(
        neural_stream_memory_ir_core::summary_zoom::evaluation::Budget::new()
            .charge(Some(1), Some(1), Some(1))
            .is_ok()
    );
    Ok(())
}

// A cached prefix cannot exceed the prompt it caches, and calls are bounded
// independently of the token bound.
#[test]
fn cached_prompts_and_call_counts_are_bounded(
) -> Result<(), neural_stream_memory_ir_core::summary_zoom::evaluation::BudgetError> {
    use neural_stream_memory_ir_core::summary_zoom::evaluation::{Budget, BudgetError};
    assert_eq!(
        Budget::new().charge(Some(10), Some(1), Some(11)),
        Err(BudgetError::Exceeded)
    );
    let mut budget = Budget::new();
    for _ in 0..8 {
        budget = budget.charge(Some(1), Some(1), Some(0))?;
    }
    assert_eq!(budget.calls, 8);
    assert_eq!(
        budget.charge(Some(1), Some(1), Some(0)),
        Err(BudgetError::Exceeded)
    );
    let mut exact_total = Budget::new();
    for _ in 0..8 {
        exact_total = exact_total.charge(Some(1024), Some(0), Some(0))?;
    }
    assert_eq!(exact_total.prompt_tokens, 8192);
    Ok(())
}

// Only totals that `new` and accepted calls can produce are charged: more
// cached than prompt tokens, over 4096 prompt tokens per call, or tokens
// without a call are refused, as are totals already over the call or token
// cap. Totals exactly at each bound are charged.
#[test]
fn impossible_charged_totals_are_refused(
) -> Result<(), neural_stream_memory_ir_core::summary_zoom::evaluation::BudgetError> {
    use neural_stream_memory_ir_core::summary_zoom::evaluation::{Budget, BudgetError};

    let totals = |calls, prompt_tokens, output_tokens, cached_prompt_tokens| Budget {
        calls,
        prompt_tokens,
        output_tokens,
        cached_prompt_tokens,
    };
    for impossible in [
        // More cached than prompt tokens.
        totals(1, 10, 0, 11),
        // More than 4096 prompt tokens per call.
        totals(1, 4097, 0, 0),
        // Prompt, output, or cached tokens without any call.
        totals(0, 1, 0, 0),
        totals(0, 0, 1, 0),
        totals(0, 0, 0, 1),
        // Already over the call cap or the token cap.
        totals(9, 0, 0, 0),
        totals(1, 1, 8192, 0),
    ] {
        assert_eq!(
            impossible.charge(Some(1), Some(1), Some(0)),
            Err(BudgetError::Exceeded)
        );
    }
    for (possible, charged) in [
        (totals(0, 0, 0, 0), totals(1, 1, 1, 0)),
        (totals(1, 10, 0, 10), totals(2, 11, 1, 10)),
        (totals(1, 4096, 0, 0), totals(2, 4097, 1, 0)),
        (totals(1, 0, 1, 0), totals(2, 1, 2, 0)),
    ] {
        assert_eq!(possible.charge(Some(1), Some(1), Some(0))?, charged);
    }
    Ok(())
}

// Eight unique claims fit the oracle's inclusive membership limit.
#[test]
fn oracle_accepts_the_eight_claim_boundary() {
    let claims = [
        neural_stream_memory_ir_core::summary_zoom::evaluation::Claim {
            id: "c0",
            bytes: b"value=A0",
            is_target: true,
            slot: 0,
            replaces: &[],
        },
        neural_stream_memory_ir_core::summary_zoom::evaluation::Claim {
            id: "c1",
            bytes: b"value=A1",
            is_target: false,
            slot: 1,
            replaces: &[],
        },
        neural_stream_memory_ir_core::summary_zoom::evaluation::Claim {
            id: "c2",
            bytes: b"value=A2",
            is_target: false,
            slot: 2,
            replaces: &[],
        },
        neural_stream_memory_ir_core::summary_zoom::evaluation::Claim {
            id: "c3",
            bytes: b"value=A3",
            is_target: false,
            slot: 3,
            replaces: &[],
        },
        neural_stream_memory_ir_core::summary_zoom::evaluation::Claim {
            id: "c4",
            bytes: b"value=A4",
            is_target: false,
            slot: 4,
            replaces: &[],
        },
        neural_stream_memory_ir_core::summary_zoom::evaluation::Claim {
            id: "c5",
            bytes: b"value=A5",
            is_target: false,
            slot: 5,
            replaces: &[],
        },
        neural_stream_memory_ir_core::summary_zoom::evaluation::Claim {
            id: "c6",
            bytes: b"value=A6",
            is_target: false,
            slot: 6,
            replaces: &[],
        },
        neural_stream_memory_ir_core::summary_zoom::evaluation::Claim {
            id: "c7",
            bytes: b"value=A7",
            is_target: false,
            slot: 7,
            replaces: &[],
        },
    ];
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::evaluation::resolve(&claims, false),
        Ok(
            neural_stream_memory_ir_core::summary_zoom::evaluation::Resolution::Value {
                value: "A0",
                id: "c0"
            }
        )
    );
}

// Conflicting live claims are returned in stable identifier order, not input order.
#[test]
fn oracle_conflict_ids_are_sorted() {
    use neural_stream_memory_ir_core::summary_zoom::evaluation::{resolve, Claim, Resolution};

    let claims = [
        Claim {
            id: "z-last",
            bytes: b"value=Z",
            is_target: true,
            slot: 1,
            replaces: &[],
        },
        Claim {
            id: "a-first",
            bytes: b"value=A",
            is_target: true,
            slot: 0,
            replaces: &[],
        },
    ];
    assert_eq!(
        resolve(&claims, false),
        Ok(Resolution::Conflict(vec!["a-first", "z-last"]))
    );
}
