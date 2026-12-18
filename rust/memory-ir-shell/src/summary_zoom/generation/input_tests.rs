use super::*;
use crate::summary_zoom::lineage;

type Identity = neural_stream_memory_ir_contracts_core::ContentIdentity;
type Epoch = neural_stream_memory_ir_store_core::store::EpochIdentity;
type Candidate = neural_stream_memory_ir_core::summary_zoom::Candidate;
type Template = neural_stream_memory_ir_core::summary_zoom::generation::Template;
const MAX_BYTES: usize = neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES;

fn id(byte: u8) -> Identity {
    Identity::from_digest([byte; 32])
}

fn epoch(byte: u8) -> Epoch {
    Epoch::from_content(id(byte))
}

fn template(framing: neural_stream_memory_ir_core::summary_zoom::generation::Framing) -> Template {
    Template {
        framing,
        prefix: b"P".to_vec(),
        separator: Vec::new(),
        suffix: b"S".to_vec(),
    }
}

fn candidate() -> Candidate {
    candidate_with_counts(1, 1)
}

fn candidate_with_counts(children_count: usize, leaves_count: usize) -> Candidate {
    Candidate {
        epoch: epoch(2),
        content: id(3),
        manifest: id(4),
        children: vec![id(255); children_count],
        leaves: (0..leaves_count)
            .map(|_| neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                child: id(255),
                source: id(255),
                start_bytes: 0,
                end_bytes: 1,
                chronology: 1,
            })
            .collect(),
        from: 1,
        until: 1,
        compiler_version: id(5),
        compiler_config: id(6),
        policy: id(7),
        authority: id(8),
        tests: vec![id(9)],
        known_loss: "known loss".to_owned(),
        uncertainty: "uncertainty remains".to_owned(),
        generation: None,
    }
}

fn candidate_with_end_bytes(
    children_count: usize,
    leaves_count: usize,
    end_bytes: u64,
) -> Candidate {
    let mut candidate = candidate_with_counts(children_count, leaves_count);
    for leaf in &mut candidate.leaves {
        leaf.end_bytes = end_bytes;
    }
    candidate
}

fn manifest(candidate: &Candidate, raw_artifacts: &[String]) -> Result<Vec<u8>, lineage::Error> {
    manifest_with_identity(candidate, id(10), raw_artifacts)
}

fn manifest_with_identity(
    candidate: &Candidate,
    template_identity: Identity,
    raw_artifacts: &[String],
) -> Result<Vec<u8>, lineage::Error> {
    lineage::codec::generation::input_manifest(
        candidate,
        template_identity,
        &[],
        &[],
        raw_artifacts,
    )
}

fn prepare_template_identity() -> Identity {
    let template =
        template(neural_stream_memory_ir_core::summary_zoom::generation::Framing::LengthPrefixed);
    let bytes = lineage::codec::generation::template_bytes(&template).expect("template encodes");
    lineage::codec::digest(&bytes)
}

fn prepare_manifest(candidate: &Candidate) -> Result<Vec<u8>, lineage::Error> {
    manifest_with_identity(candidate, prepare_template_identity(), &[])
}

fn candidate_with_manifest_size(target: usize) -> Option<Candidate> {
    let template_identity = prepare_template_identity();
    let mut closest = (usize::MAX, 0_usize, 0_usize, 0_u64, 0_usize);
    for end_bytes in [1_u64, 128, 32_768] {
        for children in 0..=4 {
            let mut low = 0_usize;
            let mut high = 4_096_usize;
            while low <= high {
                let leaves = low + (high - low) / 2;
                let candidate = candidate_with_end_bytes(children, leaves, end_bytes);
                let size = match manifest_with_identity(&candidate, template_identity, &[]) {
                    Ok(bytes) => bytes.len(),
                    Err(_) => {
                        high = leaves.checked_sub(1)?;
                        continue;
                    }
                };
                let difference = size.abs_diff(target);
                if difference < closest.0 {
                    closest = (difference, size, leaves, end_bytes, children);
                }
                if size > target && end_bytes == 32_768 {
                    let mut remaining = size - target;
                    let mut adjusted = candidate.clone();
                    for leaf in &mut adjusted.leaves {
                        let low_byte_count = remaining.min(32);
                        let mut source = [u8::MAX; 32];
                        source[..low_byte_count].fill(1);
                        leaf.source = Identity::from_digest(source);
                        remaining -= low_byte_count;
                        if remaining == 0 {
                            break;
                        }
                    }
                    if remaining == 0
                        && manifest_with_identity(&adjusted, template_identity, &[])
                            .ok()
                            .is_some_and(|bytes| bytes.len() == target)
                    {
                        return Some(adjusted);
                    }
                }
                match size.cmp(&target) {
                    core::cmp::Ordering::Equal => return Some(candidate),
                    core::cmp::Ordering::Less => low = leaves.saturating_add(1),
                    core::cmp::Ordering::Greater => {
                        high = leaves.checked_sub(1)?;
                    }
                }
            }
        }
    }
    eprintln!("manifest target={target} closest={closest:?}");
    None
}

fn artifacts_with_manifest_size(candidate: &Candidate, target: usize) -> Option<Vec<String>> {
    for second_len in 0..=8 {
        let make = |first_len| vec!["a".repeat(first_len), "b".repeat(second_len)];
        let mut low = 0_usize;
        let mut high = target;
        while low <= high {
            let first_len = low + (high - low) / 2;
            let artifacts = make(first_len);
            let size = manifest(candidate, &artifacts).ok()?.len();
            match size.cmp(&target) {
                core::cmp::Ordering::Equal => return Some(artifacts),
                core::cmp::Ordering::Less => low = first_len.saturating_add(1),
                core::cmp::Ordering::Greater => {
                    high = first_len.checked_sub(1)?;
                }
            }
        }
    }
    None
}

fn source_selection() -> lineage::SourceSelection {
    let scope = neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("scope", "x")
        .expect("scope");
    lineage::SourceSelection {
        request: neural_stream_memory_ir_query_core::query::Request {
            repository_identity: id(0),
            epoch: epoch(0),
            principal_identity: id(0),
            authority: neural_stream_memory_ir_query_core::query::AuthorityFacts {
                decision_identity: id(0),
                principal_identity: id(0),
                can_read: false,
                allowed_scopes: Vec::new(),
                sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
                allowed_fields: Vec::new(),
                observed_at: 0,
                valid_until: 0,
            },
            filters: neural_stream_memory_ir_query_core::query::Filters {
                identity: id(0),
                families: Vec::new(),
                scope,
                valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
                    from: None,
                    until: None,
                },
                statuses: Vec::new(),
                sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
                fields: Vec::new(),
            },
            bounds: neural_stream_memory_ir_query_core::query::Bounds {
                page_items: 1,
                total_items: 0,
            },
            policy_identity: id(0),
            continuation: None,
            current_time: None,
        },
        policy: neural_stream_memory_ir_query_core::query::Policy {
            identity: id(0),
            ordering_identity: id(0),
            max_families: 0,
            max_statuses: 0,
            max_fields: 0,
            max_authority_scopes: 0,
            max_page_items: 0,
            max_total_items: 0,
            max_scan_items: 0,
        },
    }
}

fn assert_binding<T>(result: Result<T, lineage::Error>) {
    assert!(matches!(result, Err(lineage::Error::Binding)));
}

fn assert_query_error<T>(result: Result<T, lineage::Error>) {
    assert!(matches!(&result, Err(lineage::Error::Query(_))));
}

fn prepare(template: &Template, candidate: &Candidate) -> Result<Prepared, lineage::Error> {
    let artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse("generated-a")
        .expect("artifact identity");
    let policy = SourcePolicy {
        template,
        node_artifact: &artifact,
        repository_parent: epoch(2),
        is_declared_restricted: false,
    };
    super::prepare(&mut NeverHost, &source_selection(), candidate, &policy)
}

// Pins rejection of verbatim framing by the legacy unbound preparation path.
#[test]
fn prepare_refuses_verbatim_template() {
    let result = prepare(
        &template(neural_stream_memory_ir_core::summary_zoom::generation::Framing::Verbatim),
        &candidate(),
    );
    assert_binding(result);
}

// Pins the independent input-manifest size bound before query or source access.
#[test]
fn prepare_rejects_overlong_input_manifest() {
    let candidate = candidate_with_manifest_size(MAX_BYTES + 1)
        .expect("exactly oversized input manifest is constructible");
    assert_eq!(
        prepare_manifest(&candidate)
            .expect("manifest encodes")
            .len(),
        MAX_BYTES + 1
    );
    assert_binding(prepare(
        &template(neural_stream_memory_ir_core::summary_zoom::generation::Framing::LengthPrefixed),
        &candidate,
    ));
}

// Pins the producer's exact inclusive input-manifest byte boundary.
#[test]
fn prepare_accepts_exact_input_manifest_limit() {
    let candidate = candidate_with_manifest_size(MAX_BYTES)
        .expect("exact input manifest size is constructible");
    assert_eq!(
        prepare_manifest(&candidate)
            .expect("manifest encodes")
            .len(),
        MAX_BYTES
    );
    assert_query_error(prepare(
        &template(neural_stream_memory_ir_core::summary_zoom::generation::Framing::LengthPrefixed),
        &candidate,
    ));
}

// Pins canonical input-manifest sizing, including its inclusive byte boundary.
#[test]
fn bound_manifest_checks_input_size_at_and_above_limit() {
    let candidate = candidate();
    let template = super::TemplateBinding {
        bytes: Vec::new(),
        identity: id(10),
    };
    for (size, expected_ok) in [(MAX_BYTES, true), (MAX_BYTES + 1, false)] {
        let artifacts = artifacts_with_manifest_size(&candidate, size)
            .expect("exact raw-artifact manifest size is constructible");
        assert_eq!(
            manifest(&candidate, &artifacts)
                .expect("manifest encodes")
                .len(),
            size
        );
        let result = super::bound_manifest(&candidate, &[], &[], &artifacts, &template);
        if expected_ok {
            assert!(result.is_ok());
        } else {
            assert_binding(result);
        }
    }
}

struct NeverHost;

impl crate::summary_zoom::admission::AdmissionPort for NeverHost {
    fn epoch_record_time(&mut self, _epoch: Epoch) -> Result<i64, lineage::Error> {
        Err(lineage::Error::Unavailable)
    }

    fn policy_identity(
        &mut self,
        _target: crate::summary_zoom::admission::Target<'_>,
        _snapshot: crate::summary_zoom::admission::Snapshot,
        _principal: Identity,
    ) -> Result<Identity, lineage::Error> {
        Err(lineage::Error::Unavailable)
    }

    fn observe(
        &mut self,
        _target: crate::summary_zoom::admission::Target<'_>,
        _snapshot: crate::summary_zoom::admission::Snapshot,
        _principal: Identity,
    ) -> Result<neural_stream_memory_ir_core::summary_zoom::admission::Facts, lineage::Error> {
        Err(lineage::Error::Unavailable)
    }

    fn record_audit(
        &mut self,
        _decision: &neural_stream_memory_ir_core::summary_zoom::admission::Decision,
    ) -> Result<(), lineage::Error> {
        Err(lineage::Error::Unavailable)
    }
}

impl crate::summary_zoom::invalidation::GraphPort for NeverHost {
    fn read_graph(
        &mut self,
        _plan: &neural_stream_memory_ir_query_core::query::Plan,
    ) -> Result<neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot, lineage::Error>
    {
        Err(lineage::Error::Unavailable)
    }
}

impl crate::summary_zoom::lineage::SourcePort for NeverHost {
    fn read_source<'a>(
        &'a mut self,
        _plan: &neural_stream_memory_ir_query_core::query::Plan,
        _record: &neural_stream_memory_ir_query_core::query::Record,
        _max_bytes: u32,
    ) -> Result<crate::summary_zoom::lineage::SourceObservation<'a>, lineage::Error> {
        Err(lineage::Error::Unavailable)
    }
}

impl crate::query::RepositoryPort for NeverHost {
    fn authoritative_scan(
        &mut self,
        _plan: &neural_stream_memory_ir_query_core::query::Plan,
    ) -> Result<crate::query::ScanObservation, crate::query::OperationFailure> {
        panic!("invalid test query is rejected before repository scanning")
    }

    fn accelerated_scan(
        &mut self,
        _plan: &neural_stream_memory_ir_query_core::query::Plan,
        _kind: neural_stream_memory_ir_query_core::query::Kind,
    ) -> Result<Option<crate::query::ScanObservation>, crate::query::OperationFailure> {
        panic!("invalid test query is rejected before accelerator scanning")
    }
}

impl crate::query::ReceiptPort for NeverHost {
    fn record(
        &mut self,
        _receipt: &crate::query::Receipt,
    ) -> Result<(), crate::query::OperationFailure> {
        panic!("invalid test query is rejected before receipt recording")
    }
}
