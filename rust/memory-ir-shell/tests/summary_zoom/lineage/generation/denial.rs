pub(super) fn assert_tampered_request_denied(
    host: &mut super::super::super::super::ingestion_support::TestHost,
    source: &neural_stream_memory_ir_query_core::query::Request,
    policy: neural_stream_memory_ir_query_core::query::Policy,
    bound: &super::Bound,
) -> Result<(), &'static str> {
    let mut tampered_request = bound.request.clone();
    tampered_request.image.candidates.pop();
    let retained_items = bound
        .request
        .image
        .candidates
        .len()
        .checked_sub(1)
        .ok_or("candidate fixture")?;
    assert_eq!(tampered_request.image.candidates.len(), retained_items);
    assert!(
        neural_stream_memory_ir_shell::summary_zoom::coverage::bind_published(
            host,
            neural_stream_memory_ir_shell::summary_zoom::coverage::Binding {
                request: tampered_request,
                bounds: bound.bounds,
                group_index: bound.root_index,
                node_request: bound.node.clone(),
                node_policy: policy,
                source: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                    request: source.clone(),
                    policy,
                },
                artifact: &bound.artifact,
            },
        )
        .is_err()
    );
    Ok(())
}

pub(super) struct HiddenSource<'a> {
    pub(super) host: &'a mut super::super::super::super::ingestion_support::TestHost,
    pub(super) projection: &'a neural_stream_memory_ir_core::summary_zoom::Request,
    pub(super) bounds: neural_stream_memory_ir_core::summary_zoom::coverage::Bounds,
    pub(super) node: &'a neural_stream_memory_ir_query_core::query::Request,
    pub(super) source: &'a neural_stream_memory_ir_query_core::query::Request,
    pub(super) policy: neural_stream_memory_ir_query_core::query::Policy,
    pub(super) artifact: &'a neural_stream_memory_ir_contracts_core::ArtifactId,
    pub(super) root_index: u32,
    pub(super) expected: neural_stream_memory_ir_shell::summary_zoom::coverage::View,
}

pub(super) fn assert_hidden_source_blocks_binding(
    input: HiddenSource<'_>,
) -> Result<(), &'static str> {
    let mut hidden = super::super::super::super::support::record("hidden-middle", 90)?;
    hidden.content_identity = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *blake3::hash(b"hidden interval-0").as_bytes(),
    );
    hidden.valid_time.from = input.host.source_records[0].valid_time.from;
    hidden.valid_time.until = Some(200);
    for admitted in &input.host.source_records {
        assert_eq!(admitted.valid_time.from, hidden.valid_time.from);
        assert_eq!(admitted.valid_time.until, hidden.valid_time.until);
    }
    let mut admitted_ids: Vec<_> = input
        .host
        .source_records
        .iter()
        .map(|record| record.content_identity)
        .collect();
    admitted_ids.sort();
    assert_eq!(admitted_ids.len(), 2);
    assert!(admitted_ids[0] < hidden.content_identity);
    assert!(hidden.content_identity < admitted_ids[1]);
    hidden.sensitivity = neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    hidden.available_fields = input.source.filters.fields.clone();
    input.host.source_records.push(hidden);
    input.host.source_bytes.push(b"hidden interval-0".to_vec());
    let visible = neural_stream_memory_ir_shell::summary_zoom::coverage::execute(
        input.host,
        input.projection.clone(),
        input.bounds,
    )
    .map_err(|_| "hidden structural view")?;
    assert_eq!(visible.view, input.expected);
    assert!(
        neural_stream_memory_ir_shell::summary_zoom::coverage::bind_published(
            input.host,
            neural_stream_memory_ir_shell::summary_zoom::coverage::Binding {
                request: input.projection.clone(),
                bounds: input.bounds,
                group_index: input.root_index,
                node_request: input.node.clone(),
                node_policy: input.policy,
                source: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                    request: input.source.clone(),
                    policy: input.policy,
                },
                artifact: input.artifact,
            },
        )
        .is_err()
    );
    input.host.source_records.pop();
    input.host.source_bytes.pop();
    Ok(())
}
