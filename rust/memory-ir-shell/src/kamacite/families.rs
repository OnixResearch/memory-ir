const PAYLOAD_SCHEMA: &str = "neural-stream.memory-payload.v1";
const PAYLOAD_ROOT: &str = "MemoryPayloadV1";
const RECEIPT_SCHEMA: &str = "neural-stream.memory-payload-receipt.v1";
const RECEIPT_ROOT: &str = "MemoryPayloadProjectionReceipt";

/// Canonical wire form of one content-bound reference.
#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct ReferenceWire {
    /// Reference role.
    pub role: String,
    /// Expected artifact family.
    pub expected_family: String,
    /// Expected canonical content identity.
    pub content_blake3: String,
}

/// Canonical transport projection of one admitted payload.
#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename = "MemoryPayloadV1")]
pub struct PayloadWire {
    /// Interchange schema.
    pub schema: String,
    /// Exact Kamacite nominal family identity.
    pub family_identity: super::model::NominalIdentity,
    /// Review label for the family.
    pub family: String,
    /// Family schema generation.
    pub schema_version: u16,
    /// Primary domain content.
    pub content: String,
    /// Bounded secondary values.
    pub inputs: Vec<String>,
    /// Typed content-bound references.
    pub references: Vec<ReferenceWire>,
    /// Evidence semantics when present.
    pub evidence_kind: Option<String>,
    /// Manifest or materialized-view identity when present.
    pub attachment_blake3: Option<String>,
}

/// Bounded projection receipt with explicit non-authority fields.
#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename = "MemoryPayloadProjectionReceipt")]
pub struct PayloadProjectionReceipt {
    /// Receipt schema.
    pub schema: String,
    /// Payload family.
    pub family: String,
    /// Payload schema generation.
    pub schema_version: u16,
    /// Reviewed compatibility policy identity.
    pub policy_blake3: String,
    /// Canonical packed Preserves identity.
    pub canonical_identity: super::model::NominalIdentity,
    /// True after in-memory canonical verification.
    pub canonical_projection_observed: bool,
    /// Always false for this adapter.
    pub protected_effect_executed: bool,
    /// Always false for this adapter.
    pub persistence_authorized: bool,
    /// Always false for this adapter.
    pub promotion_authorized: bool,
    /// Explicit receipt limits.
    pub non_claims: Vec<String>,
}

/// Canonical bytes, inspection bytes, and bounded receipt observations.
pub struct PayloadProjectionArtifacts {
    /// Canonical wire value.
    pub value: PayloadWire,
    /// Canonical packed Preserves bytes.
    pub canonical_preserves: Vec<u8>,
    /// Nominal identity of canonical bytes.
    pub canonical_identity: kamacite_core::CanonicalValueIdentity,
    /// Non-canonical JSON inspection bytes.
    pub inspection_json: Vec<u8>,
    /// Identity of exact inspection bytes.
    pub inspection_identity: kamacite_core::ProjectionIdentity,
    /// Bounded projection receipt.
    pub receipt: PayloadProjectionReceipt,
    /// Canonical packed receipt bytes.
    pub receipt_preserves: Vec<u8>,
    /// Nominal receipt identity.
    pub receipt_identity: kamacite_core::ReceiptIdentity,
}

/// Exact canonical bytes without the separate inspection and projection receipt.
pub(crate) struct CanonicalPayload {
    pub value: PayloadWire,
    pub canonical_preserves: Vec<u8>,
}

pub(crate) fn canonical_payload(
    payload: &neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
) -> Result<CanonicalPayload, super::error::Failure> {
    let value = wire_payload(payload);
    let encoded =
        kamacite_core::encode_typed_preserves(&value, payload_schema(), super::codec::limits())?;
    kamacite_core::verify_typed_preserves(
        &encoded.packed_bytes,
        kamacite_core::PreservesSyntax::Packed,
        &value,
        payload_schema(),
        super::codec::limits(),
    )?;
    Ok(CanonicalPayload {
        value,
        canonical_preserves: encoded.packed_bytes,
    })
}

/// Project one admitted payload through packed Preserves without host effects.
///
/// `policy_identity` is recorded in the receipt as the reviewed compatibility
/// policy. The all-zero absent identity names no policy and is refused.
pub fn project_payload(
    payload: &neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
    policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<PayloadProjectionArtifacts, super::error::Failure> {
    if policy_identity.digest_bytes() == [0; 32] {
        return Err(
            neural_stream_memory_ir_contracts_core::contracts::PayloadError::MissingIdentity.into(),
        );
    }
    let canonical = canonical_payload(payload)?;
    let canonical_identity =
        kamacite_core::CanonicalValueIdentity::compute(&canonical.canonical_preserves);
    assemble_projection(
        canonical.value,
        canonical.canonical_preserves,
        canonical_identity,
        policy_identity,
    )
}

/// Verify exact canonical bytes against one admitted payload.
///
/// The expected wire value is rebuilt from `payload` as [`project_payload`]
/// builds it, so a hand-built wire value cannot vouch for its own bytes.
/// The bytes must equal its canonical encoding. They are compared before
/// anything parses them, so another byte string that decodes to the same
/// value, or input that crashes the pinned decoder, is refused without
/// reaching the decoder.
pub fn verify_payload_projection(
    packed: &[u8],
    payload: &neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
) -> Result<(), super::error::Failure> {
    super::codec::require_canonical(packed, &canonical_payload(payload)?.canonical_preserves)
}

pub(crate) fn wire_payload(
    payload: &neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
) -> PayloadWire {
    let family = super::map::family_label(payload.family());
    debug_assert!(payload.schema_version() > 0);
    debug_assert!(!family.is_empty());
    let family_wire = kamacite_core::compute_identity(
        kamacite_core::IdentityDomain::DialectPayload,
        family.as_bytes(),
    );
    PayloadWire {
        schema: PAYLOAD_SCHEMA.to_string(),
        family_identity: super::codec::nominal_identity(family_wire),
        family: family.to_string(),
        schema_version: payload.schema_version(),
        content: payload.content().as_str().to_string(),
        inputs: payload
            .inputs()
            .iter()
            .map(|value| value.as_str().to_string())
            .collect(),
        references: payload.references().iter().map(wire_reference).collect(),
        evidence_kind: payload
            .evidence_kind()
            .map(super::map::evidence_kind_label)
            .map(str::to_string),
        attachment_blake3: payload
            .attachment_identity()
            .map(|identity| super::codec::digest_hex(identity.digest_bytes())),
    }
}

fn wire_reference(
    reference: &neural_stream_memory_ir_contracts_core::contracts::ArtifactReference,
) -> ReferenceWire {
    ReferenceWire {
        role: super::map::reference_role_label(reference.role()).to_string(),
        expected_family: super::map::family_label(reference.expected_family()).to_string(),
        content_blake3: super::codec::digest_hex(reference.content_identity().digest_bytes()),
    }
}

fn assemble_projection(
    value: PayloadWire,
    canonical_preserves: Vec<u8>,
    canonical_identity: kamacite_core::CanonicalValueIdentity,
    policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<PayloadProjectionArtifacts, super::error::Failure> {
    let inspection_json = serde_json::to_vec_pretty(&value)
        .map_err(|error| super::error::Failure::InspectionJson(error.to_string()))?;
    let inspection_identity = kamacite_core::ProjectionIdentity::compute(&inspection_json);
    let receipt = receipt_body(&value, &canonical_identity, policy_identity);
    let receipt_preserves = encode_receipt(&receipt)?;
    let receipt_identity = kamacite_core::ReceiptIdentity::compute(&receipt_preserves);
    Ok(PayloadProjectionArtifacts {
        value,
        canonical_preserves,
        canonical_identity,
        inspection_json,
        inspection_identity,
        receipt,
        receipt_preserves,
        receipt_identity,
    })
}

fn receipt_body(
    value: &PayloadWire,
    canonical_identity: &kamacite_core::CanonicalValueIdentity,
    policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> PayloadProjectionReceipt {
    PayloadProjectionReceipt {
        schema: RECEIPT_SCHEMA.to_string(),
        family: value.family.clone(),
        schema_version: value.schema_version,
        policy_blake3: super::codec::digest_hex(policy_identity.digest_bytes()),
        canonical_identity: super::codec::nominal_identity(canonical_identity.to_wire()),
        canonical_projection_observed: true,
        protected_effect_executed: false,
        persistence_authorized: false,
        promotion_authorized: false,
        non_claims: vec![
            "payload conformance does not prove truth or usefulness".to_string(),
            "projection does not authorize persistence or promotion".to_string(),
            "JSON inspection bytes are not canonical interchange".to_string(),
        ],
    }
}

fn encode_receipt(receipt: &PayloadProjectionReceipt) -> Result<Vec<u8>, super::error::Failure> {
    let encoded =
        kamacite_core::encode_typed_preserves(receipt, receipt_schema(), super::codec::limits())?;
    kamacite_core::verify_typed_preserves(
        &encoded.packed_bytes,
        kamacite_core::PreservesSyntax::Packed,
        receipt,
        receipt_schema(),
        super::codec::limits(),
    )?;
    Ok(encoded.packed_bytes)
}

pub(crate) const fn payload_schema() -> kamacite_core::PreservesSchema<'static> {
    kamacite_core::PreservesSchema {
        schema_version: PAYLOAD_SCHEMA,
        root_label: PAYLOAD_ROOT,
    }
}

const fn receipt_schema() -> kamacite_core::PreservesSchema<'static> {
    kamacite_core::PreservesSchema {
        schema_version: RECEIPT_SCHEMA,
        root_label: RECEIPT_ROOT,
    }
}
