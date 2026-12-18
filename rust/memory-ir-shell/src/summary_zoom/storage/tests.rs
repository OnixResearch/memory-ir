use super::*;
use neural_stream_memory_ir_contracts_core::ContentIdentity;
use neural_stream_memory_ir_contracts_core::contracts::{
    ArtifactFamily, ArtifactReference, DomainText, MemoryPayload, PAYLOAD_SCHEMA_VERSION,
    PayloadDraft, ReferenceRole,
};
use neural_stream_memory_ir_core::summary_zoom::Candidate;
use neural_stream_memory_ir_core::summary_zoom::generation::{Decoding, Framing, Record, Template};
use neural_stream_memory_ir_core::summary_zoom::storage::{
    Authority, Item, Retention, Rights, Sensitivity, Status,
};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};

const EXPECTED_MAX_FIXTURE_BYTES: usize = 4_194_304;
const EXPECTED_ENTRY_OVERHEAD_BYTES: usize = 37;
const EXPECTED_HEADER_BUDGET: usize = b"NS-ZOOM-TRACKED-V1\n".len() + 4;

pub(super) fn identity(bytes: &[u8]) -> ContentIdentity {
    ContentIdentity::from_digest(*blake3::hash(bytes).as_bytes())
}

fn item(bytes: &[u8], status: Status) -> Item {
    Item {
        content_identity: identity(bytes),
        review_identity: identity(b"reviewed storage item"),
        rights: Rights::Synthetic,
        status,
        sensitivity: Sensitivity::Public,
        is_purge_eligible: false,
        is_use_reviewed: true,
        recorded: Retention::Allowed,
        current: Retention::Allowed,
    }
}

pub(super) fn test_authority() -> Authority {
    Authority {
        decision_identity: identity(b"storage decision"),
        policy_identity: identity(b"storage policy"),
        observed_at: 100,
        valid_until: 200,
        current_time: 110,
        is_current: true,
        can_store: true,
        can_export: true,
        can_audit: true,
    }
}

fn candidate_for_sources(sources: &[Vec<u8>], ranges: &[(usize, usize)]) -> Candidate {
    assert!(!sources.is_empty());
    assert_eq!(sources.len(), ranges.len());
    let leaves = sources
        .iter()
        .zip(ranges)
        .enumerate()
        .map(|(index, (bytes, (start, end)))| {
            assert!(start < end && *end <= bytes.len());
            let source = identity(bytes);
            let range = crate::summary_zoom::lineage::ByteRange {
                start_bytes: u64::try_from(*start).expect("test span start fits u64"),
                end_bytes: u64::try_from(*end).expect("test span end fits u64"),
            };
            neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                child: crate::summary_zoom::lineage::leaf_identity(
                    source,
                    range,
                    &bytes[*start..*end],
                ),
                source,
                start_bytes: range.start_bytes,
                end_bytes: range.end_bytes,
                chronology: i64::try_from(index).expect("test chronology fits i64") + 10,
            }
        })
        .collect::<Vec<_>>();
    let children = leaves.iter().map(|leaf| leaf.child).collect();
    let until = i64::try_from(sources.len()).expect("test source count fits i64") + 9;
    Candidate {
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity(
            b"storage fixture epoch",
        )),
        content: identity(b"placeholder candidate content"),
        manifest: identity(b"placeholder candidate manifest"),
        children,
        leaves,
        from: 10,
        until,
        compiler_version: identity(b"storage compiler"),
        compiler_config: identity(b"storage compiler config"),
        policy: identity(b"storage candidate policy"),
        authority: identity(b"storage candidate authority"),
        tests: vec![identity(b"storage test evidence")],
        known_loss: "summarization loses detail".to_string(),
        uncertainty: "summary is not source truth".to_string(),
        generation: None,
    }
}

#[derive(Clone, Copy)]
enum PayloadFamily {
    CandidateClaim,
    Episode,
}

fn payload_wire(
    candidate: &Candidate,
    content: &str,
    family: PayloadFamily,
) -> crate::kamacite::families::PayloadWire {
    let mut references = Vec::<ArtifactReference>::new();
    for leaf in &candidate.leaves {
        let reference = ArtifactReference::bind(
            ReferenceRole::Evidence,
            ArtifactFamily::Episode,
            leaf.source,
        );
        if !references.contains(&reference) {
            references.push(reference);
        }
    }
    references.push(ArtifactReference::bind(
        ReferenceRole::Compiler,
        ArtifactFamily::SymbolicRule,
        candidate.compiler_version,
    ));
    references.push(ArtifactReference::bind(
        ReferenceRole::Policy,
        ArtifactFamily::SymbolicRule,
        candidate.policy,
    ));
    references.extend(
        candidate.tests.iter().map(|test| {
            ArtifactReference::bind(ReferenceRole::Test, ArtifactFamily::Evidence, *test)
        }),
    );
    references.sort();
    references.dedup();
    let draft = PayloadDraft {
        schema_version: PAYLOAD_SCHEMA_VERSION,
        content: DomainText::parse("summary", content.to_string())
            .expect("test summary content is bounded"),
        inputs: Vec::new(),
        references,
        evidence_kind: None,
        attachment_identity: Some(candidate.manifest),
    };
    let payload: MemoryPayload = match family {
        PayloadFamily::CandidateClaim => {
            neural_stream_memory_ir_contracts_core::contracts::admit_candidate_claim(draft)
        }
        PayloadFamily::Episode => {
            neural_stream_memory_ir_contracts_core::contracts::admit_episode(draft)
        }
    }
    .expect("test payload has its required evidence reference");
    crate::kamacite::families::wire_payload(&payload)
}

fn encode_payload(wire: &crate::kamacite::families::PayloadWire) -> Vec<u8> {
    kamacite_core::encode_typed_preserves(
        wire,
        kamacite_core::PreservesSchema {
            schema_version: "neural-stream.memory-payload.v1",
            root_label: "MemoryPayloadV1",
        },
        crate::kamacite::codec::limits(),
    )
    .expect("test payload encodes canonically")
    .packed_bytes
}

pub(super) struct Case {
    pub(super) sources: Vec<Vec<u8>>,
    pub(super) summary: Vec<u8>,
    pub(super) manifest: Vec<u8>,
    pub(super) candidate: Candidate,
    pub(super) wire: crate::kamacite::families::PayloadWire,
}

fn finish_case(
    mut candidate: Candidate,
    sources: Vec<Vec<u8>>,
    content: &str,
    family: PayloadFamily,
    edit_wire: impl FnOnce(&Candidate, &mut crate::kamacite::families::PayloadWire),
) -> Case {
    let manifest = crate::summary_zoom::lineage::canonical_manifest(&candidate)
        .expect("test candidate manifest encodes canonically");
    candidate.manifest = identity(&manifest);
    let mut wire = payload_wire(&candidate, content, family);
    edit_wire(&candidate, &mut wire);
    let summary = encode_payload(&wire);
    candidate.content = identity(&summary);
    Case {
        sources,
        summary,
        manifest,
        candidate,
        wire,
    }
}

pub(super) fn case_with_sources(sources: Vec<Vec<u8>>, ranges: Vec<(usize, usize)>) -> Case {
    let candidate = candidate_for_sources(&sources, &ranges);
    finish_case(
        candidate,
        sources,
        "summary claim",
        PayloadFamily::CandidateClaim,
        |_, _| {},
    )
}

pub(super) fn case_for_source(source: &[u8]) -> Case {
    case_with_sources(vec![source.to_vec()], vec![(0, source.len())])
}

fn generation_record(candidate: &Candidate, source: &[u8], span: (usize, usize)) -> Record {
    let template = Template {
        framing: Framing::LengthPrefixed,
        prefix: b"[".to_vec(),
        separator: Vec::new(),
        suffix: b"]".to_vec(),
    };
    let template_bytes = crate::summary_zoom::lineage::codec::generation::template_bytes(&template)
        .expect("test generation template encodes");
    let template_identity = identity(&template_bytes);
    let input_manifest_bytes = crate::summary_zoom::lineage::codec::generation::input_manifest(
        candidate,
        template_identity,
        &[],
        &[],
        &[],
    )
    .expect("test generation input manifest encodes");
    let rendered_input = neural_stream_memory_ir_core::summary_zoom::generation::render(
        &template,
        &[&source[span.0..span.1]],
    )
    .expect("test generation input renders");
    let output = b"summary claim".to_vec();
    Record {
        repository_parent: candidate.epoch,
        input_manifest: identity(&input_manifest_bytes),
        input_manifest_bytes,
        input_children: Vec::new(),
        raw_order: Vec::new(),
        raw_artifacts: Vec::new(),
        template_identity,
        template,
        input_identity: identity(&rendered_input),
        rendered_input,
        model_revision: identity(b"test model revision"),
        decoding: Decoding {
            max_output_tokens: 128,
            temperature_ppm: 0,
            top_p_ppm: 1_000_000,
            top_k: 20,
            seed: 7,
        },
        output_identity: identity(&output),
        output,
    }
}

pub(super) fn generated_case(
    source: Vec<u8>,
    edit_record: impl FnOnce(&mut Record),
    edit_wire: impl FnOnce(&Candidate, &mut crate::kamacite::families::PayloadWire),
) -> Case {
    let sources = vec![source];
    let range = (0, sources[0].len());
    let mut candidate = candidate_for_sources(&sources, &[range]);
    let mut record = generation_record(&candidate, &sources[0], range);
    edit_record(&mut record);
    candidate.generation = Some(record);
    finish_case(
        candidate,
        sources,
        "summary claim",
        PayloadFamily::CandidateClaim,
        edit_wire,
    )
}

pub(super) fn entries(case: &Case) -> Vec<Entry<'_>> {
    case.sources
        .iter()
        .map(|bytes| Entry {
            facts: item(bytes, Status::SourceCurrent),
            bytes,
        })
        .collect()
}

pub(super) fn fixture<'a>(case: &'a Case, sources: &'a [Entry<'a>]) -> Fixture<'a> {
    Fixture {
        sources,
        summary: Entry {
            facts: item(&case.summary, Status::DerivedCurrent),
            bytes: &case.summary,
        },
        manifest: Entry {
            facts: item(&case.manifest, Status::DerivedCurrent),
            bytes: &case.manifest,
        },
        caches: &[],
    }
}

pub(super) fn assert_error<T>(result: Result<T, Error>, expected: Error) {
    let actual = match result {
        Ok(_) => panic!("expected error variant {expected:?}"),
        Err(error) => error,
    };
    assert_eq!(
        std::mem::discriminant(&actual),
        std::mem::discriminant(&expected)
    );
}

pub(super) fn assert_invalid<T>(result: Result<T, Error>) {
    assert_error(result, Error::Invalid);
}

fn case_at_guard_total(guard_total: usize) -> Case {
    let seed = case_for_source(b"a");
    let provisional_source_len = EXPECTED_MAX_FIXTURE_BYTES
        - EXPECTED_HEADER_BUDGET
        - 3 * EXPECTED_ENTRY_OVERHEAD_BYTES
        - seed.summary.len()
        - seed.manifest.len();
    let provisional = case_with_sources(vec![vec![b'a'; provisional_source_len]], vec![(0, 1)]);
    let source_len = EXPECTED_MAX_FIXTURE_BYTES
        - EXPECTED_HEADER_BUDGET
        - 3 * EXPECTED_ENTRY_OVERHEAD_BYTES
        - provisional.summary.len()
        - provisional.manifest.len();
    let sources = vec![vec![b'a'; source_len]];
    let candidate = candidate_for_sources(&sources, &[(0, 1)]);
    (0..=32)
        .find_map(|padding| {
            let content = format!("summary claim{}", "x".repeat(padding));
            let case = finish_case(
                candidate.clone(),
                sources.clone(),
                &content,
                PayloadFamily::CandidateClaim,
                |_, _| {},
            );
            let total = EXPECTED_HEADER_BUDGET
                + 3 * EXPECTED_ENTRY_OVERHEAD_BYTES
                + case.sources[0].len()
                + case.summary.len()
                + case.manifest.len();
            (total == guard_total).then_some(case)
        })
        .expect("requested fixture budget is reachable by adding summary text")
}

struct CleanupRoot(std::path::PathBuf);

impl Drop for CleanupRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct TestRoot {
    directory: std::fs::File,
    device: u64,
    inode: u64,
    _cleanup: CleanupRoot,
}

fn test_root() -> TestRoot {
    static NEXT_ROOT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut created = None;
    for _ in 0..64 {
        let count = NEXT_ROOT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "ns-zoom-storage-unit-{}-{count}",
            std::process::id()
        ));
        match std::fs::DirBuilder::new().mode(0o700).create(&path) {
            Ok(()) => {
                created = Some(path);
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => panic!("create private storage test root: {error}"),
        }
    }
    let path = created.expect("unique private storage test root");
    let cleanup = CleanupRoot(path.clone());
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700))
        .expect("set private storage test root mode");
    let directory = std::fs::File::open(&path).expect("open private storage test root");
    let metadata = directory
        .metadata()
        .expect("stat private storage test root");
    TestRoot {
        directory,
        device: metadata.dev(),
        inode: metadata.ino(),
        _cleanup: cleanup,
    }
}

fn observation(
    fixture: &Fixture<'_>,
    target: &ExportTarget<'_, '_>,
    authority: Authority,
) -> CurrentExportObservation {
    CurrentExportObservation {
        directory_device: target.directory_device,
        directory_inode: target.directory_inode,
        leaf: target.leaf.to_string(),
        fixture_identity: target.fixture_identity,
        authority,
        sources: fixture.sources.iter().map(|entry| entry.facts).collect(),
        summary: fixture.summary.facts,
        manifest: fixture.manifest.facts,
    }
}

struct CurrentReview;

impl CurrentExportAuthority for CurrentReview {
    fn observe(&mut self, target: ExportTarget<'_, '_>) -> Result<CurrentExportObservation, Error> {
        Ok(observation(target.fixture, &target, test_authority()))
    }
}

// Rule: empty destination leaves are invalid.
#[test]
fn leaf_rejects_empty_name() {
    assert_invalid(check::leaf(""));
}

// Rule: the destination leaf length limit accepts exactly 100 bytes.
#[test]
fn leaf_accepts_exact_length_limit() {
    check::leaf(&"x".repeat(100)).expect("100-byte destination leaf is valid");
}

// Rule: destination leaves over 100 bytes are invalid.
#[test]
fn leaf_rejects_overlength_name() {
    assert_invalid(check::leaf(&"x".repeat(101)));
}

// Rule: portable destination leaf syntax includes underscores.
#[test]
fn leaf_accepts_underscore() {
    check::leaf("approved_fixture").expect("underscore is valid destination punctuation");
}

// Rule: destination leaf names reject bytes outside the portable alphabet.
#[test]
fn leaf_rejects_nonportable_byte() {
    assert_invalid(check::leaf("safe/name"));
}

// Rule: destination leaf names cannot begin with a dot.
#[test]
fn leaf_rejects_leading_dot() {
    assert_invalid(check::leaf(".hidden"));
}

// Rule: destination leaf names cannot contain consecutive dots.
#[test]
fn leaf_rejects_double_dot() {
    assert_invalid(check::leaf("file..name"));
}

// Rule: fixture entry bytes are nonempty and their digest matches the reviewed identity.
#[test]
fn encoded_entries_reject_empty_and_unbound_bytes() {
    let empty = Entry {
        facts: item(b"", Status::SourceCurrent),
        bytes: b"",
    };
    let mut encoded = EncodedFixture { bytes: Vec::new() };
    assert_invalid(encoded.append_entry(&empty));

    let mismatch = Entry {
        facts: item(b"reviewed bytes", Status::SourceCurrent),
        bytes: b"different bytes",
    };
    let mut encoded = EncodedFixture { bytes: Vec::new() };
    assert_invalid(encoded.append_entry(&mismatch));
}

// Rule: maximum fixture and entry overhead limits keep their exact byte budgets.
#[test]
fn encoded_entries_preserve_the_maximum_fixture_limit() {
    let exact_bytes = vec![b'x'; EXPECTED_MAX_FIXTURE_BYTES - EXPECTED_ENTRY_OVERHEAD_BYTES];
    let exact = Entry {
        facts: item(&exact_bytes, Status::SourceCurrent),
        bytes: &exact_bytes,
    };
    let mut encoded = EncodedFixture { bytes: Vec::new() };
    encoded
        .append_entry(&exact)
        .expect("maximum fixture budget is accepted");
    assert_eq!(encoded.bytes.len(), EXPECTED_MAX_FIXTURE_BYTES - 1);

    let over_bytes = vec![b'x'; EXPECTED_MAX_FIXTURE_BYTES - EXPECTED_ENTRY_OVERHEAD_BYTES + 1];
    let over = Entry {
        facts: item(&over_bytes, Status::SourceCurrent),
        bytes: &over_bytes,
    };
    let mut encoded = EncodedFixture { bytes: Vec::new() };
    assert_invalid(encoded.append_entry(&over));
}

// Rule: serialized entry accounting reserves exactly one guard byte per entry.
#[test]
fn encoded_entries_preserve_the_entry_overhead_guard() {
    let under_bytes = vec![b'x'; EXPECTED_MAX_FIXTURE_BYTES - 36];
    let under = Entry {
        facts: item(&under_bytes, Status::SourceCurrent),
        bytes: &under_bytes,
    };
    let mut encoded = EncodedFixture { bytes: Vec::new() };
    assert_invalid(encoded.append_entry(&under));

    let exact_bytes = vec![b'x'; EXPECTED_MAX_FIXTURE_BYTES - EXPECTED_ENTRY_OVERHEAD_BYTES];
    let exact = Entry {
        facts: item(&exact_bytes, Status::SourceCurrent),
        bytes: &exact_bytes,
    };
    let mut encoded = EncodedFixture { bytes: Vec::new() };
    encoded
        .append_entry(&exact)
        .expect("guarded maximum entry budget is accepted");
    assert_eq!(encoded.bytes.len(), EXPECTED_MAX_FIXTURE_BYTES - 1);
}

// Rule: cumulative encoded bytes reject one byte over the guard and accept equality.
#[test]
fn encoded_entries_reject_over_budget_and_accept_the_exact_guard() {
    let bytes = b"x";
    let entry = Entry {
        facts: item(bytes, Status::SourceCurrent),
        bytes,
    };
    let mut exact = EncodedFixture {
        bytes: vec![0; EXPECTED_MAX_FIXTURE_BYTES - EXPECTED_ENTRY_OVERHEAD_BYTES - 1],
    };
    exact
        .append_entry(&entry)
        .expect("exact guarded total is accepted");
    assert_eq!(exact.bytes.len(), EXPECTED_MAX_FIXTURE_BYTES - 1);

    let mut over = EncodedFixture {
        bytes: vec![0; EXPECTED_MAX_FIXTURE_BYTES - EXPECTED_ENTRY_OVERHEAD_BYTES],
    };
    assert_invalid(over.append_entry(&entry));
}

// Rule: exactly 64 source leaves are valid.
#[test]
fn approved_accepts_exactly_64_sources() {
    let unique_sources = (0_u8..4)
        .map(|group| {
            (0_u8..16)
                .map(|offset| group * 16 + offset)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let sources = (0..64)
        .map(|index| unique_sources[index / 16].clone())
        .collect();
    let ranges = (0..64)
        .map(|index| {
            let offset = index % 16;
            (offset, offset + 1)
        })
        .collect();
    let bounded = case_with_sources(sources, ranges);
    let source_entries = entries(&bounded);
    let bounded_fixture = fixture(&bounded, &source_entries);
    let encoded = approved(&bounded_fixture, test_authority()).expect("64-source fixture is valid");
    assert_eq!(&encoded[..19], b"NS-ZOOM-TRACKED-V1\n");
}

// Rule: an encoded fixture exactly at the aggregate byte budget is accepted.
#[test]
fn approved_accepts_exact_fixture_budget() {
    let exact_total = EXPECTED_MAX_FIXTURE_BYTES + 2;
    let exact = case_at_guard_total(exact_total);
    assert_eq!(
        EXPECTED_HEADER_BUDGET
            + 3 * EXPECTED_ENTRY_OVERHEAD_BYTES
            + exact.sources[0].len()
            + exact.summary.len()
            + exact.manifest.len(),
        exact_total
    );
    let exact_entries = entries(&exact);
    let exact_fixture = fixture(&exact, &exact_entries);
    let encoded =
        approved(&exact_fixture, test_authority()).expect("exact guarded fixture budget is valid");
    assert_eq!(encoded.len(), EXPECTED_MAX_FIXTURE_BYTES - 1);

    let root = test_root();
    let receipt = export(
        &root.directory,
        "maximum.fixture",
        &exact_fixture,
        test_authority(),
        &mut CurrentReview,
    )
    .expect("the largest preflight-approved fixture publishes and reads back");
    assert_eq!(receipt.fixture_identity, identity(&encoded));
}

// Rule: an empty byte-bearing summary is rejected with the invalid-input error.
#[test]
fn approved_rejects_empty_entry_bytes() {
    let case = case_for_source(b"alpha");
    let source_entries = entries(&case);
    let mut fixture = fixture(&case, &source_entries);
    fixture.summary = Entry {
        facts: item(b"", Status::DerivedCurrent),
        bytes: b"",
    };
    assert_invalid(approved(&fixture, test_authority()));
}

// Rule: the aggregate size guard rejects one byte beyond the fixture budget.
#[test]
fn approved_rejects_one_byte_over_the_fixture_budget() {
    let over = case_at_guard_total(EXPECTED_MAX_FIXTURE_BYTES + 3);
    let source_entries = entries(&over);
    let fixture = fixture(&over, &source_entries);
    assert_invalid(approved(&fixture, test_authority()));
}

// Rule: fixture encoding propagates invalid canonical source-to-summary lineage.
#[test]
fn approved_requires_valid_lineage_before_encoding() {
    let base = case_for_source(b"alpha");
    let mut candidate = base.candidate.clone();
    candidate.epoch = neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
        ContentIdentity::from_digest([0; 32]),
    );
    let invalid = finish_case(
        candidate,
        base.sources.clone(),
        "summary claim",
        PayloadFamily::CandidateClaim,
        |_, _| {},
    );
    let source_entries = entries(&invalid);
    let fixture = fixture(&invalid, &source_entries);
    assert_invalid(approved(&fixture, test_authority()));
}

// Rule: summary bytes must still match their independently reviewed identity when encoded.
#[test]
fn approved_propagates_summary_entry_identity_failure() {
    let case = case_for_source(b"alpha");
    let source_entries = entries(&case);
    let mut fixture = fixture(&case, &source_entries);
    fixture.summary.facts.content_identity = identity(b"different summary identity");
    assert_invalid(approved(&fixture, test_authority()));
}

// Rule: stored lineage must pass structural validation and bind the exact manifest identity.
#[test]
fn lineage_rejects_invalid_structure() {
    let base = case_for_source(b"alpha");
    let mut candidate = base.candidate.clone();
    candidate.epoch = neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
        ContentIdentity::from_digest([0; 32]),
    );
    let invalid = finish_case(
        candidate,
        base.sources.clone(),
        "summary claim",
        PayloadFamily::CandidateClaim,
        |_, _| {},
    );
    let source_entries = entries(&invalid);
    let fixture = fixture(&invalid, &source_entries);
    assert_invalid(check::lineage(&fixture));
}

// Rule: malformed packed summary bytes fail canonicalization before payload decoding.
#[test]
fn lineage_rejects_malformed_packed_summary() {
    let case = case_for_source(b"alpha");
    let source_entries = entries(&case);
    let mut fixture = fixture(&case, &source_entries);
    fixture.summary.bytes = b"not packed";
    assert_invalid(check::lineage(&fixture));
}

// Rule: the manifest record digest must equal the independently reviewed manifest identity.
#[test]
fn lineage_binds_manifest_identity() {
    let case = case_for_source(b"alpha");
    let source_entries = entries(&case);
    let mut fixture = fixture(&case, &source_entries);
    fixture.manifest.facts.content_identity = identity(b"different manifest identity");
    assert_invalid(check::lineage(&fixture));
}

// Rule: only candidate-claim bytes with the exact manifest attachment and references are exportable.
#[test]
fn lineage_requires_candidate_claim_payload_bindings() {
    for invalid_field in 0..3 {
        let candidate = candidate_for_sources(&[b"alpha".to_vec()], &[(0, 5)]);
        let case = finish_case(
            candidate,
            vec![b"alpha".to_vec()],
            "summary claim",
            PayloadFamily::CandidateClaim,
            |candidate, wire| match invalid_field {
                0 => {
                    *wire = payload_wire(candidate, "summary claim", PayloadFamily::Episode);
                }
                1 => {
                    wire.attachment_blake3 = Some(
                        blake3::Hash::from_bytes(identity(b"other attachment").digest_bytes())
                            .to_hex()
                            .to_string(),
                    );
                }
                _ => wire
                    .references
                    .retain(|reference| reference.role != "policy"),
            },
        );
        let source_entries = entries(&case);
        let fixture = fixture(&case, &source_entries);
        assert_invalid(check::lineage(&fixture));
    }
}

fn edited_summary(bytes: &[u8], edits: &[(&str, &str)]) -> Vec<u8> {
    let schema = kamacite_core::PreservesSchema {
        schema_version: "neural-stream.memory-payload.v1",
        root_label: "MemoryPayloadV1",
    };
    let mut text = kamacite_core::canonicalize_preserves(
        bytes,
        kamacite_core::PreservesSyntax::Packed,
        schema,
        crate::kamacite::codec::limits(),
    )
    .expect("canonical test summary")
    .text_projection;
    for (from, to) in edits {
        assert_eq!(text.matches(from).count(), 1, "{from}");
        text = text.replacen(from, to, 1);
    }
    kamacite_core::canonicalize_preserves(
        text.as_bytes(),
        kamacite_core::PreservesSyntax::Text,
        schema,
        crate::kamacite::codec::limits(),
    )
    .expect("edited test summary stays canonical Preserves")
    .packed_bytes
}

type WireEdit = fn(&Candidate, &mut crate::kamacite::families::PayloadWire);

fn case_with_edited_wire(edit: WireEdit) -> Case {
    let candidate = candidate_for_sources(&[b"alpha".to_vec()], &[(0, 5)]);
    finish_case(
        candidate,
        vec![b"alpha".to_vec()],
        "summary claim",
        PayloadFamily::CandidateClaim,
        edit,
    )
}

// Rule: the summary is exportable only as exactly the bytes admission writes
// for the lineage: no other encoding of the payload, no other schema or
// family label, family identity or version 0, no evidence kind, no inputs
// or content admission reorders or refuses, and no derived reference
// repeated or out of order. Inputs in admission's order and another nonzero
// version stay exportable.
#[test]
fn lineage_requires_the_encoder_form_of_the_payload() {
    let case = case_for_source(b"alpha");
    let source_entries = entries(&case);
    check::lineage(&fixture(&case, &source_entries)).expect("encoder form is exportable");
    let accepted: [WireEdit; 2] = [
        |_, wire| wire.inputs = vec!["a".to_string(), "b".to_string()],
        |_, wire| wire.schema_version = 2,
    ];
    for (index, edit) in accepted.into_iter().enumerate() {
        let case = case_with_edited_wire(edit);
        let source_entries = entries(&case);
        assert!(
            check::lineage(&fixture(&case, &source_entries)).is_ok(),
            "accepted {index}"
        );
    }
    let variants = [
        edited_summary(&case.summary, &[(" [] [<", " #{} [<")]),
        edited_summary(
            &case.summary,
            &[
                ("[<ReferenceWire", "#{<ReferenceWire"),
                (">] <None>", ">} <None>"),
            ],
        ),
        edited_summary(&case.summary, &[("\">>", "\" 0>>")]),
    ];
    for (index, variant) in variants.iter().enumerate() {
        let mut fixture = fixture(&case, &source_entries);
        fixture.summary.bytes = variant;
        assert!(
            matches!(check::lineage(&fixture), Err(Error::Invalid)),
            "variant {index}"
        );
    }
    let refused: [WireEdit; 15] = [
        |_, wire| wire.schema = "neural-stream.memory-payload.v2".to_string(),
        |_, wire| wire.family = "verified-claim".to_string(),
        |candidate, wire| {
            wire.family_identity =
                payload_wire(candidate, "summary claim", PayloadFamily::Episode).family_identity;
        },
        |_, wire| wire.schema_version = 0,
        |_, wire| wire.evidence_kind = Some("observation".to_string()),
        |_, wire| wire.evidence_kind = Some("not-a-kind".to_string()),
        |_, wire| wire.inputs = vec!["b".to_string(), "a".to_string()],
        |_, wire| wire.inputs = vec!["a".to_string(), "a".to_string()],
        |_, wire| wire.inputs = vec![String::new()],
        |_, wire| wire.inputs = (0..65).map(|index| format!("{index:02}")).collect(),
        |_, wire| wire.content = String::new(),
        |_, wire| wire.content = "x".repeat(4_097),
        |_, wire| {
            let repeated = wire.references[0].clone();
            wire.references.insert(0, repeated);
        },
        |_, wire| wire.references.reverse(),
        |_, wire| {
            let unread = crate::kamacite::families::ReferenceWire {
                role: "evidence".to_string(),
                expected_family: "episode".to_string(),
                content_blake3: blake3::Hash::from_bytes(identity(b"unread").digest_bytes())
                    .to_hex()
                    .to_string(),
            };
            wire.references.push(unread);
        },
    ];
    for (index, edit) in refused.into_iter().enumerate() {
        let case = case_with_edited_wire(edit);
        let source_entries = entries(&case);
        assert!(
            matches!(
                check::lineage(&fixture(&case, &source_entries)),
                Err(Error::Invalid)
            ),
            "edit {index}"
        );
    }
}

// Rule: source review identity, source bytes, and the exact child span all match lineage.
#[test]
fn lineage_binds_source_identity_and_leaf_span() {
    let facts_case = case_for_source(b"alpha");
    let mut facts_entries = entries(&facts_case);
    facts_entries[0].facts.content_identity = identity(b"different source identity");
    let facts_fixture = fixture(&facts_case, &facts_entries);
    assert_invalid(check::lineage(&facts_fixture));

    let original = b"alpha".to_vec();
    let changed = b"bravo".to_vec();
    let mut candidate = candidate_for_sources(&[original], &[(0, 5)]);
    let original_identity = candidate.leaves[0].source;
    let changed_child = crate::summary_zoom::lineage::leaf_identity(
        original_identity,
        crate::summary_zoom::lineage::ByteRange {
            start_bytes: 0,
            end_bytes: 5,
        },
        &changed,
    );
    candidate.leaves[0].child = changed_child;
    candidate.children[0] = changed_child;
    let changed_case = finish_case(
        candidate,
        vec![changed],
        "summary claim",
        PayloadFamily::CandidateClaim,
        |_, _| {},
    );
    let mut changed_entries = entries(&changed_case);
    changed_entries[0].facts.content_identity = original_identity;
    let changed_fixture = fixture(&changed_case, &changed_entries);
    assert_invalid(check::lineage(&changed_fixture));

    let mut candidate = candidate_for_sources(&[b"alpha".to_vec()], &[(0, 5)]);
    let wrong_child = identity(b"wrong child span");
    candidate.leaves[0].child = wrong_child;
    candidate.children[0] = wrong_child;
    let span_case = finish_case(
        candidate,
        vec![b"alpha".to_vec()],
        "summary claim",
        PayloadFamily::CandidateClaim,
        |_, _| {},
    );
    let span_entries = entries(&span_case);
    let span_fixture = fixture(&span_case, &span_entries);
    assert_invalid(check::lineage(&span_fixture));
}

// Rule: current export authority must match every prepared destination component.
#[test]
fn current_export_rejects_mismatched_destination() {
    let case = case_for_source(b"alpha");
    let source_entries = entries(&case);
    let fixture = fixture(&case, &source_entries);
    let root = test_root();
    let target = ExportTarget {
        directory: &root.directory,
        leaf: "approved.fixture",
        directory_device: root.device,
        directory_inode: root.inode,
        fixture_identity: identity(b"prepared fixture identity"),
        fixture: &fixture,
    };
    for component in 0..3 {
        let mut observed = observation(&fixture, &target, test_authority());
        match component {
            0 => observed.directory_device = root.device.wrapping_add(1),
            1 => observed.leaf.push_str("-different"),
            _ => observed.fixture_identity = identity(b"different fixture identity"),
        }
        assert_error(
            authority::current_export(&fixture, test_authority(), &target, observed),
            Error::Denied,
        );
    }
}

// Rule: current export authority matches the complete ordered source and derivative fact set.
#[test]
fn current_export_rejects_mismatched_item_facts() {
    let case = case_with_sources(
        vec![b"alpha".to_vec(), b"bravo".to_vec()],
        vec![(0, 5), (0, 5)],
    );
    let source_entries = entries(&case);
    let fixture = fixture(&case, &source_entries);
    let root = test_root();
    let target = ExportTarget {
        directory: &root.directory,
        leaf: "approved.fixture",
        directory_device: root.device,
        directory_inode: root.inode,
        fixture_identity: identity(b"prepared fixture identity"),
        fixture: &fixture,
    };
    for item_field in 0..4 {
        let mut observed = observation(&fixture, &target, test_authority());
        match item_field {
            0 => observed.sources.truncate(1),
            1 => observed.sources[0].review_identity = identity(b"changed source review"),
            2 => observed.summary.review_identity = identity(b"changed summary review"),
            _ => observed.manifest.review_identity = identity(b"changed manifest review"),
        }
        assert_error(
            authority::current_export(&fixture, test_authority(), &target, observed),
            Error::Denied,
        );
    }
}

// Rule: effect-time policy must still authorize a tracked fixture, not only governed storage.
#[test]
fn current_export_rejects_a_non_track_decision() {
    let case = case_for_source(b"alpha");
    let source_entries = entries(&case);
    let fixture = fixture(&case, &source_entries);
    let root = test_root();
    let target = ExportTarget {
        directory: &root.directory,
        leaf: "approved.fixture",
        directory_device: root.device,
        directory_inode: root.inode,
        fixture_identity: identity(b"prepared fixture identity"),
        fixture: &fixture,
    };
    let mut observed = observation(&fixture, &target, test_authority());
    observed.authority.can_export = false;
    assert_error(
        authority::current_export(&fixture, test_authority(), &target, observed),
        Error::Denied,
    );
}

/// Run `read_back` with a deadline. Should it block in open(2) on a FIFO, a
/// writer is opened to release it and the test fails instead of hanging.
fn read_back_without_blocking(root: &TestRoot, leaf: &str, bytes: &[u8]) -> Result<(), Error> {
    let directory = root.directory.try_clone().expect("clone test root");
    let thread_leaf = leaf.to_string();
    let thread_bytes = bytes.to_vec();
    let (sender, receiver) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || {
        let _ = sender.send(read_back(&directory, &thread_leaf, &thread_bytes));
    });
    let result = receiver.recv_timeout(std::time::Duration::from_secs(10));
    if result.is_err() {
        let _released = rustix::fs::openat(
            &root.directory,
            leaf,
            rustix::fs::OFlags::WRONLY | rustix::fs::OFlags::CLOEXEC | rustix::fs::OFlags::NONBLOCK,
            rustix::fs::Mode::empty(),
        );
    }
    reader.join().expect("read_back thread");
    result.expect("read_back blocked on the published leaf")
}

fn fifo(root: &TestRoot, leaf: &str) {
    rustix::fs::mkfifoat(
        &root.directory,
        leaf,
        rustix::fs::Mode::from_raw_mode(0o600),
    )
    .expect("create FIFO at the published leaf");
}

// Rule: readback accepts only the exact bytes of a regular published file.
#[test]
fn read_back_accepts_only_the_exact_regular_file() {
    let root = test_root();
    let published = rustix::fs::openat(
        &root.directory,
        "approved.fixture",
        rustix::fs::OFlags::WRONLY
            | rustix::fs::OFlags::CREATE
            | rustix::fs::OFlags::EXCL
            | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::from_raw_mode(0o600),
    )
    .expect("create published leaf");
    assert_eq!(
        rustix::io::write(&published, b"published fixture"),
        Ok(b"published fixture".len())
    );
    drop(published);
    assert!(matches!(
        read_back_without_blocking(&root, "approved.fixture", b"published fixture"),
        Ok(())
    ));
    assert_error(
        read_back_without_blocking(&root, "approved.fixture", b"published fixturf"),
        Error::Uncertain,
    );
    assert_error(
        read_back_without_blocking(&root, "missing.fixture", b"published fixture"),
        Error::Uncertain,
    );
}

// Rule: a FIFO renamed over the published leaf with no writer is refused at
// once instead of blocking export in open(2).
#[test]
fn read_back_does_not_block_on_a_fifo_without_a_writer() {
    let root = test_root();
    fifo(&root, "approved.fixture");
    assert_error(
        read_back_without_blocking(&root, "approved.fixture", b"published fixture"),
        Error::Uncertain,
    );
}

// Rule: a FIFO is not a published file even when it yields exactly the
// published bytes followed by end of file.
#[test]
fn read_back_refuses_a_fifo_holding_the_exact_bytes() {
    let root = test_root();
    fifo(&root, "approved.fixture");
    let flags = rustix::fs::OFlags::NONBLOCK | rustix::fs::OFlags::CLOEXEC;
    let _held_reader = rustix::fs::openat(
        &root.directory,
        "approved.fixture",
        rustix::fs::OFlags::RDONLY | flags,
        rustix::fs::Mode::empty(),
    )
    .expect("hold the FIFO open for reading");
    let writer = rustix::fs::openat(
        &root.directory,
        "approved.fixture",
        rustix::fs::OFlags::WRONLY | flags,
        rustix::fs::Mode::empty(),
    )
    .expect("open the FIFO for writing");
    assert_eq!(
        rustix::io::write(&writer, b"published fixture"),
        Ok(b"published fixture".len())
    );
    drop(writer);
    assert_error(
        read_back_without_blocking(&root, "approved.fixture", b"published fixture"),
        Error::Uncertain,
    );
}
// Two export guards the mutation sweep found unpinned. The fixture-shape guard
// is defence in depth (the encoder refuses a cached fixture too), so its test
// pins the behaviour rather than that clause alone; the freshness guard is the
// only check that a reobserved authority names the snapshot's policy and no
// earlier time.
mod unpinned_export_guards {
    use super::*;

    const SOURCE: &[u8] = b"source bytes";
    const SUMMARY: &[u8] = b"summary bytes";
    const MANIFEST: &[u8] = b"manifest bytes";

    fn entry(bytes: &'static [u8], status: Status) -> Entry<'static> {
        Entry {
            facts: super::item(bytes, status),
            bytes,
        }
    }

    fn fixture<'a>(sources: &'a [Entry<'static>], caches: &'a [Entry<'static>]) -> Fixture<'a> {
        Fixture {
            sources,
            summary: entry(SUMMARY, Status::DerivedCurrent),
            manifest: entry(MANIFEST, Status::DerivedCurrent),
            caches,
        }
    }

    #[test]
    fn a_cached_or_oversized_fixture_is_not_approved() {
        let one = [entry(SOURCE, Status::SourceCurrent)];
        let caches = [entry(b"cached projection", Status::DerivedCurrent)];
        assert!(
            matches!(
                super::super::approved(&fixture(&one, &caches), super::test_authority()),
                Err(Error::Invalid)
            ),
            "a fixture carrying cached projections was approved"
        );

        let many: Vec<Entry<'static>> = (0..65)
            .map(|_| entry(SOURCE, Status::SourceCurrent))
            .collect();
        assert!(
            matches!(
                super::super::approved(&fixture(&many, &[]), super::test_authority()),
                Err(Error::Invalid)
            ),
            "a fixture with 65 sources was approved"
        );
    }

    #[test]
    fn a_reobserved_authority_must_match_the_snapshot() {
        let sources = [entry(SOURCE, Status::SourceCurrent)];
        let fixture = fixture(&sources, &[]);
        let directory = std::fs::File::open("/").expect("a directory capability");
        let target = ExportTarget {
            directory: &directory,
            leaf: "fixture.json",
            directory_device: 7,
            directory_inode: 11,
            fixture_identity: identity(b"fixture bytes"),
            fixture: &fixture,
        };
        let snapshot = super::test_authority();
        let observed = |authority: Authority| CurrentExportObservation {
            directory_device: target.directory_device,
            directory_inode: target.directory_inode,
            leaf: target.leaf.to_string(),
            fixture_identity: target.fixture_identity,
            authority,
            sources: sources.iter().map(|entry| entry.facts).collect(),
            summary: entry(SUMMARY, Status::DerivedCurrent).facts,
            manifest: entry(MANIFEST, Status::DerivedCurrent).facts,
        };
        let stale = Authority {
            policy_identity: identity(b"a replaced policy"),
            ..snapshot
        };
        assert!(
            matches!(
                super::super::authority::current_export(
                    &fixture,
                    snapshot,
                    &target,
                    observed(stale)
                ),
                Err(Error::Denied)
            ),
            "an authority naming another policy was accepted"
        );
        let earlier = Authority {
            observed_at: snapshot.observed_at - 1,
            ..snapshot
        };
        assert!(
            matches!(
                super::super::authority::current_export(
                    &fixture,
                    snapshot,
                    &target,
                    observed(earlier)
                ),
                Err(Error::Denied)
            ),
            "an authority observed before the snapshot was accepted"
        );
        assert!(
            super::super::authority::current_export(
                &fixture,
                snapshot,
                &target,
                observed(snapshot)
            )
            .is_ok(),
            "the fresh observation was refused"
        );
    }
}
