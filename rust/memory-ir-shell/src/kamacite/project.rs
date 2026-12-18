/// Encode one validated artifact through the pinned Kamacite codec.
///
/// The caller supplies exact source bytes. This function validates the typed
/// artifact and emits no file or protected host effect.
pub fn encode_artifact<P>(
    artifact: &neural_stream_memory_ir_contracts_core::MemoryArtifact<P>,
    source_bytes: &[u8],
) -> Result<super::model::ProjectionArtifacts<P>, super::error::Failure>
where
    P: Clone + serde::de::DeserializeOwned + PartialEq + serde::Serialize,
{
    artifact.validate()?;
    let (envelope, observed) = collect_observations(artifact, source_bytes)?;
    Ok(assemble(envelope, observed))
}

/// Verify packed Preserves bytes against one artifact and its exact source.
///
/// The artifact is validated and the expected envelope is rebuilt from it
/// and `source_bytes` as [`encode_artifact`] builds it, so a hand-built
/// envelope cannot vouch for its own bytes. The bytes must equal its
/// canonical encoding. They are compared before anything parses them, so
/// another byte string that decodes to the same value, or input that
/// crashes the pinned decoder, is refused without reaching the decoder.
pub fn verify_projection<P>(
    packed: &[u8],
    artifact: &neural_stream_memory_ir_contracts_core::MemoryArtifact<P>,
    source_bytes: &[u8],
) -> Result<(), super::error::Failure>
where
    P: Clone + serde::de::DeserializeOwned + PartialEq + serde::Serialize,
{
    artifact.validate()?;
    let source = observe_source(artifact, source_bytes)?;
    let envelope = build_envelope(artifact, &source);
    let canonical = canonical_artifact(&envelope, super::codec::projection_schema())?;
    super::codec::require_canonical(packed, &canonical.packed_bytes)
}

fn collect_observations<P>(
    artifact: &neural_stream_memory_ir_contracts_core::MemoryArtifact<P>,
    source_bytes: &[u8],
) -> Result<(super::model::MemoryIrV2Envelope<P>, CollectedObservations), super::error::Failure>
where
    P: Clone + serde::de::DeserializeOwned + PartialEq + serde::Serialize,
{
    let source = observe_source(artifact, source_bytes)?;
    let envelope = build_envelope(artifact, &source);
    let canonical = encode_value(&envelope, super::codec::projection_schema())?;
    let adapter_identity =
        kamacite_core::AdapterIdentity::compute(super::codec::ADAPTER_DESCRIPTOR);
    let receipt = build_receipt(artifact, &source, &canonical, &adapter_identity)?;
    let inspection = inspection(&envelope, &canonical.identity)?;
    Ok((
        envelope,
        CollectedObservations {
            source,
            canonical,
            adapter_identity,
            receipt,
            inspection,
        },
    ))
}

fn observe_source<P>(
    artifact: &neural_stream_memory_ir_contracts_core::MemoryArtifact<P>,
    source_bytes: &[u8],
) -> Result<SourceObservation, super::error::Failure> {
    let expected = artifact.content_identity.digest_bytes();
    let observed = *blake3::hash(source_bytes).as_bytes();
    if expected != observed {
        return Err(super::error::Failure::SourceIdentityMismatch {
            expected: super::codec::digest_hex(expected),
            observed: super::codec::digest_hex(observed),
        });
    }
    let byte_count = u64::try_from(source_bytes.len())
        .map_err(|_| super::error::Failure::SourceLengthUnsupported)?;
    Ok(source_observation(source_bytes, byte_count, expected))
}

fn source_observation(source_bytes: &[u8], byte_count: u64, digest: [u8; 32]) -> SourceObservation {
    let identity = kamacite_core::SourceIdentity::compute(source_bytes);
    let envelope = super::model::MemoryIrSourceEnvelope {
        schema: "neural-stream.memory-ir-source-envelope.v1".to_string(),
        source_identity: super::codec::nominal_identity(identity.to_wire()),
        source_bytes: byte_count,
        content_blake3: super::codec::digest_hex(digest),
    };
    SourceObservation { identity, envelope }
}

fn build_envelope<P: Clone>(
    artifact: &neural_stream_memory_ir_contracts_core::MemoryArtifact<P>,
    source: &SourceObservation,
) -> super::model::MemoryIrV2Envelope<P> {
    super::model::MemoryIrV2Envelope {
        schema: super::model::PRESERVES_SCHEMA.to_string(),
        canonical_codec: kamacite_core::PRESERVES_CANONICAL_CODEC.to_string(),
        kamacite_revision: super::model::REVISION.to_string(),
        source: source.envelope.clone(),
        artifact: super::map::wire_artifact(artifact),
        non_claims: super::codec::non_claims(),
    }
}

fn encode_value<T>(
    value: &T,
    schema: kamacite_core::PreservesSchema<'static>,
) -> Result<CanonicalObservation, super::error::Failure>
where
    T: serde::de::DeserializeOwned + PartialEq + serde::Serialize,
{
    let artifact = canonical_artifact(value, schema)?;
    let identity = kamacite_core::CanonicalValueIdentity::compute(&artifact.packed_bytes);
    Ok(CanonicalObservation { artifact, identity })
}

/// Encode one typed value and check that the bytes decode back to it.
fn canonical_artifact<T>(
    value: &T,
    schema: kamacite_core::PreservesSchema<'static>,
) -> Result<kamacite_core::CanonicalPreservesArtifact, super::error::Failure>
where
    T: serde::de::DeserializeOwned + PartialEq + serde::Serialize,
{
    let artifact = kamacite_core::encode_typed_preserves(value, schema, super::codec::limits())?;
    kamacite_core::verify_typed_preserves(
        &artifact.packed_bytes,
        kamacite_core::PreservesSyntax::Packed,
        value,
        schema,
        super::codec::limits(),
    )?;
    Ok(artifact)
}

fn build_receipt<P>(
    artifact: &neural_stream_memory_ir_contracts_core::MemoryArtifact<P>,
    source: &SourceObservation,
    canonical: &CanonicalObservation,
    adapter_identity: &kamacite_core::AdapterIdentity,
) -> Result<ReceiptObservation, super::error::Failure> {
    let receipt = receipt_body(artifact, source, canonical, adapter_identity);
    let encoded = encode_receipt(&receipt)?;
    Ok(ReceiptObservation {
        receipt,
        identity: kamacite_core::ReceiptIdentity::compute(&encoded),
        packed: encoded,
    })
}

fn receipt_body<P>(
    artifact: &neural_stream_memory_ir_contracts_core::MemoryArtifact<P>,
    source: &SourceObservation,
    canonical: &CanonicalObservation,
    adapter_identity: &kamacite_core::AdapterIdentity,
) -> super::model::MemoryIrProjectionReceipt {
    super::model::MemoryIrProjectionReceipt {
        schema: super::model::RECEIPT_SCHEMA.to_string(),
        adapter_id: super::model::ADAPTER_ID.to_string(),
        adapter_identity: super::codec::nominal_identity(adapter_identity.to_wire()),
        kamacite_revision: super::model::REVISION.to_string(),
        canonical_codec: kamacite_core::PRESERVES_CANONICAL_CODEC.to_string(),
        source_identity: super::codec::nominal_identity(source.identity.to_wire()),
        canonical_identity: super::codec::nominal_identity(canonical.identity.to_wire()),
        memory_ir_schema_version: artifact.schema_version,
        canonical_projection_observed: true,
        protected_effect_executed: false,
        publication_authorized: false,
        non_claims: super::codec::non_claims(),
    }
}

fn encode_receipt(
    receipt: &super::model::MemoryIrProjectionReceipt,
) -> Result<Vec<u8>, super::error::Failure> {
    let artifact = kamacite_core::encode_typed_preserves(
        receipt,
        super::codec::receipt_schema(),
        super::codec::limits(),
    )?;
    kamacite_core::verify_typed_preserves(
        &artifact.packed_bytes,
        kamacite_core::PreservesSyntax::Packed,
        receipt,
        super::codec::receipt_schema(),
        super::codec::limits(),
    )?;
    Ok(artifact.packed_bytes)
}

fn inspection<P: serde::Serialize>(
    envelope: &super::model::MemoryIrV2Envelope<P>,
    identity: &kamacite_core::CanonicalValueIdentity,
) -> Result<InspectionObservation, super::error::Failure> {
    let projection = super::model::InspectionProjection {
        schema: "neural-stream.memory-ir-inspection.v2",
        canonical_role: "packed-preserves",
        canonical_identity: super::codec::nominal_identity(identity.to_wire()),
        value: envelope,
    };
    let bytes = serde_json::to_vec_pretty(&projection)
        .map_err(|error| super::error::Failure::InspectionJson(error.to_string()))?;
    Ok(InspectionObservation {
        identity: kamacite_core::ProjectionIdentity::compute(&bytes),
        bytes,
    })
}

fn assemble<P>(
    envelope: super::model::MemoryIrV2Envelope<P>,
    observed: CollectedObservations,
) -> super::model::ProjectionArtifacts<P> {
    super::model::ProjectionArtifacts {
        envelope,
        canonical_preserves: observed.canonical.artifact.packed_bytes,
        source_identity: observed.source.identity,
        adapter_identity: observed.adapter_identity,
        canonical_identity: observed.canonical.identity,
        receipt_preserves: observed.receipt.packed,
        receipt_identity: observed.receipt.identity,
        receipt: observed.receipt.receipt,
        inspection_json: observed.inspection.bytes,
        inspection_identity: observed.inspection.identity,
    }
}

struct CollectedObservations {
    source: SourceObservation,
    canonical: CanonicalObservation,
    adapter_identity: kamacite_core::AdapterIdentity,
    receipt: ReceiptObservation,
    inspection: InspectionObservation,
}

struct SourceObservation {
    identity: kamacite_core::SourceIdentity,
    envelope: super::model::MemoryIrSourceEnvelope,
}

struct CanonicalObservation {
    artifact: kamacite_core::CanonicalPreservesArtifact,
    identity: kamacite_core::CanonicalValueIdentity,
}

struct ReceiptObservation {
    receipt: super::model::MemoryIrProjectionReceipt,
    packed: Vec<u8>,
    identity: kamacite_core::ReceiptIdentity,
}

struct InspectionObservation {
    bytes: Vec<u8>,
    identity: kamacite_core::ProjectionIdentity,
}
