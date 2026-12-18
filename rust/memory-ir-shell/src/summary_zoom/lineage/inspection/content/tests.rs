use super::super::super::codec;
use super::super::super::model::{ContentObservation, Error};
use neural_stream_memory_ir_contracts_core::ContentIdentity;
use neural_stream_memory_ir_contracts_core::contracts::{
    ArtifactFamily, ArtifactReference, DomainText, MemoryPayload, PayloadDraft, ReferenceRole,
};
use neural_stream_memory_ir_core::admission::{EvidenceInputRole, SourceRole};
use neural_stream_memory_ir_core::summary_zoom::{Candidate, Failure, RawLeaf};
use neural_stream_memory_ir_query_core::query::{Field, Record};
use neural_stream_memory_ir_store_core::store::EpochIdentity;

const fn identity(value: u8) -> ContentIdentity {
    ContentIdentity::from_digest([value; 32])
}

fn hex(value: ContentIdentity) -> String {
    blake3::Hash::from_bytes(value.digest_bytes())
        .to_hex()
        .to_string()
}

fn digest(bytes: &[u8]) -> ContentIdentity {
    ContentIdentity::from_digest(*blake3::hash(bytes).as_bytes())
}

fn candidate() -> Candidate {
    let child = identity(2);
    let source = identity(3);
    Candidate {
        epoch: EpochIdentity::from_content(identity(1)),
        content: identity(10),
        manifest: identity(11),
        children: vec![child],
        leaves: vec![RawLeaf {
            child,
            source,
            start_bytes: 0,
            end_bytes: 4,
            chronology: 10,
        }],
        from: 10,
        until: 10,
        compiler_version: identity(12),
        compiler_config: identity(13),
        policy: identity(14),
        authority: identity(15),
        tests: vec![identity(16)],
        known_loss: "details compressed".to_string(),
        uncertainty: "source truth is unverified".to_string(),
        generation: None,
    }
}

fn references(candidate: &Candidate, evidence_only: bool) -> Vec<ArtifactReference> {
    let mut refs = vec![ArtifactReference::bind(
        ReferenceRole::Evidence,
        ArtifactFamily::Episode,
        candidate.leaves[0].source,
    )];
    if !evidence_only {
        refs.extend([
            ArtifactReference::bind(
                ReferenceRole::Compiler,
                ArtifactFamily::SymbolicRule,
                candidate.compiler_version,
            ),
            ArtifactReference::bind(
                ReferenceRole::Policy,
                ArtifactFamily::SymbolicRule,
                candidate.policy,
            ),
            ArtifactReference::bind(
                ReferenceRole::Test,
                ArtifactFamily::Evidence,
                candidate.tests[0],
            ),
        ]);
    }
    refs
}

#[derive(Clone, Copy)]
enum CandidateReference {
    Compiler,
    Policy,
    Test,
}

fn references_without(
    candidate: &Candidate,
    omitted: CandidateReference,
) -> Vec<ArtifactReference> {
    let mut refs = Vec::with_capacity(4);
    refs.push(ArtifactReference::bind(
        ReferenceRole::Evidence,
        ArtifactFamily::Episode,
        candidate.leaves[0].source,
    ));
    if !matches!(omitted, CandidateReference::Compiler) {
        refs.push(ArtifactReference::bind(
            ReferenceRole::Compiler,
            ArtifactFamily::SymbolicRule,
            candidate.compiler_version,
        ));
    }
    if !matches!(omitted, CandidateReference::Policy) {
        refs.push(ArtifactReference::bind(
            ReferenceRole::Policy,
            ArtifactFamily::SymbolicRule,
            candidate.policy,
        ));
    }
    if !matches!(omitted, CandidateReference::Test) {
        refs.push(ArtifactReference::bind(
            ReferenceRole::Test,
            ArtifactFamily::Evidence,
            candidate.tests[0],
        ));
    }
    refs
}

fn payload(
    candidate: &Candidate,
    family: ArtifactFamily,
    attachment: ContentIdentity,
    evidence_only: bool,
    text: &str,
) -> MemoryPayload {
    let draft = PayloadDraft {
        schema_version: 1,
        content: DomainText::parse("fixture", text).expect("fixture text"),
        inputs: Vec::new(),
        references: references(candidate, evidence_only),
        evidence_kind: None,
        attachment_identity: Some(attachment),
    };
    match family {
        ArtifactFamily::CandidateClaim => {
            neural_stream_memory_ir_contracts_core::contracts::admit_candidate_claim(draft)
                .expect("candidate payload")
        }
        ArtifactFamily::VerifiedClaim => {
            neural_stream_memory_ir_contracts_core::contracts::admit_verified_claim(draft)
                .expect("verified payload")
        }
        other => panic!("unexpected test family: {other:?}"),
    }
}

fn payload_without_reference(
    candidate: &Candidate,
    omitted: CandidateReference,
    attachment: ContentIdentity,
    text: &str,
) -> MemoryPayload {
    let draft = PayloadDraft {
        schema_version: 1,
        content: DomainText::parse("fixture", text).expect("fixture text"),
        inputs: Vec::new(),
        references: references_without(candidate, omitted),
        evidence_kind: None,
        attachment_identity: Some(attachment),
    };
    neural_stream_memory_ir_contracts_core::contracts::admit_candidate_claim(draft)
        .expect("candidate payload")
}

fn projected_bytes(payload: &MemoryPayload, policy: ContentIdentity) -> Vec<u8> {
    crate::kamacite::families::project_payload(payload, policy)
        .expect("payload projection")
        .canonical_preserves
}

struct Bundle {
    record: Record,
    epoch: EpochIdentity,
    artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    content_identity: ContentIdentity,
    content: Vec<u8>,
    manifest_identity: ContentIdentity,
    manifest: Vec<u8>,
    role: EvidenceInputRole,
    source_role: SourceRole,
    admission_identity: ContentIdentity,
    admission: crate::ingestion::AdmissionReceipt,
    repository: crate::commit::RepositoryReceipt,
}

fn bundle(
    mut candidate: Candidate,
    family: ArtifactFamily,
    attachment: Option<ContentIdentity>,
    evidence_only: bool,
    text: &str,
) -> Bundle {
    let manifest = super::super::super::canonical_manifest(&candidate).expect("canonical manifest");
    candidate.manifest = digest(&manifest);
    let payload = payload(
        &candidate,
        family,
        attachment.unwrap_or(candidate.manifest),
        evidence_only,
        text,
    );
    let content = projected_bytes(&payload, candidate.policy);
    let content_identity = digest(&content);
    let manifest_identity = candidate.manifest;
    let artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse("candidate")
        .expect("candidate artifact");
    let record = Record {
        artifact_id: artifact.clone(),
        content_identity,
        family: ArtifactFamily::CandidateClaim,
        scope: DomainText::parse("fixture", "task:zoom").expect("scope"),
        valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
            from: Some(10),
            until: Some(80),
        },
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate,
        sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
        available_fields: vec![Field::Content, Field::Provenance],
    };
    let committed_epoch = EpochIdentity::from_content(identity(20));
    let admission_identity = identity(21);
    let repository = crate::commit::RepositoryReceipt {
        schema: "fixture",
        transaction_blake3: String::new(),
        parent_epoch_blake3: hex(candidate.epoch.content_identity()),
        transition_epoch_blake3: hex(committed_epoch.content_identity()),
        publication_epoch_blake3: String::new(),
        policy_blake3: hex(candidate.policy),
        authority_decision_blake3: hex(candidate.authority),
        authority_binding: None,
        transaction_adapter: String::new(),
        publication_adapter: None,
        observed_phases: Vec::new(),
        status: crate::commit::ExecutionStatus::Published,
        rollback_transition: false,
        evidence_deleted: false,
        non_claims: Vec::new(),
        receipt_blake3: "fixture-repository-receipt".to_string(),
    };
    let admission = crate::ingestion::AdmissionReceipt {
        schema: "fixture",
        admission_blake3: hex(admission_identity),
        input_blake3: hex(content_identity),
        source_blake3: String::new(),
        inbound_adapter: String::new(),
        policy_blake3: hex(candidate.policy),
        authority_decision_blake3: hex(candidate.authority),
        decision: "accept",
        rejection: None,
        redaction_adapter: None,
        redaction_blake3: None,
        information_loss: false,
        readmitted_admission_blake3: None,
        redacted_content_blake3: None,
        quarantine_adapter: None,
        quarantine_blake3: None,
        quarantine_stored: false,
        repository_receipt_blake3: Some(repository.receipt_blake3.clone()),
        repository_transaction_blake3: None,
        status: crate::ingestion::AdmissionStatus::Published,
        persisted: true,
        raw_retrieval_exposed: false,
        truth_verified: false,
        non_claims: Vec::new(),
        receipt_blake3: String::new(),
    };
    Bundle {
        record,
        epoch: committed_epoch,
        artifact,
        content_identity,
        content,
        manifest_identity,
        manifest,
        role: EvidenceInputRole::DerivedSummary,
        source_role: SourceRole::Model,
        admission_identity,
        admission,
        repository,
    }
}

fn bundle_without_reference(
    candidate: Candidate,
    omitted: CandidateReference,
    text: &str,
) -> Bundle {
    let mut value = bundle(
        candidate.clone(),
        ArtifactFamily::CandidateClaim,
        None,
        false,
        text,
    );
    let payload = payload_without_reference(&candidate, omitted, value.manifest_identity, text);
    value.content = projected_bytes(&payload, candidate.policy);
    value.content_identity = digest(&value.content);
    value.record.content_identity = value.content_identity;
    value.admission.input_blake3 = hex(value.content_identity);
    value
}

impl Bundle {
    fn observation(&self) -> ContentObservation<'_> {
        ContentObservation {
            epoch: self.epoch,
            artifact_id: self.artifact.clone(),
            content_identity: self.content_identity,
            content: &self.content,
            manifest_identity: self.manifest_identity,
            manifest: &self.manifest,
            role: self.role,
            source_role: self.source_role,
            admission_identity: self.admission_identity,
            admission: &self.admission,
            repository: &self.repository,
        }
    }

    fn read(&self) -> Result<Candidate, Error> {
        super::verified_read(&self.observation(), &self.record)
    }
}

fn error_name(result: Result<Candidate, Error>) -> String {
    format!("{:?}", result.expect_err("readback must reject"))
}

impl Bundle {
    fn with_content(mut self, content: Vec<u8>) -> Self {
        self.content_identity = digest(&content);
        self.record.content_identity = self.content_identity;
        self.admission.input_blake3 = hex(self.content_identity);
        self.content = content;
        self
    }
}

fn payload_wire(bytes: &[u8]) -> crate::kamacite::families::PayloadWire {
    let packed = kamacite_core::canonicalize_preserves(
        bytes,
        kamacite_core::PreservesSyntax::Packed,
        crate::kamacite::families::payload_schema(),
        crate::kamacite::codec::limits(),
    )
    .expect("canonical payload");
    kamacite_core::decode_typed_preserves(&packed).expect("payload wire")
}

fn reencoded_payload(
    bytes: &[u8],
    edit: impl FnOnce(&mut crate::kamacite::families::PayloadWire),
) -> Vec<u8> {
    let mut wire = payload_wire(bytes);
    edit(&mut wire);
    kamacite_core::encode_typed_preserves(
        &wire,
        crate::kamacite::families::payload_schema(),
        crate::kamacite::codec::limits(),
    )
    .expect("payload encodes")
    .packed_bytes
}

fn edited_payload(bytes: &[u8], edits: &[(&str, &str)]) -> Vec<u8> {
    let mut text = kamacite_core::canonicalize_preserves(
        bytes,
        kamacite_core::PreservesSyntax::Packed,
        crate::kamacite::families::payload_schema(),
        crate::kamacite::codec::limits(),
    )
    .expect("canonical payload")
    .text_projection;
    for (from, to) in edits {
        assert_eq!(text.matches(from).count(), 1, "{from}");
        text = text.replacen(from, to, 1);
    }
    kamacite_core::canonicalize_preserves(
        text.as_bytes(),
        kamacite_core::PreservesSyntax::Text,
        crate::kamacite::families::payload_schema(),
        crate::kamacite::codec::limits(),
    )
    .expect("edited payload stays canonical Preserves")
    .packed_bytes
}

fn generation_candidate(mut candidate: Candidate) -> Candidate {
    use neural_stream_memory_ir_core::summary_zoom::generation::{
        Decoding, Framing, Record, Template,
    };
    let template = Template {
        framing: Framing::LengthPrefixed,
        prefix: b"prefix".to_vec(),
        separator: b"separator".to_vec(),
        suffix: b"suffix".to_vec(),
    };
    let template_identity =
        digest(&codec::generation::template_bytes(&template).expect("template bytes"));
    let input_manifest_bytes =
        codec::generation::input_manifest(&candidate, template_identity, &[], &[], &[])
            .expect("input manifest");
    let rendered_input = b"exact rendered input".to_vec();
    let output = b"model output".to_vec();
    candidate.generation = Some(Record {
        repository_parent: candidate.epoch,
        input_manifest: digest(&input_manifest_bytes),
        input_manifest_bytes,
        input_children: Vec::new(),
        raw_order: Vec::new(),
        raw_artifacts: Vec::new(),
        template_identity,
        template,
        input_identity: digest(&rendered_input),
        rendered_input,
        model_revision: identity(30),
        decoding: Decoding {
            max_output_tokens: 32,
            temperature_ppm: 100_000,
            top_p_ppm: 900_000,
            top_k: 0,
            seed: 17,
        },
        output_identity: digest(&output),
        output,
    });
    candidate
}

// Pins rejection of a content adapter that returns bytes for another artifact.
#[test]
fn wrong_artifact_returns_content_error() {
    let mut value = bundle(
        candidate(),
        ArtifactFamily::CandidateClaim,
        None,
        false,
        "untrusted derived note",
    );
    value.artifact =
        neural_stream_memory_ir_contracts_core::ArtifactId::parse("other").expect("other artifact");
    assert_eq!(error_name(value.read()), "Content");
}

// Pins the observation identity independently from its matching content bytes.
#[test]
fn mismatched_observed_content_identity_returns_content_error() {
    let mut value = bundle(
        candidate(),
        ArtifactFamily::CandidateClaim,
        None,
        false,
        "untrusted derived note",
    );
    value.content_identity = identity(99);
    assert_eq!(error_name(value.read()), "Content");
}

// Pins the digest binding between observed content bytes and the query record.
#[test]
fn mismatched_content_bytes_return_content_error() {
    let mut value = bundle(
        candidate(),
        ArtifactFamily::CandidateClaim,
        None,
        false,
        "untrusted derived note",
    );
    value.content = projected_bytes(
        &payload(
            &candidate(),
            ArtifactFamily::CandidateClaim,
            value.manifest_identity,
            false,
            "different note",
        ),
        identity(14),
    );
    assert_eq!(error_name(value.read()), "Content");
}

// Pins refusal when the manifest bytes do not match their observed identity.
#[test]
fn mismatched_manifest_digest_returns_content_error() {
    let mut value = bundle(
        candidate(),
        ArtifactFamily::CandidateClaim,
        None,
        false,
        "untrusted derived note",
    );
    value.manifest.push(b' ');
    assert_eq!(error_name(value.read()), "Content");
}

// Pins structural validation after a manifest has been rehashed.
#[test]
fn rehashed_manifest_with_missing_child_returns_lineage_error() {
    let mut malformed = candidate();
    malformed.children.clear();
    let mut value = bundle(
        malformed,
        ArtifactFamily::CandidateClaim,
        None,
        false,
        "untrusted derived note",
    );
    value.manifest_identity = digest(&value.manifest);
    assert_eq!(
        error_name(value.read()),
        format!("Lineage({:?})", Failure::Children)
    );
}

// Pins that readback accepts only a candidate-claim payload and derived role.
#[test]
fn wrong_payload_family_returns_binding_error() {
    let value = bundle(
        candidate(),
        ArtifactFamily::VerifiedClaim,
        None,
        false,
        "untrusted derived note",
    );
    let packed = kamacite_core::canonicalize_preserves(
        &value.content,
        kamacite_core::PreservesSyntax::Packed,
        kamacite_core::PreservesSchema {
            schema_version: "neural-stream.memory-payload.v1",
            root_label: "MemoryPayloadV1",
        },
        crate::kamacite::codec::limits(),
    )
    .expect("canonical verified-claim payload");
    let payload =
        kamacite_core::decode_typed_preserves::<crate::kamacite::families::PayloadWire>(&packed)
            .expect("verified-claim payload wire");
    assert_eq!(payload.family, "verified-claim");
    assert_eq!(error_name(value.read()), "Binding");
}

// Pins that only an admitted derived-summary role can be returned.
#[test]
fn wrong_evidence_role_returns_binding_error() {
    let mut value = bundle(
        candidate(),
        ArtifactFamily::CandidateClaim,
        None,
        false,
        "untrusted derived note",
    );
    value.role = EvidenceInputRole::Observation;
    assert_eq!(error_name(value.read()), "Binding");
}

// Pins that candidate readback is rooted in a model source.
#[test]
fn wrong_source_role_returns_binding_error() {
    let mut value = bundle(
        candidate(),
        ArtifactFamily::CandidateClaim,
        None,
        false,
        "untrusted derived note",
    );
    value.source_role = SourceRole::Instrument;
    assert_eq!(error_name(value.read()), "Binding");
}

// Pins refusal of an all-zero admission identity after receipt binding.
#[test]
fn zero_admission_identity_returns_binding_error() {
    let mut value = bundle(
        candidate(),
        ArtifactFamily::CandidateClaim,
        None,
        false,
        "untrusted derived note",
    );
    value.admission_identity = ContentIdentity::from_digest([0; 32]);
    value.admission.admission_blake3 = hex(value.admission_identity);
    assert_eq!(error_name(value.read()), "Binding");
}

// Pins that payload bytes read back only when they are exactly the bytes
// admission writes for the lineage: a set for a sequence, an extra field in
// an optional record, another schema or family label, another family's
// nominal identity, family version 0, an evidence kind, inputs admission
// reorders or refuses, content outside 1..=4096 bytes, or a derived
// reference repeated or out of order is refused. Inputs in admission's order
// and another nonzero version still read back.
#[test]
fn payload_outside_the_encoder_form_returns_binding_error() {
    let base = || {
        bundle(
            candidate(),
            ArtifactFamily::CandidateClaim,
            None,
            false,
            "untrusted derived note",
        )
    };
    assert!(base().read().is_ok());
    let canonical = base().content;
    for (index, accepted) in [
        reencoded_payload(&canonical, |wire| {
            wire.inputs = vec!["a".to_string(), "b".to_string()];
        }),
        reencoded_payload(&canonical, |wire| wire.schema_version = 2),
    ]
    .into_iter()
    .enumerate()
    {
        assert!(
            base().with_content(accepted).read().is_ok(),
            "accepted {index}"
        );
    }
    let verified = payload_wire(
        &bundle(
            candidate(),
            ArtifactFamily::VerifiedClaim,
            None,
            false,
            "untrusted derived note",
        )
        .content,
    );
    let variants = [
        edited_payload(&canonical, &[(" [] [<", " #{} [<")]),
        edited_payload(
            &canonical,
            &[
                ("[<ReferenceWire", "#{<ReferenceWire"),
                (">] <None>", ">} <None>"),
            ],
        ),
        edited_payload(&canonical, &[("\">>", "\" 0>>")]),
        reencoded_payload(&canonical, |wire| {
            wire.schema = "neural-stream.memory-payload.v2".to_string();
        }),
        reencoded_payload(&canonical, |wire| {
            wire.family = "verified-claim".to_string();
        }),
        reencoded_payload(&canonical, |wire| {
            wire.family_identity = verified.family_identity.clone();
        }),
        reencoded_payload(&canonical, |wire| wire.schema_version = 0),
        reencoded_payload(&canonical, |wire| {
            wire.evidence_kind = Some("observation".to_string());
        }),
        reencoded_payload(&canonical, |wire| {
            wire.evidence_kind = Some("not-a-kind".to_string());
        }),
        reencoded_payload(&canonical, |wire| {
            wire.inputs = vec!["b".to_string(), "a".to_string()];
        }),
        reencoded_payload(&canonical, |wire| {
            wire.inputs = vec!["a".to_string(), "a".to_string()];
        }),
        reencoded_payload(&canonical, |wire| wire.inputs = vec![String::new()]),
        reencoded_payload(&canonical, |wire| {
            wire.inputs = (0..65).map(|index| format!("{index:02}")).collect();
        }),
        reencoded_payload(&canonical, |wire| wire.content = String::new()),
        reencoded_payload(&canonical, |wire| wire.content = "x".repeat(4_097)),
        reencoded_payload(&canonical, |wire| {
            let repeated = wire.references[0].clone();
            wire.references.insert(0, repeated);
        }),
        reencoded_payload(&canonical, |wire| wire.references.reverse()),
    ];
    for (index, variant) in variants.into_iter().enumerate() {
        assert_eq!(
            error_name(base().with_content(variant).read()),
            "Binding",
            "variant {index}"
        );
    }
}

// Pins refusal of the all-zero commit epoch, the absent identity, even when
// the repository receipt names it as its transition epoch.
#[test]
fn zero_commit_epoch_returns_binding_error() {
    let zero = EpochIdentity::from_content(ContentIdentity::from_digest([0; 32]));
    let mut value = bundle(
        candidate(),
        ArtifactFamily::CandidateClaim,
        None,
        false,
        "untrusted derived note",
    );
    assert!(value.read().is_ok());
    value.epoch = zero;
    assert_eq!(error_name(value.read()), "Binding");
    value.repository.transition_epoch_blake3 = hex(zero.content_identity());
    assert_eq!(error_name(value.read()), "Binding");
}

// Pins that the payload attachment names the decoded canonical manifest.
#[test]
fn wrong_payload_attachment_returns_binding_error() {
    let value = bundle(
        candidate(),
        ArtifactFamily::CandidateClaim,
        Some(identity(90)),
        false,
        "untrusted derived note",
    );
    assert_eq!(error_name(value.read()), "Binding");
}

// Pins that readback refuses a payload naming any reference the candidate
// does not derive, whatever its role.
#[test]
fn payload_reference_beyond_the_candidate_returns_binding_error() {
    let base = || {
        bundle(
            candidate(),
            ArtifactFamily::CandidateClaim,
            None,
            false,
            "untrusted derived note",
        )
    };
    let manifest = base().manifest_identity;
    for extra in [
        ArtifactReference::bind(
            ReferenceRole::Evidence,
            ArtifactFamily::Episode,
            identity(99),
        ),
        ArtifactReference::bind(
            ReferenceRole::Predecessor,
            ArtifactFamily::CandidateClaim,
            identity(98),
        ),
        ArtifactReference::bind(
            ReferenceRole::Policy,
            ArtifactFamily::SymbolicRule,
            identity(97),
        ),
    ] {
        let mut references = references(&candidate(), false);
        references.push(extra);
        let payload = neural_stream_memory_ir_contracts_core::contracts::admit_candidate_claim(
            PayloadDraft {
                schema_version: 1,
                content: DomainText::parse("fixture", "untrusted derived note")
                    .expect("fixture text"),
                inputs: Vec::new(),
                references,
                evidence_kind: None,
                attachment_identity: Some(manifest),
            },
        )
        .expect("candidate payload with an extra reference");
        let value = base().with_content(projected_bytes(&payload, identity(14)));
        assert_eq!(error_name(value.read()), "Binding");
    }
}

// Pins compiler references in readback independently from other reference kinds.
#[test]
fn missing_compiler_reference_returns_binding_error() {
    let value = bundle_without_reference(
        candidate(),
        CandidateReference::Compiler,
        "untrusted derived note",
    );
    assert_eq!(error_name(value.read()), "Binding");
}

// Pins policy references in readback independently from other reference kinds.
#[test]
fn missing_policy_reference_returns_binding_error() {
    let value = bundle_without_reference(
        candidate(),
        CandidateReference::Policy,
        "untrusted derived note",
    );
    assert_eq!(error_name(value.read()), "Binding");
}

// Pins test references in readback independently from other reference kinds.
#[test]
fn missing_test_reference_returns_binding_error() {
    let value = bundle_without_reference(
        candidate(),
        CandidateReference::Test,
        "untrusted derived note",
    );
    assert_eq!(error_name(value.read()), "Binding");
}

// Pins shell-side rehashing of stored generation input and output evidence.
#[test]
fn stale_generation_output_digest_returns_binding_error() {
    let mut candidate = generation_candidate(candidate());
    candidate
        .generation
        .as_mut()
        .expect("generation")
        .output_identity = identity(91);
    let value = bundle(
        candidate,
        ArtifactFamily::CandidateClaim,
        None,
        false,
        "model output",
    );
    assert_eq!(error_name(value.read()), "Binding");
}

// Pins that the payload text equals the exact recorded model output.
#[test]
fn changed_generation_output_text_returns_binding_error() {
    let candidate = generation_candidate(candidate());
    let value = bundle(
        candidate,
        ArtifactFamily::CandidateClaim,
        None,
        false,
        "different output",
    );
    assert_eq!(error_name(value.read()), "Binding");
}
