pub(super) struct Expected {
    pub(super) outcome: &'static str,
    pub(super) base_calls: u32,
    pub(super) accelerator_calls: u32,
}

pub(super) struct Input {
    pub(super) id: &'static str,
    pub(super) mode: super::adapter::Mode,
    pub(super) source: super::super::flow::Source,
    pub(super) expected: Expected,
}

pub(super) fn execute(
    input: Input,
) -> Result<super::model::CaseRow, super::super::issue::OperationFailure> {
    let mut adapter = super::adapter::Harness::new(input.mode);
    let response = super::super::flow::execute(
        &mut adapter,
        super::sample::request()?,
        super::sample::policy(),
        input.source,
    )?;
    let outcome = outcome_label(&response.receipt);
    let result_items = u32::try_from(response.page.records.len())
        .map_err(|_| super::super::issue::OperationFailure::Fixture)?;
    let is_passed = outcome == input.expected.outcome
        && adapter.base_calls == input.expected.base_calls
        && adapter.accelerator_calls == input.expected.accelerator_calls;
    debug_assert_eq!(adapter.receipts.len(), 1);
    debug_assert!(!response.receipt.relevance_verified);
    Ok(super::model::CaseRow {
        id: input.id,
        outcome,
        base_calls: adapter.base_calls,
        accelerator_calls: adapter.accelerator_calls,
        result_items,
        truncated: response.page.truncated,
        complete: response.page.complete,
        receipt_blake3: Some(response.receipt.receipt_blake3),
        passed: is_passed,
    })
}

pub(super) fn outcome_label(receipt: &super::super::evidence::Receipt) -> String {
    let source = if receipt.selected_source == super::super::evidence::SelectedSource::Index {
        "index"
    } else if receipt.selected_source == super::super::evidence::SelectedSource::Cache {
        "cache"
    } else {
        "authoritative"
    };
    receipt.fallback.map_or_else(
        || source.to_string(),
        |fallback| format!("{source}:{fallback}"),
    )
}

pub(super) struct RejectedInput<'a> {
    pub(super) id: &'static str,
    pub(super) outcome: &'static str,
    pub(super) adapter: &'a super::adapter::Harness,
    pub(super) is_passed: bool,
}

pub(super) fn rejected(input: RejectedInput<'_>) -> super::model::CaseRow {
    super::model::CaseRow {
        id: input.id,
        outcome: input.outcome.to_string(),
        base_calls: input.adapter.base_calls,
        accelerator_calls: input.adapter.accelerator_calls,
        result_items: 0,
        truncated: false,
        complete: false,
        receipt_blake3: None,
        passed: input.is_passed,
    }
}
