use super::super::test_support as support;
use super::super::test_support::ErrorKind;

fn exclusion(
    reason: neural_stream_memory_ir_query_core::query::ExclusionReason,
) -> neural_stream_memory_ir_query_core::query::Exclusion {
    neural_stream_memory_ir_query_core::query::Exclusion {
        artifact_id: support::artifact("excluded-source"),
        reason,
    }
}

struct SourceFake {
    epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    bytes: Vec<u8>,
}

impl crate::summary_zoom::invalidation::GraphPort for SourceFake {
    fn read_graph(
        &mut self,
        _plan: &neural_stream_memory_ir_query_core::query::Plan,
    ) -> Result<
        neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot,
        crate::summary_zoom::lineage::Error,
    > {
        Err(crate::summary_zoom::lineage::Error::Unavailable)
    }
}

impl super::super::SourcePort for SourceFake {
    fn read_source<'a>(
        &'a mut self,
        _plan: &neural_stream_memory_ir_query_core::query::Plan,
        _record: &neural_stream_memory_ir_query_core::query::Record,
        _max_bytes: u32,
    ) -> Result<super::super::SourceObservation<'a>, super::super::model::Error> {
        Ok(super::super::SourceObservation {
            epoch: self.epoch,
            content_identity: self.content_identity,
            bytes: &self.bytes,
        })
    }
}

impl super::super::model::ContentPort for SourceFake {
    fn read_content<'a>(
        &'a mut self,
        _plan: &neural_stream_memory_ir_query_core::query::Plan,
        _record: &neural_stream_memory_ir_query_core::query::Record,
    ) -> Result<super::super::model::ContentObservation<'a>, super::super::model::Error> {
        Err(super::super::model::Error::Unavailable)
    }
}

impl crate::summary_zoom::admission::AdmissionPort for SourceFake {
    fn epoch_record_time(
        &mut self,
        _epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    ) -> Result<i64, super::super::Error> {
        Err(super::super::Error::Unavailable)
    }

    fn policy_identity(
        &mut self,
        _target: crate::summary_zoom::admission::Target<'_>,
        _snapshot: crate::summary_zoom::admission::Snapshot,
        _principal: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, super::super::Error> {
        Err(super::super::Error::Unavailable)
    }

    fn observe(
        &mut self,
        _target: crate::summary_zoom::admission::Target<'_>,
        _snapshot: crate::summary_zoom::admission::Snapshot,
        _principal: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<neural_stream_memory_ir_core::summary_zoom::admission::Facts, super::super::Error>
    {
        Err(super::super::Error::Unavailable)
    }

    fn record_audit(
        &mut self,
        _decision: &neural_stream_memory_ir_core::summary_zoom::admission::Decision,
    ) -> Result<(), super::super::Error> {
        Err(super::super::Error::Unavailable)
    }
}

impl crate::query::RepositoryPort for SourceFake {
    fn authoritative_scan(
        &mut self,
        _plan: &neural_stream_memory_ir_query_core::query::Plan,
    ) -> Result<crate::query::ScanObservation, crate::query::OperationFailure> {
        Err(crate::query::OperationFailure::RepositoryAdapter)
    }

    fn accelerated_scan(
        &mut self,
        _plan: &neural_stream_memory_ir_query_core::query::Plan,
        _kind: neural_stream_memory_ir_query_core::query::Kind,
    ) -> Result<Option<crate::query::ScanObservation>, crate::query::OperationFailure> {
        Err(crate::query::OperationFailure::RepositoryAdapter)
    }
}

impl crate::query::ReceiptPort for SourceFake {
    fn record(
        &mut self,
        _receipt: &crate::query::Receipt,
    ) -> Result<(), crate::query::OperationFailure> {
        Err(crate::query::OperationFailure::Receipt)
    }
}

fn source_parts(
    bytes: Vec<u8>,
) -> (
    neural_stream_memory_ir_query_core::query::Plan,
    neural_stream_memory_ir_query_core::query::Record,
    neural_stream_memory_ir_core::summary_zoom::Candidate,
    SourceFake,
) {
    let source = super::super::codec::digest(&bytes);
    let child = super::super::codec::leaf_identity(
        source,
        super::super::codec::ByteRange {
            start_bytes: 0,
            end_bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        },
        &bytes,
    );
    let plan = support::plan();
    let record = support::record("source-a", source, 10);
    let candidate = support::candidate(vec![neural_stream_memory_ir_core::summary_zoom::RawLeaf {
        child,
        source,
        start_bytes: 0,
        end_bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        chronology: 10,
    }]);
    let fake = SourceFake {
        epoch: plan.epoch,
        content_identity: source,
        bytes,
    };
    (plan, record, candidate, fake)
}

fn generation_record(
    rendered_input: Vec<u8>,
) -> neural_stream_memory_ir_core::summary_zoom::generation::Record {
    neural_stream_memory_ir_core::summary_zoom::generation::Record {
        repository_parent: support::epoch(2),
        input_manifest: support::identity(40),
        input_manifest_bytes: b"legacy input manifest".to_vec(),
        input_children: vec![],
        raw_order: vec![],
        raw_artifacts: vec![],
        template_identity: support::identity(41),
        template: neural_stream_memory_ir_core::summary_zoom::generation::Template {
            framing: neural_stream_memory_ir_core::summary_zoom::generation::Framing::Verbatim,
            prefix: b"prefix:".to_vec(),
            separator: b"|".to_vec(),
            suffix: b":suffix".to_vec(),
        },
        input_identity: support::identity(42),
        rendered_input,
        model_revision: support::identity(43),
        decoding: neural_stream_memory_ir_core::summary_zoom::generation::Decoding {
            max_output_tokens: 32,
            temperature_ppm: 0,
            top_p_ppm: 1_000_000,
            top_k: 20,
            seed: 1,
        },
        output_identity: support::identity(44),
        output: b"candidate output".to_vec(),
    }
}

// Rule: a bound page must be complete before its requested identities are selected.
#[test]
fn incomplete_bound_page_is_not_complete() {
    let page = support::page(vec![], vec![], false, false);
    assert!(!super::is_complete_bound_page(&page));
}

// Rule: a truncated bound page is not complete.
#[test]
fn truncated_bound_page_is_not_complete() {
    let page = support::page(vec![], vec![], true, true);
    assert!(!super::is_complete_bound_page(&page));
}

// Rule: unsupported exclusions prevent a completeness claim.
#[test]
fn unsupported_page_exclusion_is_not_complete() {
    let page = support::page(
        vec![],
        vec![exclusion(
            neural_stream_memory_ir_query_core::query::ExclusionReason::Scope,
        )],
        true,
        false,
    );
    assert!(!super::is_complete_bound_page(&page));
}

// Rule: family exclusions are the only excluded records compatible with a bound subset.
#[test]
fn family_exclusion_keeps_bound_page_complete() {
    let page = support::page(
        vec![],
        vec![exclusion(
            neural_stream_memory_ir_query_core::query::ExclusionReason::Family,
        )],
        true,
        false,
    );
    assert!(super::is_complete_bound_page(&page));
}

// Rule: time exclusions are the only excluded records compatible with a bound subset.
#[test]
fn time_exclusion_keeps_bound_page_complete() {
    let page = support::page(
        vec![],
        vec![exclusion(
            neural_stream_memory_ir_query_core::query::ExclusionReason::Time,
        )],
        true,
        false,
    );
    assert!(super::is_complete_bound_page(&page));
}

// Rule: at most 64 requested artifact identities are accepted, including exactly 64.
#[test]
fn select_bound_records_accepts_the_exact_limit() {
    let records: Vec<_> = (0..64)
        .map(|index| {
            support::record(
                &format!("source-{index}"),
                support::identity(u8::try_from(index + 1).unwrap_or(u8::MAX)),
                i64::from(index),
            )
        })
        .collect();
    let artifacts: Vec<_> = records
        .iter()
        .map(|record| record.artifact_id.as_str().to_string())
        .collect();
    let page = support::page(records.clone(), vec![], true, false);
    assert_eq!(
        super::select_bound_records(&page, &artifacts).ok(),
        Some(records)
    );
}

// Rule: source selection requires a complete original query page.
#[test]
fn select_bound_records_rejects_incomplete_page_as_unavailable() {
    let record = support::record("source-a", support::identity(10), 10);
    let page = support::page(vec![record], vec![], false, false);
    support::assert_error(
        super::select_bound_records(&page, &["source-a".to_string()]),
        ErrorKind::Unavailable,
    );
}

// Rule: a bound subset must name at least one source artifact.
#[test]
fn select_bound_records_rejects_empty_selection_as_unavailable() {
    let page = support::page(vec![], vec![], true, false);
    support::assert_error(
        super::select_bound_records(&page, &[]),
        ErrorKind::Unavailable,
    );
}

// Rule: a bound subset cannot exceed the fixed 64-source limit.
#[test]
fn select_bound_records_rejects_more_than_the_limit_as_unavailable() {
    let page = support::page(vec![], vec![], true, false);
    let artifacts = vec!["source-a".to_string(); 65];
    support::assert_error(
        super::select_bound_records(&page, &artifacts),
        ErrorKind::Unavailable,
    );
}

// Rule: every requested bound identity must occur exactly once in query order.
#[test]
fn select_bound_records_rejects_duplicate_identity_as_binding_error() {
    let record = support::record("source-a", support::identity(10), 10);
    let page = support::page(vec![record], vec![], true, false);
    support::assert_error(
        super::select_bound_records(&page, &["source-a".to_string(), "source-a".to_string()]),
        ErrorKind::Binding,
    );
}

// Rule: bound identities retain their exact order from the original page.
#[test]
fn select_bound_records_rejects_reordered_identities_as_binding_error() {
    let first = support::record("source-a", support::identity(10), 10);
    let second = support::record("source-b", support::identity(11), 11);
    let page = support::page(vec![first, second], vec![], true, false);
    support::assert_error(
        super::select_bound_records(&page, &["source-b".to_string(), "source-a".to_string()]),
        ErrorKind::Binding,
    );
}

// Rule: candidate leaves must correspond one-for-one with original page records.
#[test]
fn read_selected_sources_rejects_leaf_page_count_mismatch() {
    let (plan, _, candidate, mut host) = source_parts(b"alpha".to_vec());
    let page = support::page(vec![], vec![], true, false);
    support::assert_error(
        super::read_selected_sources(&mut host, &plan, &page, &candidate, &[]),
        ErrorKind::Binding,
    );
}

// Rule: source verification requires a complete page.
#[test]
fn read_selected_sources_rejects_incomplete_page() {
    let (plan, record, candidate, mut host) = source_parts(b"alpha".to_vec());
    let page = support::page(vec![record], vec![], false, false);
    support::assert_error(
        super::read_selected_sources(&mut host, &plan, &page, &candidate, &[]),
        ErrorKind::Binding,
    );
}

// Rule: source verification rejects a truncated page.
#[test]
fn read_selected_sources_rejects_truncated_page() {
    let (plan, record, candidate, mut host) = source_parts(b"alpha".to_vec());
    let page = support::page(vec![record], vec![], true, true);
    support::assert_error(
        super::read_selected_sources(&mut host, &plan, &page, &candidate, &[]),
        ErrorKind::Binding,
    );
}

// Rule: records and candidate leaves must have identical cardinality.
#[test]
fn read_selected_records_rejects_leaf_record_count_mismatch() {
    let (plan, _, candidate, mut host) = source_parts(b"alpha".to_vec());
    support::assert_error(
        super::read_selected_records(&mut host, &plan, &[], &candidate, &[]),
        ErrorKind::Binding,
    );
}

// Rule: each raw leaf binds the queried source's exact immutable identity.
#[test]
fn read_selected_records_rejects_source_identity_mismatch() {
    let (plan, mut record, candidate, mut host) = source_parts(b"alpha".to_vec());
    let observed_source = candidate.leaves[0].source;
    let record_identity = support::identity(99);
    record.content_identity = record_identity;
    host.content_identity = record_identity;
    assert_ne!(observed_source, record.content_identity);
    support::assert_error(
        super::read_selected_records(&mut host, &plan, &[record], &candidate, &[]),
        ErrorKind::Content,
    );
}

// Rule: each raw leaf binds the queried source's exact chronology.
#[test]
fn read_selected_records_rejects_chronology_mismatch() {
    let (plan, mut record, candidate, mut host) = source_parts(b"alpha".to_vec());
    record.valid_time.from = Some(11);
    support::assert_error(
        super::read_selected_records(&mut host, &plan, &[record], &candidate, &[]),
        ErrorKind::Content,
    );
}

// Rule: full source reads cannot exceed the declared read bound.
#[test]
fn read_selected_records_rejects_oversized_source_as_content_error() {
    let bytes = vec![b'x'; super::FULL_SOURCE_BYTES + 1];
    let (plan, record, candidate, mut host) = source_parts(bytes);
    support::assert_error(
        super::read_selected_records(&mut host, &plan, &[record], &candidate, &[]),
        ErrorKind::Content,
    );
}

// Rule: each requested source span must lie within the observed bytes.
#[test]
fn read_selected_records_rejects_out_of_range_span() {
    let (plan, record, mut candidate, mut host) = source_parts(b"alpha".to_vec());
    candidate.leaves[0].end_bytes = 6;
    support::assert_error(
        super::read_selected_records(&mut host, &plan, &[record], &candidate, &[]),
        ErrorKind::Content,
    );
}

// Rule: a source observation is bound to the exact authorized read epoch.
#[test]
fn read_selected_records_rejects_wrong_observed_epoch() {
    let (plan, record, candidate, mut host) = source_parts(b"alpha".to_vec());
    host.epoch = support::epoch(8);
    support::assert_error(
        super::read_selected_records(&mut host, &plan, &[record], &candidate, &[]),
        ErrorKind::Content,
    );
}

// Rule: a source observation is bound to the exact queried record identity.
#[test]
fn read_selected_records_rejects_wrong_observed_content_identity() {
    let (plan, record, candidate, mut host) = source_parts(b"alpha".to_vec());
    host.content_identity = support::identity(99);
    support::assert_error(
        super::read_selected_records(&mut host, &plan, &[record], &candidate, &[]),
        ErrorKind::Content,
    );
}

// Rule: a verified leaf span must have its recorded child identity.
#[test]
fn read_selected_records_rejects_wrong_leaf_identity() {
    let (plan, record, mut candidate, mut host) = source_parts(b"alpha".to_vec());
    candidate.leaves[0].child = support::identity(99);
    support::assert_error(
        super::read_selected_records(&mut host, &plan, &[record], &candidate, &[0]),
        ErrorKind::Content,
    );
}

// Rule: records and candidate leaves must have identical cardinality in child reads.
#[test]
fn read_children_records_rejects_leaf_record_count_mismatch() {
    let (plan, _, candidate, mut host) = source_parts(b"alpha".to_vec());
    support::assert_error(
        super::read_children_records(&mut host, &plan, &[], &candidate),
        ErrorKind::Binding,
    );
}

// Rule: each generated child leaf binds the queried source identity.
#[test]
fn read_children_records_rejects_source_identity_mismatch() {
    let (plan, mut record, candidate, mut host) = source_parts(b"alpha".to_vec());
    record.content_identity = support::identity(99);
    support::assert_error(
        super::read_children_records(&mut host, &plan, &[record], &candidate),
        ErrorKind::Content,
    );
}

// Rule: each generated child leaf binds the queried source chronology.
#[test]
fn read_children_records_rejects_chronology_mismatch() {
    let (plan, mut record, candidate, mut host) = source_parts(b"alpha".to_vec());
    record.valid_time.from = Some(11);
    support::assert_error(
        super::read_children_records(&mut host, &plan, &[record], &candidate),
        ErrorKind::Content,
    );
}

// Rule: a child source observation is bound to the exact read epoch.
#[test]
fn read_children_records_rejects_wrong_observed_epoch() {
    let (plan, record, candidate, mut host) = source_parts(b"alpha".to_vec());
    host.epoch = support::epoch(8);
    support::assert_error(
        super::read_children_records(&mut host, &plan, &[record], &candidate),
        ErrorKind::Content,
    );
}

// Rule: a child source observation is bound to the exact leaf source identity.
#[test]
fn read_children_records_rejects_wrong_observed_content_identity() {
    let (plan, record, candidate, mut host) = source_parts(b"alpha".to_vec());
    host.content_identity = support::identity(99);
    support::assert_error(
        super::read_children_records(&mut host, &plan, &[record], &candidate),
        ErrorKind::Content,
    );
}

// Rule: the read limit is inclusive at exactly four mebibytes.
#[test]
fn read_children_records_accepts_exact_source_byte_limit() {
    let bytes = vec![b'x'; super::FULL_SOURCE_BYTES];
    let (plan, record, candidate, mut host) = source_parts(bytes);
    assert_eq!(
        super::read_children_records(&mut host, &plan, &[record], &candidate).ok(),
        Some(vec![vec![b'x'; super::FULL_SOURCE_BYTES]])
    );
}

// Rule: generated child source reads cannot exceed the declared read bound.
#[test]
fn read_children_records_rejects_oversized_source() {
    let bytes = vec![b'x'; super::FULL_SOURCE_BYTES + 1];
    let (plan, record, candidate, mut host) = source_parts(bytes);
    support::assert_error(
        super::read_children_records(&mut host, &plan, &[record], &candidate),
        ErrorKind::Content,
    );
}

// Rule: full-source bytes must match the immutable source digest.
#[test]
fn read_children_records_rejects_source_digest_mismatch() {
    let bytes = b"changed".to_vec();
    let (plan, mut record, mut candidate, mut host) = source_parts(bytes.clone());
    let declared = support::identity(90);
    record.content_identity = declared;
    candidate.leaves[0].source = declared;
    candidate.leaves[0].child = super::super::codec::leaf_identity(
        declared,
        super::super::codec::ByteRange {
            start_bytes: 0,
            end_bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        },
        &bytes,
    );
    host.content_identity = declared;
    support::assert_error(
        super::read_children_records(&mut host, &plan, &[record], &candidate),
        ErrorKind::Content,
    );
}

// Rule: a source span must match the candidate's bound child digest.
#[test]
fn read_children_records_rejects_wrong_leaf_identity() {
    let (plan, record, mut candidate, mut host) = source_parts(b"alpha".to_vec());
    candidate.leaves[0].child = support::identity(99);
    support::assert_error(
        super::read_children_records(&mut host, &plan, &[record], &candidate),
        ErrorKind::Content,
    );
}

// Rule: generated legacy prompts must be reconstructed from the freshly read children.
#[test]
fn read_generated_spans_rejects_altered_rendered_input() {
    let (plan, record, mut candidate, mut host) = source_parts(b"alpha".to_vec());
    let generation = generation_record(b"altered prompt".to_vec());
    candidate.generation = Some(generation.clone());
    let selection = super::super::SourceSelection {
        request: support::request(),
        policy: support::policy(),
    };
    let artifact = support::artifact("candidate-a");
    let context = crate::summary_zoom::generation::BoundContext {
        node: &selection,
        source: &selection,
        parent_artifact: &artifact,
    };
    let sources = super::SpanSources {
        plan: &plan,
        records: &[record],
        candidate: &candidate,
        selected: &[0],
        verified: None,
    };
    support::assert_error(
        super::read_generated_spans(&mut host, context, &sources, &generation),
        ErrorKind::Binding,
    );
}

// Rule: errors from replaying committed bound model inputs cannot be discarded.
#[test]
fn read_generated_spans_propagates_bound_replay_unavailability() {
    let (plan, first, mut candidate, mut host) = source_parts(b"alpha".to_vec());
    let second = support::record("source-b", first.content_identity, 10);
    let second_leaf = candidate.leaves[0].clone();
    let second_child = candidate.children[0];
    candidate.leaves.push(second_leaf);
    candidate.children.push(second_child);
    let mut generation = generation_record(b"unused until authorized replay".to_vec());
    generation.raw_order = vec![0, 1];
    generation.raw_artifacts = vec!["source-a".to_string(), "source-b".to_string()];
    generation.input_children = vec![
        neural_stream_memory_ir_core::summary_zoom::generation::InputChild::Raw {
            artifact: "source-a".to_string(),
            leaf: 0,
            recorded_minute: 10,
            valid_minute: 10,
        },
        neural_stream_memory_ir_core::summary_zoom::generation::InputChild::Raw {
            artifact: "source-b".to_string(),
            leaf: 1,
            recorded_minute: 10,
            valid_minute: 10,
        },
    ];
    candidate.generation = Some(generation.clone());
    let selection = super::super::SourceSelection {
        request: support::request(),
        policy: support::policy(),
    };
    let artifact = support::artifact("candidate-a");
    let context = crate::summary_zoom::generation::BoundContext {
        node: &selection,
        source: &selection,
        parent_artifact: &artifact,
    };
    let records = [first, second];
    let sources = super::SpanSources {
        plan: &plan,
        records: &records,
        candidate: &candidate,
        selected: &[0, 1],
        verified: None,
    };
    support::assert_error(
        super::read_generated_spans(&mut host, context, &sources, &generation),
        ErrorKind::Unavailable,
    );
}
