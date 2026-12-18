mod bounds;
mod denial;
mod privacy;
mod source;

std::thread_local! {
    static AUDIT: std::cell::RefCell<Vec<neural_stream_memory_ir_core::summary_zoom::coverage::Plan>> = const { std::cell::RefCell::new(Vec::new()) };
    static FAIL_AUDIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(crate) fn take_audit()
-> Result<neural_stream_memory_ir_core::summary_zoom::coverage::Plan, &'static str> {
    AUDIT.with(|slot| slot.borrow_mut().pop().ok_or("coverage audit"))
}

impl neural_stream_memory_ir_shell::summary_zoom::coverage::AuditPort
    for super::ingestion_support::TestHost
{
    fn record_coverage(
        &mut self,
        plan: &neural_stream_memory_ir_core::summary_zoom::coverage::Plan,
    ) -> Result<(), neural_stream_memory_ir_shell::summary_zoom::lineage::Error> {
        if FAIL_AUDIT.with(std::cell::Cell::get) {
            return Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable);
        }
        AUDIT.with(|slot| slot.borrow_mut().push(plan.clone()));
        Ok(())
    }
}

#[test]
fn failed_restricted_audit_refuses_even_admitted_view() -> super::support::TestResult {
    let (mut host, request) = setup(SourceCounts {
        visible: 1,
        hidden: 0,
    })?;
    FAIL_AUDIT.with(|flag| flag.set(true));
    let result = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        &mut host,
        request,
        bounds(),
    );
    FAIL_AUDIT.with(|flag| flag.set(false));
    assert!(matches!(
        result,
        Err(neural_stream_memory_ir_shell::summary_zoom::coverage::Error::Audit)
    ));
    assert_eq!(host.source_reads, 1);
    assert!(host.model_inputs.is_empty());
    Ok(())
}

fn bounds() -> neural_stream_memory_ir_core::summary_zoom::coverage::Bounds {
    neural_stream_memory_ir_core::summary_zoom::coverage::Bounds {
        depth_count: 2,
        fanout_count: 2,
        leaf_count: 2,
        context_tokens: 50,
        total_work_count: 8,
    }
}

struct SourceCounts {
    visible: usize,
    hidden: usize,
}

fn select_image_candidates(
    host: &super::ingestion_support::TestHost,
    request: &mut neural_stream_memory_ir_core::summary_zoom::Request,
) -> Result<(), &'static str> {
    let mut page: Vec<_> = host
        .source_records
        .iter()
        .filter(|row| {
            row.sensitivity == neural_stream_memory_ir_contracts_core::Sensitivity::Public
        })
        .collect();
    page.sort_by(|a, b| {
        (a.content_identity, &a.artifact_id).cmp(&(b.content_identity, &b.artifact_id))
    });
    debug_assert!(page.iter().all(|row| {
        row.sensitivity == neural_stream_memory_ir_contracts_core::Sensitivity::Public
    }));
    let candidate = request
        .image
        .candidates
        .first()
        .ok_or("candidate fixture")?
        .clone();
    request.image.candidates = page
        .into_iter()
        .map(|row| {
            let mut value = candidate.clone();
            value.artifact_id = row.artifact_id.clone();
            value.content_identity = row.content_identity;
            value.family = row.family;
            value.scope = row.scope.clone();
            value.valid_time = row.valid_time;
            value.status = row.status;
            value.sensitivity = row.sensitivity;
            value.conflict = neural_stream_memory_ir_image_core::image::ConflictState::None;
            value
        })
        .collect();
    debug_assert!(request.image.candidates.iter().all(|candidate| {
        candidate.sensitivity == neural_stream_memory_ir_contracts_core::Sensitivity::Public
    }));
    Ok(())
}

fn configured_request() -> Result<neural_stream_memory_ir_core::summary_zoom::Request, &'static str>
{
    let mut request = super::support::request()?;
    request.query.authority.decision_identity = super::support::id(8);
    request.query_policy.max_scan_items = 4;
    request.query.authority.observed_at = 100;
    request.query.authority.valid_until = 200;
    request.query.current_time = Some(110);
    request.image.authority.observed_at = 100;
    request.image.authority.valid_until = 200;
    request.image.current_time = Some(110);
    request.as_of_record_time = 100;
    Ok(request)
}

fn setup(
    counts: SourceCounts,
) -> Result<
    (
        super::ingestion_support::TestHost,
        neural_stream_memory_ir_core::summary_zoom::Request,
    ),
    &'static str,
> {
    let mut host = super::ingestion_support::TestHost::new()?;
    let mut request = configured_request()?;
    for (name, bytes, sensitivity) in [
        (
            "source-a",
            b"alpha".as_slice(),
            neural_stream_memory_ir_contracts_core::Sensitivity::Public,
        ),
        (
            "source-b",
            b"beta".as_slice(),
            neural_stream_memory_ir_contracts_core::Sensitivity::Public,
        ),
        (
            "hidden-1",
            b"secret".as_slice(),
            neural_stream_memory_ir_contracts_core::Sensitivity::Restricted,
        ),
        (
            "hidden-2",
            b"hidden".as_slice(),
            neural_stream_memory_ir_contracts_core::Sensitivity::Restricted,
        ),
    ]
    .into_iter()
    .enumerate()
    .filter(|(index, _)| {
        (*index < counts.visible && *index < 2)
            || (*index >= 2 && *index < counts.hidden.saturating_add(2))
    })
    .map(|(_, entry)| entry)
    {
        let mut record = super::support::record(name, 1)?;
        record.content_identity =
            neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                *blake3::hash(bytes).as_bytes(),
            );
        record.valid_time.until = Some(200);
        record.sensitivity = sensitivity;
        host.source_records.push(record);
        host.source_bytes.push(bytes.to_vec());
    }
    debug_assert_eq!(host.source_records.len(), host.source_bytes.len());
    select_image_candidates(&host, &mut request)?;
    debug_assert_eq!(request.image.candidates.len(), counts.visible.min(2));
    Ok((host, request))
}

#[test]
fn observed_query_and_fresh_admission_build_exact_bounded_tree() -> super::support::TestResult {
    AUDIT.with(|slot| slot.borrow_mut().clear());
    let (mut host, request) = setup(SourceCounts {
        visible: 2,
        hidden: 0,
    })?;
    let response = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        &mut host,
        request,
        bounds(),
    )
    .map_err(|_| "coverage execute")?;
    let neural_stream_memory_ir_shell::summary_zoom::coverage::View::Hierarchy {
        epoch,
        nodes,
        roots,
    } = response.view
    else {
        return Err("authorized hierarchy");
    };
    assert_eq!(epoch, super::support::epoch(2));
    assert_eq!(roots, vec![2]);
    assert_eq!(nodes[2].children, vec![0, 1]);
    assert_eq!(host.source_reads, 2);
    assert!(host.model_inputs.is_empty());
    assert!(!host.admission_audit.is_empty());
    AUDIT.with(|slot| {
        let plans = slot.borrow();
        let plan = &plans[0];
        assert_eq!(plan.nodes.len(), 3);
        assert_eq!(plan.nodes[2].children, vec![0, 1]);
        assert_eq!(plan.roots, vec![2]);
        assert!(plan.exclusions.is_empty());
        assert_eq!(plan.work_count, 5);
    });
    Ok(())
}

// r[verify summary_zoom.invalidation.one_child_is_retracted]
#[test]
fn retracted_source_excludes_only_its_branch_from_fresh_projection() -> super::support::TestResult {
    AUDIT.with(|slot| slot.borrow_mut().clear());
    let (mut host, request) = setup(SourceCounts {
        visible: 2,
        hidden: 0,
    })?;
    host.expose_sources_at_node_epoch = true;
    let mut request = request;
    request.epoch = Some(super::support::epoch(22));
    request.query.epoch = super::support::epoch(22);
    request.as_of_record_time = 110;
    host.graph_versions = Some(
        host.source_records
            .iter()
            .map(
                |record| neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
                    artifact: record.artifact_id.clone(),
                    content: record.content_identity,
                    kind: neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Source,
                    status: if record.artifact_id.as_str() == "source-a" {
                        neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted
                    } else {
                        record.status
                    },
                },
            )
            .collect(),
    );
    let response = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        &mut host,
        request,
        bounds(),
    )
    .map_err(|_| "coverage retraction")?;
    let neural_stream_memory_ir_shell::summary_zoom::coverage::View::Hierarchy {
        nodes, roots, ..
    } = response.view
    else {
        return Err("sibling must remain eligible");
    };
    assert_eq!(roots, vec![0]);
    assert_eq!(nodes.len(), 1);
    assert_eq!(
        nodes[0].leaf.as_ref().ok_or("raw sibling")?.source,
        host.source_records[1].content_identity
    );
    let audit = take_audit()?;
    assert_eq!(audit.exclusions.len(), 1);
    assert_eq!(audit.exclusions[0].artifact.as_str(), "source-a");
    assert_eq!(host.source_reads, 1);
    Ok(())
}

// A shared node/descendant epoch reuses one authoritative record-time lookup.
#[test]
fn source_cutoffs_reuse_one_record_time_for_equal_epochs() -> super::support::TestResult {
    let (mut host, request) = setup(SourceCounts {
        visible: 1,
        hidden: 0,
    })?;
    let response = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        &mut host,
        request,
        bounds(),
    )
    .map_err(|_| "coverage execute")?;
    assert!(matches!(
        response.view,
        neural_stream_memory_ir_shell::summary_zoom::coverage::View::Hierarchy { .. }
    ));
    assert_eq!(host.epoch_record_time_calls, 2);
    Ok(())
}

// Raw-source availability is never returned when its restricted audit fails.
#[test]
fn failed_source_admission_audit_refuses_before_reading_source() -> super::support::TestResult {
    let (mut host, request) = setup(SourceCounts {
        visible: 1,
        hidden: 0,
    })?;
    host.admission_audit_failure = true;
    let result = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        &mut host,
        request,
        bounds(),
    );
    assert!(matches!(
        result,
        Err(neural_stream_memory_ir_shell::summary_zoom::coverage::Error::Audit)
    ));
    assert_eq!(host.admission_audit_calls, 1);
    assert_eq!(host.source_reads, 0);
    Ok(())
}

// Raw sources use their recorded admission facts, never a prospective-node snapshot.
#[test]
fn source_admission_uses_recorded_facts_before_reading_source() -> super::support::TestResult {
    let (mut host, request) = setup(SourceCounts {
        visible: 1,
        hidden: 0,
    })?;
    let response = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        &mut host,
        request,
        bounds(),
    )
    .map_err(|_| "coverage execute")?;
    assert!(matches!(
        response.view,
        neural_stream_memory_ir_shell::summary_zoom::coverage::View::Hierarchy { .. }
    ));
    assert_eq!(host.source_reads, 1);
    Ok(())
}
