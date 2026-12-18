mod ingestion_support {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/ingestion/support/mod.rs"
    ));
}
mod coverage;
#[path = "lineage/controls.rs"]
mod lineage_controls;
#[path = "../../../memory-ir-core/tests/summary_zoom/support.rs"]
mod support;

type ScanResult = Result<
    neural_stream_memory_ir_shell::query::ScanObservation,
    neural_stream_memory_ir_shell::query::OperationFailure,
>;
type AcceleratedScanResult = Result<
    Option<neural_stream_memory_ir_shell::query::ScanObservation>,
    neural_stream_memory_ir_shell::query::OperationFailure,
>;

struct Repository {
    records: Vec<neural_stream_memory_ir_query_core::query::Record>,
    scans: u32,
    accelerators: u32,
    receipts: u32,
}

impl Repository {
    fn new(records: Vec<neural_stream_memory_ir_query_core::query::Record>) -> Self {
        Self {
            records,
            scans: 0,
            accelerators: 0,
            receipts: 0,
        }
    }
}

impl neural_stream_memory_ir_shell::query::RepositoryPort for Repository {
    fn authoritative_scan(
        &mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
    ) -> ScanResult {
        self.scans = self.scans.saturating_add(1);
        Ok(neural_stream_memory_ir_shell::query::ScanObservation {
            binding: neural_stream_memory_ir_query_core::query::Binding::from_plan(plan),
            records: self.records.clone(),
            adapter_identity: support::id(60),
            complete: true,
        })
    }

    fn accelerated_scan(
        &mut self,
        _plan: &neural_stream_memory_ir_query_core::query::Plan,
        _kind: neural_stream_memory_ir_query_core::query::Kind,
    ) -> AcceleratedScanResult {
        self.accelerators = self.accelerators.saturating_add(1);
        Err(neural_stream_memory_ir_shell::query::OperationFailure::AcceleratorAdapter)
    }
}

impl neural_stream_memory_ir_shell::query::ReceiptPort for Repository {
    fn record(
        &mut self,
        _receipt: &neural_stream_memory_ir_shell::query::Receipt,
    ) -> Result<(), neural_stream_memory_ir_shell::query::OperationFailure> {
        self.receipts = self.receipts.saturating_add(1);
        Ok(())
    }
}

// r[verify summary_zoom.boundary.ambient_current_repository_is_requested]
#[test]
fn absent_epoch_refuses_all_ports_and_real_query_selects_one_source() -> support::TestResult {
    let mut host = Repository::new(support::records()?);
    let mut missing = support::request()?;
    missing.epoch = None;
    let denied = neural_stream_memory_ir_shell::summary_zoom::execute(&mut host, missing);
    assert!(matches!(
        denied,
        Err(neural_stream_memory_ir_shell::summary_zoom::Error::Domain(
            neural_stream_memory_ir_core::summary_zoom::Error::MissingEpoch
        ))
    ));
    assert_eq!(host.scans, 0);
    assert_eq!(host.accelerators, 0);
    assert_eq!(host.receipts, 0);
    let mut zero = support::request()?;
    zero.epoch = Some(support::epoch(0));
    let mut mismatch = support::request()?;
    mismatch.epoch = Some(support::epoch(9));
    for request in [zero, mismatch] {
        assert!(matches!(
            neural_stream_memory_ir_shell::summary_zoom::execute(&mut host, request),
            Err(neural_stream_memory_ir_shell::summary_zoom::Error::Domain(
                _
            ))
        ));
    }
    assert_eq!(host.scans, 0);
    assert_eq!(host.accelerators, 0);
    assert_eq!(host.receipts, 0);
    let accepted =
        neural_stream_memory_ir_shell::summary_zoom::execute(&mut host, support::request()?)
            .map_err(|_| "authorized query and image must complete")?;
    assert_eq!(host.scans, 1);
    assert_eq!(host.accelerators, 0);
    assert_eq!(host.receipts, 1);
    assert_eq!(accepted.plan.image.selected.len(), 1);
    assert_eq!(
        accepted.plan.image.selected[0].artifact_id.as_str(),
        "source-a"
    );
    assert_eq!(
        accepted.query_receipt.selected_source,
        neural_stream_memory_ir_shell::query::SelectedSource::Authoritative
    );
    let repeated =
        neural_stream_memory_ir_shell::summary_zoom::execute(&mut host, support::request()?)
            .map_err(|_| "exact retry must complete")?;
    assert_eq!(accepted, repeated);
    assert_eq!(host.scans, 2);
    assert_eq!(host.accelerators, 0);
    assert_eq!(host.receipts, 2);
    Ok(())
}

// r[verify summary_zoom.boundary.explicit_inputs_are_replayed]
#[test]
fn wrong_parent_content_from_observed_scan_cannot_enter_image() -> support::TestResult {
    let mut records = support::records()?;
    records[0].content_identity = support::id(99);
    let mut host = Repository::new(records);
    let result =
        neural_stream_memory_ir_shell::summary_zoom::execute(&mut host, support::request()?);
    assert!(matches!(
        result,
        Err(neural_stream_memory_ir_shell::summary_zoom::Error::Domain(
            neural_stream_memory_ir_core::summary_zoom::Error::CandidateMismatch
        ))
    ));
    assert_eq!(host.scans, 1);
    assert_eq!(host.accelerators, 0);
    assert_eq!(host.receipts, 1);
    Ok(())
}
