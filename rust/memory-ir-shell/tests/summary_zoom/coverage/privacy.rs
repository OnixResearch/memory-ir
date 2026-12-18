#[test]
fn hidden_zero_one_two_identical_public_response_distinct_audit()
-> super::super::support::TestResult {
    super::AUDIT.with(|slot| slot.borrow_mut().clear());
    for hidden in 0..=2 {
        let (mut host, request) = super::setup(super::SourceCounts { visible: 0, hidden })?;
        let response = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
            &mut host,
            request,
            super::bounds(),
        )
        .map_err(|_| "hidden coverage")?;
        assert_eq!(
            response.view,
            neural_stream_memory_ir_shell::summary_zoom::coverage::View::Unavailable
        );
        assert_eq!(host.source_reads, 0);
        assert!(host.model_inputs.is_empty());
    }
    super::AUDIT.with(|slot| {
        let plans = slot.borrow();
        assert_eq!(plans.len(), 3);
        assert_eq!(plans[0].exclusions.len(), 0);
        assert_eq!(plans[1].exclusions.len(), 1);
        assert_eq!(plans[2].exclusions.len(), 2);
        assert!(plans[1].exclusions.iter().all(|entry| entry.reason
            == neural_stream_memory_ir_core::summary_zoom::coverage::Reason::Query));
    });
    Ok(())
}

#[test]
fn hidden_sources_do_not_change_admitted_leaf_shape() -> super::super::support::TestResult {
    super::AUDIT.with(|slot| slot.borrow_mut().clear());
    let mut views = Vec::with_capacity(3);
    for hidden in 0..=2 {
        let (mut host, request) = super::setup(super::SourceCounts { visible: 1, hidden })?;
        let response = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
            &mut host,
            request,
            super::bounds(),
        )
        .map_err(|_| "visible source and hidden exclusions")?;
        assert_eq!(host.source_reads, 1);
        assert!(host.model_inputs.is_empty());
        views.push(response.view);
    }
    assert_eq!(views[0], views[1]);
    assert_eq!(views[1], views[2]);
    super::AUDIT.with(|slot| {
        let plans = slot.borrow();
        assert_eq!(plans[0].exclusions.len(), 0);
        assert_eq!(plans[1].exclusions.len(), 1);
        assert_eq!(plans[2].exclusions.len(), 2);
    });
    Ok(())
}

#[test]
fn exhausted_context_and_work_hide_zero_one_two_sources_equally()
-> super::super::support::TestResult {
    for is_context_bound in [true, false] {
        let mut first_view = None;
        for hidden_count in 0..=2 {
            super::AUDIT.with(|slot| slot.borrow_mut().clear());
            let (mut host, request) = super::setup(super::SourceCounts {
                visible: 2,
                hidden: hidden_count,
            })?;
            let mut bounds = super::bounds();
            if is_context_bound {
                bounds.context_tokens = 1;
            } else {
                bounds.total_work_count = 2;
            }
            let response = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
                &mut host, request, bounds,
            )
            .map_err(|_| "exhausted coverage")?;
            assert_eq!(
                response.view,
                neural_stream_memory_ir_shell::summary_zoom::coverage::View::Unavailable
            );
            if let Some(view) = &first_view {
                assert_eq!(&response.view, view);
            } else {
                first_view = Some(response.view);
            }
            assert_eq!(host.source_reads, 0);
            assert!(host.model_inputs.is_empty());
            let audit = super::take_audit()?;
            assert!(audit.nodes.is_empty());
            let query_exclusions = audit
                .exclusions
                .iter()
                .filter(|entry| {
                    entry.reason
                        == neural_stream_memory_ir_core::summary_zoom::coverage::Reason::Query
                })
                .map(|entry| entry.artifact.as_str());
            assert!(query_exclusions.eq(["hidden-1", "hidden-2"][..hidden_count].iter().copied()));
        }
    }
    Ok(())
}
