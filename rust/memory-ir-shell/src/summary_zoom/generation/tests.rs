use super::*;

type Identity = neural_stream_memory_ir_contracts_core::ContentIdentity;
type Epoch = neural_stream_memory_ir_store_core::store::EpochIdentity;
type Candidate = neural_stream_memory_ir_core::summary_zoom::Candidate;
type Record = neural_stream_memory_ir_core::summary_zoom::generation::Record;
type Template = neural_stream_memory_ir_core::summary_zoom::generation::Template;

fn id(byte: u8) -> Identity {
    Identity::from_digest([byte; 32])
}

fn epoch(byte: u8) -> Epoch {
    Epoch::from_content(id(byte))
}

fn candidate() -> Candidate {
    Candidate {
        epoch: epoch(2),
        content: id(3),
        manifest: id(4),
        children: vec![id(5)],
        leaves: vec![neural_stream_memory_ir_core::summary_zoom::RawLeaf {
            child: id(5),
            source: id(6),
            start_bytes: 0,
            end_bytes: 1,
            chronology: 10,
        }],
        from: 10,
        until: 10,
        compiler_version: id(7),
        compiler_config: id(8),
        policy: id(9),
        authority: id(10),
        tests: vec![id(11)],
        known_loss: "known loss".to_owned(),
        uncertainty: "uncertainty remains".to_owned(),
        generation: None,
    }
}

fn template() -> Template {
    Template {
        framing: neural_stream_memory_ir_core::summary_zoom::generation::Framing::LengthPrefixed,
        prefix: b"P".to_vec(),
        separator: Vec::new(),
        suffix: b"S".to_vec(),
    }
}

fn record(candidate: &Candidate) -> Record {
    let template = template();
    let template_bytes = super::super::lineage::codec::generation::template_bytes(&template)
        .expect("template encodes");
    let template_identity = super::super::lineage::codec::digest(&template_bytes);
    let input_manifest_bytes = super::super::lineage::codec::generation::input_manifest(
        candidate,
        template_identity,
        &[],
        &[],
        &[],
    )
    .expect("input manifest encodes");
    let rendered_input = b"rendered input".to_vec();
    let output = b"derived output".to_vec();
    Record {
        repository_parent: epoch(2),
        input_manifest: super::super::lineage::codec::digest(&input_manifest_bytes),
        input_manifest_bytes,
        input_children: Vec::new(),
        raw_order: Vec::new(),
        raw_artifacts: Vec::new(),
        template_identity,
        template,
        input_identity: super::super::lineage::codec::digest(&rendered_input),
        rendered_input,
        model_revision: id(12),
        decoding: neural_stream_memory_ir_core::summary_zoom::generation::Decoding {
            max_output_tokens: 1,
            temperature_ppm: 0,
            top_p_ppm: 0,
            top_k: 0,
            seed: 1,
        },
        output_identity: super::super::lineage::codec::digest(&output),
        output,
    }
}

fn invocation(template: Template) -> Invocation {
    Invocation {
        template,
        model_revision: id(12),
        decoding: neural_stream_memory_ir_core::summary_zoom::generation::Decoding {
            max_output_tokens: 1,
            temperature_ppm: 0,
            top_p_ppm: 0,
            top_k: 0,
            seed: 1,
        },
    }
}

fn assert_binding(result: Result<(), super::super::lineage::Error>) {
    assert_eq!(format!("{result:?}"), "Err(Binding)");
}

fn assert_ok(result: Result<(), super::super::lineage::Error>) {
    assert_eq!(format!("{result:?}"), "Ok(())");
}

// Pins structural generation-record validation before any digest comparison.
#[test]
fn verify_record_rejects_an_absent_repository_parent() {
    let candidate = candidate();
    let mut record = record(&candidate);
    record.repository_parent = epoch(0);
    assert_binding(super::verify_record(&candidate, &record));
}

// Pins the three independent canonical input bindings.
#[test]
fn verify_record_rejects_template_identity_and_manifest_drift() {
    let candidate = candidate();
    let mut template_drift = record(&candidate);
    template_drift.template.prefix.push(b'x');
    assert_binding(super::verify_record(&candidate, &template_drift));

    let mut manifest_digest_drift = record(&candidate);
    manifest_digest_drift.input_manifest = id(13);
    assert_binding(super::verify_record(&candidate, &manifest_digest_drift));

    let original = candidate.clone();
    let mut changed_candidate = candidate;
    changed_candidate.epoch = epoch(14);
    assert_binding(super::verify_record(&changed_candidate, &record(&original)));
}

// Pins structural rejection before an oversized template reaches serialization.
#[test]
fn verify_record_rejects_oversized_template_before_serialization() {
    let candidate = candidate();
    let mut record = record(&candidate);
    record.template.prefix =
        vec![b't'; neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES + 1];
    assert_binding(super::verify_record(&candidate, &record));
}

// Pins both independently checked byte digests in the recorded model exchange.
#[test]
fn verify_record_rejects_rendered_input_and_output_digest_drift() {
    let candidate = candidate();
    let mut rendered_drift = record(&candidate);
    rendered_drift.rendered_input.push(b'x');
    assert_binding(super::verify_record(&candidate, &rendered_drift));

    let mut output_drift = record(&candidate);
    output_drift.output.push(b'x');
    assert_binding(super::verify_record(&candidate, &output_drift));
}

// Pins replay equality against freshly rendered source bytes.
#[test]
fn verify_rendered_rejects_changed_child_bytes() {
    let mut record = record(&candidate());
    record.rendered_input = b"different prompt".to_vec();
    assert_binding(super::verify_rendered(&record, &[b"child".to_vec()]));
}

// Pins the fresh bound-child replay equality after all child bindings pass.
#[test]
fn verify_bound_rendered_rejects_changed_replay_bytes() {
    let (candidate, record, source, node, parent_artifact, records, spans) = bound_replay_fixture();
    let context = BoundContext {
        node: &node,
        source: &source,
        parent_artifact: &parent_artifact,
    };
    let observed = BoundSourceSpans {
        records: &records,
        spans: &spans,
    };
    assert_binding(super::verify_bound_rendered(
        &mut ReplayHost,
        context,
        &candidate,
        &record,
        observed,
    ));
}

// Pins absent-generation, zero-parent, and zero-model-identity rejection.
#[test]
fn validate_invocation_rejects_generation_and_zero_identities() {
    let candidate = candidate();
    let valid_invocation = invocation(template());
    assert_binding(super::validate_invocation(
        &Candidate {
            generation: Some(record(&candidate)),
            ..candidate.clone()
        },
        &valid_invocation,
        epoch(2),
    ));
    assert_binding(super::validate_invocation(
        &candidate,
        &valid_invocation,
        epoch(0),
    ));
    assert_binding(super::validate_invocation(
        &candidate,
        &Invocation {
            model_revision: id(0),
            ..invocation(template())
        },
        epoch(2),
    ));
}

// Pins each zero or out-of-range decoding refusal independently.
#[test]
fn validate_invocation_rejects_invalid_decoding_settings() {
    let candidate = candidate();
    let base = invocation(template());
    for decoding in [
        neural_stream_memory_ir_core::summary_zoom::generation::Decoding {
            max_output_tokens: 0,
            ..base.decoding
        },
        neural_stream_memory_ir_core::summary_zoom::generation::Decoding {
            temperature_ppm: 1_000_001,
            ..base.decoding
        },
        neural_stream_memory_ir_core::summary_zoom::generation::Decoding {
            top_p_ppm: 1_000_001,
            ..base.decoding
        },
        neural_stream_memory_ir_core::summary_zoom::generation::Decoding {
            top_k: 4097,
            ..base.decoding
        },
    ] {
        assert_binding(super::validate_invocation(
            &candidate,
            &Invocation {
                decoding,
                ..invocation(template())
            },
            epoch(2),
        ));
    }
}

// Pins the documented inclusive maximum values for bounded decoder settings.
#[test]
fn validate_invocation_accepts_decoder_maxima() {
    let candidate = candidate();
    let mut invocation = invocation(template());
    invocation.decoding.temperature_ppm = 1_000_000;
    invocation.decoding.top_p_ppm = 1_000_000;
    invocation.decoding.top_k = 4096;
    assert_ok(super::validate_invocation(
        &candidate,
        &invocation,
        epoch(2),
    ));
}

// Pins exact literal-size arithmetic and the inclusive template byte ceiling.
#[test]
fn validate_invocation_checks_literal_sum_and_accepts_exact_limit() {
    let candidate = candidate();
    let mut first_sum = invocation(template());
    first_sum.template.prefix =
        vec![b'p'; neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES];
    first_sum.template.separator = vec![b's'];
    assert_binding(super::validate_invocation(&candidate, &first_sum, epoch(2)));

    let mut second_sum = invocation(template());
    second_sum.template.prefix =
        vec![b'p'; neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES / 2];
    second_sum.template.suffix =
        vec![b's'; neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES / 2 + 1];
    assert_binding(super::validate_invocation(
        &candidate,
        &second_sum,
        epoch(2),
    ));

    let mut exact = invocation(template());
    exact.template.prefix =
        vec![b'p'; neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES];
    exact.template.suffix.clear();
    assert_ok(super::validate_invocation(&candidate, &exact, epoch(2)));
}

// Pins a nonzero identity whose first digest byte is zero.
#[test]
fn validate_invocation_scans_past_leading_zero_digest_bytes() {
    let candidate = candidate();
    let leading_zero = Identity::from_digest({
        let mut bytes = [1; 32];
        bytes[0] = 0;
        bytes
    });
    let parent = Epoch::from_content(leading_zero);
    let invocation = invocation(template());
    assert!(super::validate_invocation(&candidate, &invocation, parent).is_ok());
}

fn bound_replay_fixture() -> (
    Candidate,
    Record,
    super::super::lineage::SourceSelection,
    super::super::lineage::SourceSelection,
    neural_stream_memory_ir_contracts_core::ArtifactId,
    [neural_stream_memory_ir_query_core::query::Record; 2],
    [Vec<u8>; 2],
) {
    let identities = [id(20), id(21)];
    let artifacts = ["source-a", "source-b"];
    let valid_minutes = [10, 20];
    let candidate = Candidate {
        epoch: epoch(2),
        content: id(3),
        manifest: id(4),
        children: identities.to_vec(),
        leaves: identities
            .iter()
            .zip(valid_minutes)
            .map(
                |(identity, minute)| neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                    child: *identity,
                    source: *identity,
                    start_bytes: 0,
                    end_bytes: 1,
                    chronology: minute,
                },
            )
            .collect(),
        from: 10,
        until: 20,
        compiler_version: id(7),
        compiler_config: id(8),
        policy: id(9),
        authority: id(10),
        tests: vec![id(11)],
        known_loss: "known loss".to_owned(),
        uncertainty: "uncertainty remains".to_owned(),
        generation: None,
    };
    let bound_template = Template {
        framing: neural_stream_memory_ir_core::summary_zoom::generation::Framing::Verbatim,
        prefix: b"P".to_vec(),
        separator: b"\n".to_vec(),
        suffix: b"S".to_vec(),
    };
    let record = Record {
        repository_parent: epoch(1),
        input_manifest: id(22),
        input_manifest_bytes: b"manifest".to_vec(),
        input_children: artifacts
            .iter()
            .enumerate()
            .map(|(index, artifact)| {
                neural_stream_memory_ir_core::summary_zoom::generation::InputChild::Raw {
                    artifact: (*artifact).to_owned(),
                    leaf: index as u16,
                    recorded_minute: valid_minutes[index],
                    valid_minute: valid_minutes[index],
                }
            })
            .collect(),
        raw_order: vec![0, 1],
        raw_artifacts: artifacts.iter().map(|name| (*name).to_owned()).collect(),
        template_identity: id(23),
        template: bound_template,
        input_identity: id(24),
        rendered_input: b"different replay".to_vec(),
        model_revision: id(25),
        decoding: invocation(template()).decoding,
        output_identity: id(26),
        output: b"output".to_vec(),
    };
    let source_request = query_request(epoch(2));
    let node_request = query_request(epoch(3));
    let source = super::super::lineage::SourceSelection {
        request: source_request,
        policy: query_policy(),
    };
    let node = super::super::lineage::SourceSelection {
        request: node_request,
        policy: query_policy(),
    };
    let parent_artifact = neural_stream_memory_ir_contracts_core::ArtifactId::parse("summary-node")
        .expect("artifact identity");
    let records = [
        query_record(artifacts[0], identities[0], valid_minutes[0]),
        query_record(artifacts[1], identities[1], valid_minutes[1]),
    ];
    let spans = [b"alpha".to_vec(), b"beta".to_vec()];
    (
        candidate,
        record,
        source,
        node,
        parent_artifact,
        records,
        spans,
    )
}

fn query_request(epoch: Epoch) -> neural_stream_memory_ir_query_core::query::Request {
    let scope = neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("scope", "x")
        .expect("scope");
    neural_stream_memory_ir_query_core::query::Request {
        repository_identity: id(30),
        epoch,
        principal_identity: id(31),
        authority: neural_stream_memory_ir_query_core::query::AuthorityFacts {
            decision_identity: id(32),
            principal_identity: id(31),
            can_read: true,
            allowed_scopes: vec![scope.clone()],
            sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
            allowed_fields: Vec::new(),
            observed_at: 100,
            valid_until: 200,
        },
        filters: neural_stream_memory_ir_query_core::query::Filters {
            identity: id(33),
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
            total_items: 1,
        },
        policy_identity: id(34),
        continuation: None,
        current_time: Some(110),
    }
}

fn query_policy() -> neural_stream_memory_ir_query_core::query::Policy {
    neural_stream_memory_ir_query_core::query::Policy {
        identity: id(34),
        ordering_identity: id(35),
        max_families: 1,
        max_statuses: 1,
        max_fields: 4,
        max_authority_scopes: 1,
        max_page_items: 1,
        max_total_items: 1,
        max_scan_items: 2,
    }
}

fn query_record(
    artifact: &str,
    content: Identity,
    valid_minute: i64,
) -> neural_stream_memory_ir_query_core::query::Record {
    neural_stream_memory_ir_query_core::query::Record {
        artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(artifact)
            .expect("artifact identity"),
        content_identity: content,
        family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
        scope: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("scope", "x")
            .expect("scope"),
        valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
            from: Some(valid_minute),
            until: Some(100),
        },
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
        sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
        available_fields: Vec::new(),
    }
}

struct ReplayHost;

impl crate::summary_zoom::admission::AdmissionPort for ReplayHost {
    fn epoch_record_time(&mut self, _epoch: Epoch) -> Result<i64, super::super::lineage::Error> {
        Ok(100)
    }

    fn policy_identity(
        &mut self,
        _target: crate::summary_zoom::admission::Target<'_>,
        _snapshot: crate::summary_zoom::admission::Snapshot,
        _principal: Identity,
    ) -> Result<Identity, super::super::lineage::Error> {
        Err(super::super::lineage::Error::Unavailable)
    }

    fn observe(
        &mut self,
        target: crate::summary_zoom::admission::Target<'_>,
        _snapshot: crate::summary_zoom::admission::Snapshot,
        principal: Identity,
    ) -> Result<
        neural_stream_memory_ir_core::summary_zoom::admission::Facts,
        super::super::lineage::Error,
    > {
        let valid_minute = if target.artifact.as_str() == "source-a" {
            10
        } else {
            20
        };
        Ok(
            neural_stream_memory_ir_core::summary_zoom::admission::Facts {
                content: target.content,
                principal,
                authority: id(32),
                policy: id(34),
                observed_at: 100,
                authority_until: 200,
                authorized: true,
                sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
                scopes: Vec::new(),
                derive_use:
                    neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
                derive_purpose:
                    neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
                expose_use:
                    neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
                expose_purpose:
                    neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
                retention:
                    neural_stream_memory_ir_core::summary_zoom::admission::Retention::Retained,
                valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
                    from: Some(valid_minute),
                    until: Some(100),
                },
                recorded_at: valid_minute,
                record_until: None,
                status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
                dependencies_valid: true,
                conflict: neural_stream_memory_ir_core::summary_zoom::admission::Conflict::None,
            },
        )
    }

    fn record_audit(
        &mut self,
        _decision: &neural_stream_memory_ir_core::summary_zoom::admission::Decision,
    ) -> Result<(), super::super::lineage::Error> {
        Err(super::super::lineage::Error::Unavailable)
    }
}

impl crate::summary_zoom::invalidation::GraphPort for ReplayHost {
    fn read_graph(
        &mut self,
        _plan: &neural_stream_memory_ir_query_core::query::Plan,
    ) -> Result<
        neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot,
        super::super::lineage::Error,
    > {
        Err(super::super::lineage::Error::Unavailable)
    }
}

impl crate::summary_zoom::lineage::SourcePort for ReplayHost {
    fn read_source<'a>(
        &'a mut self,
        _plan: &neural_stream_memory_ir_query_core::query::Plan,
        _record: &neural_stream_memory_ir_query_core::query::Record,
        _max_bytes: u32,
    ) -> Result<crate::summary_zoom::lineage::SourceObservation<'a>, super::super::lineage::Error>
    {
        Err(super::super::lineage::Error::Unavailable)
    }
}

impl crate::summary_zoom::lineage::ContentPort for ReplayHost {
    fn read_content<'a>(
        &'a mut self,
        _plan: &neural_stream_memory_ir_query_core::query::Plan,
        _record: &neural_stream_memory_ir_query_core::query::Record,
    ) -> Result<crate::summary_zoom::lineage::ContentObservation<'a>, super::super::lineage::Error>
    {
        Err(super::super::lineage::Error::Unavailable)
    }
}

impl crate::query::RepositoryPort for ReplayHost {
    fn authoritative_scan(
        &mut self,
        _plan: &neural_stream_memory_ir_query_core::query::Plan,
    ) -> Result<crate::query::ScanObservation, crate::query::OperationFailure> {
        panic!("bound renderer does not scan repository")
    }

    fn accelerated_scan(
        &mut self,
        _plan: &neural_stream_memory_ir_query_core::query::Plan,
        _kind: neural_stream_memory_ir_query_core::query::Kind,
    ) -> Result<Option<crate::query::ScanObservation>, crate::query::OperationFailure> {
        panic!("bound renderer does not use an accelerator")
    }
}

impl crate::query::ReceiptPort for ReplayHost {
    fn record(
        &mut self,
        _receipt: &crate::query::Receipt,
    ) -> Result<(), crate::query::OperationFailure> {
        panic!("bound renderer does not record query receipts")
    }
}
