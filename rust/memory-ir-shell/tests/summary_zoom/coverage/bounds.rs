#[test]
fn one_leaf_budget_reads_only_one_authorized_source() -> super::super::support::TestResult {
    super::AUDIT.with(|slot| slot.borrow_mut().clear());
    let (mut host, request) = super::setup(super::SourceCounts {
        visible: 2,
        hidden: 0,
    })?;
    let mut limit = super::bounds();
    limit.leaf_count = 1;
    let response =
        neural_stream_memory_ir_shell::summary_zoom::coverage::execute(&mut host, request, limit)
            .map_err(|_| "bounded one-leaf projection")?;
    assert_eq!(
        response.view,
        neural_stream_memory_ir_shell::summary_zoom::coverage::View::Unavailable
    );
    assert_eq!(host.source_reads, 1);
    assert!(host.model_inputs.is_empty());
    super::AUDIT.with(|slot| {
        let plans = slot.borrow();
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].nodes.len(), 1);
        assert_eq!(plans[0].exclusions.len(), 1);
        assert_eq!(
            plans[0].exclusions[0].reason,
            neural_stream_memory_ir_core::summary_zoom::coverage::Reason::Truncated
        );
    });
    Ok(())
}

#[test]
fn context_budget_excludes_source_before_byte_read() -> super::super::support::TestResult {
    let (mut host, request) = super::setup(super::SourceCounts {
        visible: 2,
        hidden: 0,
    })?;
    let mut limit = super::bounds();
    limit.context_tokens = 1;
    let response =
        neural_stream_memory_ir_shell::summary_zoom::coverage::execute(&mut host, request, limit)
            .map_err(|_| "bounded context projection")?;
    assert_eq!(
        response.view,
        neural_stream_memory_ir_shell::summary_zoom::coverage::View::Unavailable
    );
    assert_eq!(host.source_reads, 0);
    assert!(host.model_inputs.is_empty());
    Ok(())
}

#[test]
fn work_budget_excludes_source_before_byte_read() -> super::super::support::TestResult {
    let (mut host, request) = super::setup(super::SourceCounts {
        visible: 2,
        hidden: 0,
    })?;
    let mut limit = super::bounds();
    limit.total_work_count = 2;
    let response =
        neural_stream_memory_ir_shell::summary_zoom::coverage::execute(&mut host, request, limit)
            .map_err(|_| "bounded work projection")?;
    assert_eq!(
        response.view,
        neural_stream_memory_ir_shell::summary_zoom::coverage::View::Unavailable
    );
    assert_eq!(host.source_reads, 0);
    assert!(host.model_inputs.is_empty());
    Ok(())
}

fn assert_bounds_fail_before_query(
    limit: neural_stream_memory_ir_core::summary_zoom::coverage::Bounds,
    visible: usize,
) -> super::super::support::TestResult {
    let (mut host, request) = super::setup(super::SourceCounts { visible, hidden: 0 })?;
    assert!(matches!(
        neural_stream_memory_ir_shell::summary_zoom::coverage::execute(&mut host, request, limit),
        Err(
            neural_stream_memory_ir_shell::summary_zoom::coverage::Error::Plan(
                neural_stream_memory_ir_core::summary_zoom::coverage::Error::Bounds
            )
        )
    ));
    assert!(host.query_epochs.is_empty());
    assert_eq!(host.source_reads, 0);
    Ok(())
}

// The fan-out lower bound is inclusive at two and rejects one before scanning.
#[test]
fn fanout_below_minimum_is_rejected_before_query() -> super::super::support::TestResult {
    let mut limit = super::bounds();
    limit.fanout_count = 1;
    assert_bounds_fail_before_query(limit, 1)
}

// Fan-out above the declared maximum is rejected before scanning.
#[test]
fn fanout_above_maximum_is_rejected_before_query() -> super::super::support::TestResult {
    let mut limit = super::bounds();
    limit.fanout_count = 65;
    assert_bounds_fail_before_query(limit, 1)
}

// Depth above the declared maximum is rejected before scanning.
#[test]
fn depth_above_maximum_is_rejected_before_query() -> super::super::support::TestResult {
    let mut limit = super::bounds();
    limit.depth_count = 17;
    assert_bounds_fail_before_query(limit, 1)
}

// Both upper structural bounds are inclusive at their declared maxima.
#[test]
fn fanout_and_depth_maxima_are_accepted() -> super::super::support::TestResult {
    let (mut host, request) = super::setup(super::SourceCounts {
        visible: 1,
        hidden: 0,
    })?;
    let mut limit = super::bounds();
    limit.fanout_count = 64;
    limit.depth_count = 16;
    let response =
        neural_stream_memory_ir_shell::summary_zoom::coverage::execute(&mut host, request, limit)
            .map_err(|_| "inclusive structural maxima")?;
    let neural_stream_memory_ir_shell::summary_zoom::coverage::View::Hierarchy {
        nodes, roots, ..
    } = response.view
    else {
        return Err("inclusive structural maxima retain the admitted leaf");
    };
    assert_eq!(roots, [0]);
    assert_eq!(nodes.len(), 1);
    Ok(())
}

// A zero leaf allowance is invalid even when every other bound is valid.
#[test]
fn zero_leaf_limit_is_rejected_before_query() -> super::super::support::TestResult {
    let mut limit = super::bounds();
    limit.leaf_count = 0;
    assert_bounds_fail_before_query(limit, 1)
}

// A zero context allowance is invalid even when every other bound is valid.
#[test]
fn zero_context_limit_is_rejected_before_query() -> super::super::support::TestResult {
    let mut limit = super::bounds();
    limit.context_tokens = 0;
    assert_bounds_fail_before_query(limit, 1)
}

// Work must cover the requested page bound before an authoritative scan.
#[test]
fn work_below_requested_page_bound_is_rejected_before_query() -> super::super::support::TestResult {
    let mut limit = super::bounds();
    limit.total_work_count = 1;
    assert_bounds_fail_before_query(limit, 1)
}

// Source admission is decided at the request's valid-time start. A request
// without one is refused as a plan input before the query runs, never
// reported as a failed audit write; with its start it still projects.
#[test]
fn missing_valid_time_start_is_rejected_before_query() -> super::super::support::TestResult {
    let (mut host, mut request) = super::setup(super::SourceCounts {
        visible: 1,
        hidden: 0,
    })?;
    let from = request.query.filters.valid_time.from;
    assert!(from.is_some());
    request.query.filters.valid_time.from = None;
    assert!(matches!(
        neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
            &mut host,
            request.clone(),
            super::bounds()
        ),
        Err(
            neural_stream_memory_ir_shell::summary_zoom::coverage::Error::Plan(
                neural_stream_memory_ir_core::summary_zoom::coverage::Error::Input
            )
        )
    ));
    assert!(host.query_epochs.is_empty());
    assert_eq!(host.source_reads, 0);
    assert_eq!(host.admission_audit_calls, 0);
    request.query.filters.valid_time.from = from;
    let response = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        &mut host,
        request,
        super::bounds(),
    )
    .map_err(|_| "projection with a valid-time start")?;
    assert!(matches!(
        response.view,
        neural_stream_memory_ir_shell::summary_zoom::coverage::View::Hierarchy { .. }
    ));
    Ok(())
}
