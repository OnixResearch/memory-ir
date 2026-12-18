// r[verify summary_zoom.boundary.explicit_inputs_are_replayed]
#[test]
fn exact_binding_rejects_changed_prior_artifact() -> super::support::TestResult {
    let mut request = super::support::request()?;
    request.query.continuation = Some(neural_stream_memory_ir_query_core::query::Continuation {
        identity: super::support::id(70),
        epoch: super::support::epoch(2),
        policy_identity: super::support::id(40),
        filters_identity: super::support::id(5),
        ordering_identity: super::support::id(41),
        last_content_identity: super::support::id(10),
        last_artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse("source-prior")
            .map_err(|_| "prior id")?,
    });
    let query = neural_stream_memory_ir_query_core::query::plan(
        request.query.clone(),
        super::support::query_policy(),
    )
    .map_err(|_| "query plan")?;
    let accepted = neural_stream_memory_ir_core::summary_zoom::complete(
        neural_stream_memory_ir_core::summary_zoom::prepare(request.clone())
            .map_err(|_| "prepare")?,
        neural_stream_memory_ir_query_core::query::scan(&query, super::support::records()?)
            .map_err(|_| "scan")?,
    )
    .map_err(|_| "bound page")?;
    assert_eq!(accepted.image.selected.len(), 1);
    assert_eq!(
        accepted
            .query
            .continuation
            .as_ref()
            .map(|value| value.last_artifact_id.as_str()),
        Some("source-prior")
    );
    let mut changed =
        neural_stream_memory_ir_query_core::query::scan(&query, super::support::records()?)
            .map_err(|_| "scan")?;
    changed.binding.boundary_artifact_id = Some(
        neural_stream_memory_ir_contracts_core::ArtifactId::parse("other-prior")
            .map_err(|_| "other id")?,
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::complete(
            neural_stream_memory_ir_core::summary_zoom::prepare(request).map_err(|_| "prepare")?,
            changed,
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::Error::PageMismatch)
    );
    Ok(())
}

// A continuation page returns only records after its prior boundary: a scan
// excludes every record at or before it, so returning one is inconsistent.
#[test]
fn continuation_page_returns_only_records_after_its_boundary() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::{complete, prepare, Error, Plan};

    let returned = |plan: Plan| -> Vec<String> {
        plan.query_records
            .into_iter()
            .map(|record| record.artifact_id.as_str().to_owned())
            .collect()
    };
    // At source-a's own key, and after it with the same content identity.
    for prior in ["source-a", "source-b"] {
        let mut request = super::support::request()?;
        request.query.continuation =
            Some(neural_stream_memory_ir_query_core::query::Continuation {
                identity: super::support::id(70),
                epoch: super::support::epoch(2),
                policy_identity: super::support::id(40),
                filters_identity: super::support::id(5),
                ordering_identity: super::support::id(41),
                last_content_identity: super::support::id(11),
                last_artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(prior)
                    .map_err(|_| "prior id")?,
            });
        let query = neural_stream_memory_ir_query_core::query::plan(
            request.query.clone(),
            super::support::query_policy(),
        )
        .map_err(|_| "query plan")?;
        let scanned =
            neural_stream_memory_ir_query_core::query::scan(&query, super::support::records()?)
                .map_err(|_| "scan")?;
        let mut resumed = request.clone();
        resumed
            .image
            .candidates
            .retain(|candidate| candidate.artifact_id.as_str() == "source-b");
        assert_eq!(
            complete(prepare(resumed).map_err(|_| "prepare")?, scanned.clone()).map(returned),
            Ok(vec!["source-b".to_owned()])
        );

        let mut forged = scanned;
        forged
            .records
            .insert(0, super::support::record("source-a", 11)?);
        forged.exclusions.clear();
        forged.eligible_items = 2;
        assert_eq!(
            complete(
                prepare(request.clone()).map_err(|_| "prepare")?,
                forged.clone()
            )
            .map(returned),
            Err(Error::PageMismatch)
        );
        // Every record is checked, ahead of the page order check.
        forged.records.reverse();
        assert_eq!(
            complete(prepare(request).map_err(|_| "prepare")?, forged).map(returned),
            Err(Error::PageMismatch)
        );
    }
    Ok(())
}
