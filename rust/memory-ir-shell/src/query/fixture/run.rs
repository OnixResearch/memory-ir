/// Run the deterministic query, accelerator, snapshot, and recall campaign.
pub fn evaluate_campaign()
-> Result<super::model::CampaignOutput, super::super::issue::OperationFailure> {
    let cases = vec![
        base()?,
        index()?,
        cache()?,
        missing()?,
        partial()?,
        stale()?,
        duplicate()?,
        corrupt()?,
        unauthorized()?,
        stale_continuation()?,
        recall_expansion()?,
        retained_snapshot()?,
    ];
    let is_all_passed = cases.iter().all(|row| row.passed);
    let case_count =
        u32::try_from(cases.len()).map_err(|_| super::super::issue::OperationFailure::Fixture)?;
    debug_assert_eq!(case_count, 12);
    debug_assert!(!cases.is_empty());
    Ok(super::model::CampaignOutput {
        schema: "neural-stream.memory-repository-query-campaign.v1",
        verdict: if is_all_passed {
            "MEMORY_REPOSITORY_QUERY_CONFORMANT"
        } else {
            "MEMORY_REPOSITORY_QUERY_INCOMPLETE"
        },
        ordering_blake3: super::super::evidence::identity_hex(
            super::sample::policy().ordering_identity,
        ),
        case_count,
        all_passed: is_all_passed,
        cases,
        non_claims: vec![
            "bounded query conformance does not prove semantic relevance",
            "an index or cache cannot admit an artifact or authorize its use",
            "complete means complete only within exact filters and bounds",
            "the campaign proves no memory benefit or unbounded search property",
        ],
    })
}

fn base() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    normal(super::render::Input {
        id: "base-scan",
        mode: super::adapter::Mode::Exact,
        source: super::super::flow::Source::Authoritative,
        expected: expected("authoritative", (1, 0)),
    })
}

fn index() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    normal(super::render::Input {
        id: "index-match",
        mode: super::adapter::Mode::Exact,
        source: super::super::flow::Source::Index,
        expected: expected("index", (1, 1)),
    })
}

fn cache() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    normal(super::render::Input {
        id: "cache-match",
        mode: super::adapter::Mode::Exact,
        source: super::super::flow::Source::Cache,
        expected: expected("cache", (1, 1)),
    })
}

fn missing() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    normal(super::render::Input {
        id: "index-missing",
        mode: super::adapter::Mode::Missing,
        source: super::super::flow::Source::Index,
        expected: expected("authoritative:accelerator-missing", (1, 1)),
    })
}

fn partial() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    normal(super::render::Input {
        id: "index-partial",
        mode: super::adapter::Mode::Partial,
        source: super::super::flow::Source::Index,
        expected: expected("authoritative:result-mismatch", (1, 1)),
    })
}

fn stale() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    normal(super::render::Input {
        id: "cache-stale",
        mode: super::adapter::Mode::Stale,
        source: super::super::flow::Source::Cache,
        expected: expected("authoritative:binding-mismatch", (1, 1)),
    })
}

fn duplicate() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    normal(super::render::Input {
        id: "index-duplicate",
        mode: super::adapter::Mode::Duplicate,
        source: super::super::flow::Source::Index,
        expected: expected("authoritative:result-mismatch", (1, 1)),
    })
}

fn corrupt() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    normal(super::render::Input {
        id: "cache-corrupt",
        mode: super::adapter::Mode::Corrupt,
        source: super::super::flow::Source::Cache,
        expected: expected("authoritative:result-mismatch", (1, 1)),
    })
}

fn normal(
    input: super::render::Input,
) -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    super::render::execute(input)
}

const fn expected(outcome: &'static str, calls: (u32, u32)) -> super::render::Expected {
    super::render::Expected {
        outcome,
        base_calls: calls.0,
        accelerator_calls: calls.1,
    }
}

pub(super) struct RejectedCase {
    id: &'static str,
    outcome: &'static str,
    request: neural_stream_memory_ir_query_core::query::Request,
}

fn unauthorized() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    let mut request = super::sample::request()?;
    request
        .filters
        .fields
        .push(neural_stream_memory_ir_query_core::query::Field::Content);
    rejected_case(RejectedCase {
        id: "unauthorized-field",
        outcome: "rejected:authority-denied",
        request,
    })
}

fn stale_continuation() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    let mut request = super::sample::request()?;
    let mut continuation = super::sample::continuation(&request)?;
    continuation.epoch = super::sample::epoch(99);
    request.continuation = Some(continuation);
    rejected_case(RejectedCase {
        id: "stale-continuation",
        outcome: "rejected:stale-continuation",
        request,
    })
}

pub(super) fn rejected_case(
    input: RejectedCase,
) -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    let mut adapter = super::adapter::Harness::new(super::adapter::Mode::Exact);
    let result = super::super::flow::execute(
        &mut adapter,
        input.request,
        super::sample::policy(),
        super::super::flow::Source::Index,
    );
    debug_assert_eq!(adapter.base_calls, 0);
    debug_assert_eq!(adapter.accelerator_calls, 0);
    let is_expected = matches!(
        (&result, input.outcome),
        (
            Err(super::super::issue::OperationFailure::Domain(
                neural_stream_memory_ir_query_core::query::Error::AuthorityDenied
            )),
            "rejected:authority-denied"
        ) | (
            Err(super::super::issue::OperationFailure::Domain(
                neural_stream_memory_ir_query_core::query::Error::StaleContinuation
            )),
            "rejected:stale-continuation"
        )
    );
    Ok(super::render::rejected(super::render::RejectedInput {
        id: input.id,
        outcome: input.outcome,
        adapter: &adapter,
        is_passed: is_expected && adapter.base_calls == 0,
    }))
}

fn recall_expansion() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    let mut adapter = super::adapter::Harness::new(super::adapter::Mode::Exact);
    let result = super::super::flow::recall(
        &mut adapter,
        super::sample::request()?,
        &super::sample::proposal(
            "task:other",
            neural_stream_memory_ir_contracts_core::Sensitivity::Restricted,
        )?,
        super::sample::policy(),
        super::super::flow::Source::Cache,
    );
    debug_assert_eq!(adapter.base_calls, 0);
    debug_assert_eq!(adapter.accelerator_calls, 0);
    let is_expected = matches!(
        result,
        Err(super::super::issue::OperationFailure::Domain(
            neural_stream_memory_ir_query_core::query::Error::RecallExpansion
        ))
    ) && adapter.base_calls == 0;
    Ok(super::render::rejected(super::render::RejectedInput {
        id: "recall-expansion",
        outcome: "rejected:recall-expansion",
        adapter: &adapter,
        is_passed: is_expected,
    }))
}

fn retained_snapshot() -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    let mut request = super::sample::request()?;
    request.epoch = super::sample::epoch(7);
    request.continuation = Some(super::sample::continuation(&request)?);
    let mut adapter = super::adapter::Harness::new(super::adapter::Mode::Exact);
    let response = super::super::flow::execute(
        &mut adapter,
        request,
        super::sample::policy(),
        super::super::flow::Source::Cache,
    )?;
    let result_items = u32::try_from(response.page.records.len())
        .map_err(|_| super::super::issue::OperationFailure::Fixture)?;
    debug_assert_eq!(adapter.base_calls, 1);
    debug_assert_eq!(adapter.accelerator_calls, 1);
    let is_expected = response.receipt.selected_source
        == super::super::evidence::SelectedSource::Cache
        && response.receipt.epoch_blake3 == "07".repeat(32);
    Ok(super::model::CaseRow {
        id: "retained-snapshot-continuation",
        outcome: "cache:retained-epoch".to_string(),
        base_calls: adapter.base_calls,
        accelerator_calls: adapter.accelerator_calls,
        result_items,
        truncated: response.page.truncated,
        complete: response.page.complete,
        receipt_blake3: Some(response.receipt.receipt_blake3),
        passed: is_expected,
    })
}

/// Campaign tests. They run wherever this module compiles; the case service
/// includes it by `#[path]` and exercises it in the extracted repository.
#[cfg(test)]
mod campaign_tests {
    use super::evaluate_campaign;

    fn row<'a>(
        output: &'a super::super::model::CampaignOutput,
        id: &str,
    ) -> &'a super::super::model::CaseRow {
        output
            .cases
            .iter()
            .find(|row| row.id == id)
            .expect("campaign case must exist")
    }

    /// Every case passes, the run is deterministic, and accepted rows differ
    /// from rejected rows exactly where the campaign claims.
    #[test]
    fn campaign_is_conformant_and_deterministic() {
        let first = evaluate_campaign().expect("campaign must evaluate");
        assert_eq!(first.case_count, 12);
        assert_eq!(first.verdict, "MEMORY_REPOSITORY_QUERY_CONFORMANT");
        assert!(first.all_passed);
        assert!(first.cases.iter().all(|case| case.passed));
        assert_eq!(first.non_claims.len(), 4);
        assert_eq!(
            first.ordering_blake3,
            super::super::super::evidence::identity_hex(
                super::super::sample::policy().ordering_identity
            )
        );

        let second = evaluate_campaign().expect("campaign must evaluate twice");
        assert_eq!(first, second);

        let base = row(&first, "base-scan");
        assert_eq!(base.outcome, "authoritative");
        assert_eq!(base.base_calls, 1);
        assert_eq!(base.accelerator_calls, 0);
        assert!(base.receipt_blake3.is_some());

        let index = row(&first, "index-match");
        assert_eq!(index.outcome, "index");
        assert_eq!(index.accelerator_calls, 1);

        for id in [
            "unauthorized-field",
            "stale-continuation",
            "recall-expansion",
        ] {
            let rejected = row(&first, id);
            assert_eq!(rejected.base_calls, 0);
            assert_eq!(rejected.accelerator_calls, 0);
            assert!(rejected.receipt_blake3.is_none());
            assert!(rejected.outcome.starts_with("rejected:"));
            // A refused query returned no page, so it claims neither a complete
            // nor a truncated one.
            assert!(!rejected.complete);
            assert!(!rejected.truncated);
        }
    }

    /// A row whose observed outcome or call counts differ from its expectation is
    /// reported failed, so the campaign verdict cannot hide a regression.
    #[test]
    fn a_row_that_misses_its_expectation_is_reported_failed() {
        let passed = |outcome, calls| {
            super::normal(super::super::render::Input {
                id: "base-scan",
                mode: super::super::adapter::Mode::Exact,
                source: super::super::super::flow::Source::Authoritative,
                expected: super::expected(outcome, calls),
            })
            .expect("row must render")
            .passed
        };
        assert!(passed("authoritative", (1, 0)));
        assert!(!passed("index", (1, 0)));
        assert!(!passed("authoritative", (2, 0)));
        assert!(!passed("authoritative", (1, 1)));
    }

    /// The retained-snapshot receipt differs from the same query without its continuation.
    #[test]
    fn retained_snapshot_uses_its_continuation() {
        let retained = super::retained_snapshot()
            .expect("retained snapshot case must evaluate")
            .receipt_blake3
            .expect("retained snapshot must emit a receipt");

        let mut request = super::super::sample::request().unwrap();
        request.epoch = super::super::sample::epoch(7);
        let mut adapter = super::super::adapter::Harness::new(super::super::adapter::Mode::Exact);
        let without_continuation = super::super::super::flow::execute(
            &mut adapter,
            request,
            super::super::sample::policy(),
            super::super::super::flow::Source::Cache,
        )
        .expect("query without continuation must evaluate")
        .receipt
        .receipt_blake3;

        assert_ne!(retained, without_continuation);
    }
}
