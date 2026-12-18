/// Reviewed immutable Kamacite source used by this adapter.
pub const REVISION: &str = "39c2f8e88a2706f3eb7e5397a64795c41db9416d";
/// Stable adapter contract name.
pub const ADAPTER_ID: &str = "neural-stream.memory-ir-kamacite-adapter.v2";
/// Versioned typed Memory IR packed Preserves schema.
pub const PRESERVES_SCHEMA: &str = "neural-stream.memory-ir-artifact.v2";
/// Root record label checked by Kamacite.
pub const PRESERVES_ROOT_LABEL: &str = "MemoryIrV2Envelope";
/// Versioned adapter receipt schema.
pub const RECEIPT_SCHEMA: &str = "neural-stream.memory-ir-projection-receipt.v1";
/// Receipt root record label checked by Kamacite.
pub const RECEIPT_ROOT_LABEL: &str = "MemoryIrProjectionReceipt";

/// Stable wire projection of a Kamacite nominal identity.
///
/// Kamacite typed identities remain in the adapter API. This record preserves
/// the domain, algorithm, and digest without the reviewed newtype mismatch.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
#[serde(rename = "Identity")]
pub struct NominalIdentity {
    /// Kamacite identity domain.
    pub domain: String,
    /// Digest algorithm.
    pub algorithm: String,
    /// Lowercase digest text.
    pub hex: String,
}

/// Source facts observed by the shell before canonical projection.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct MemoryIrSourceEnvelope {
    /// Source-envelope contract version.
    pub schema: String,
    /// Kamacite nominal source identity.
    pub source_identity: NominalIdentity,
    /// Number of source bytes observed by the adapter.
    pub source_bytes: u64,
    /// Raw BLAKE3 digest matched against the core artifact.
    pub content_blake3: String,
}

/// Transport-neutral representation of one validated core artifact.
#[derive(Clone, Debug, serde::Deserialize, PartialEq, serde::Serialize)]
pub struct MemoryIrWireArtifact<P> {
    /// Core schema generation.
    pub schema_version: u16,
    /// Stable domain artifact identity.
    pub artifact_id: String,
    /// Domain artifact family.
    pub artifact_kind: String,
    /// Family-owned payload.
    pub payload: P,
    /// Epistemic modality, separate from publication state.
    pub modality: String,
    /// Authority owner identity.
    pub authority_owner: String,
    /// Authority scope.
    pub authority_scope: String,
    /// Confidence in integer parts per million.
    pub confidence_ppm: u32,
    /// Salience in integer parts per million.
    pub salience_ppm: u32,
    /// Inclusive valid-time start when known.
    pub valid_from: Option<i64>,
    /// Exclusive valid-time end when known.
    pub valid_until: Option<i64>,
    /// Caller-observed record time.
    pub recorded_at: i64,
    /// Sorted derivation references.
    pub derived_from: Vec<String>,
    /// Sorted support references.
    pub supports: Vec<String>,
    /// Sorted contradiction references.
    pub contradicts: Vec<String>,
    /// Sorted supersession references.
    pub supersedes: Vec<String>,
    /// Publication lifecycle status.
    pub status: String,
    /// Compiler contract identity.
    pub compiler_version: String,
    /// Policy contract identity.
    pub policy_version: String,
    /// Caller-verified raw content digest.
    pub content_blake3: String,
}

/// Canonical Kamacite source envelope and typed Memory IR value.
#[derive(Clone, Debug, serde::Deserialize, PartialEq, serde::Serialize)]
#[serde(rename = "MemoryIrV2Envelope")]
pub struct MemoryIrV2Envelope<P> {
    /// Versioned interchange schema.
    pub schema: String,
    /// Exact Kamacite codec identity.
    pub canonical_codec: String,
    /// Exact reviewed Kamacite source revision.
    pub kamacite_revision: String,
    /// Source byte identity observed by the shell.
    pub source: MemoryIrSourceEnvelope,
    /// Independently validated typed artifact.
    pub artifact: MemoryIrWireArtifact<P>,
    /// Explicit bounded non-claims.
    pub non_claims: Vec<String>,
}

/// Canonical adapter receipt created after encoding and verification.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
#[serde(rename = "MemoryIrProjectionReceipt")]
pub struct MemoryIrProjectionReceipt {
    /// Receipt schema.
    pub schema: String,
    /// Stable adapter contract name.
    pub adapter_id: String,
    /// Nominal adapter identity.
    pub adapter_identity: NominalIdentity,
    /// Exact reviewed Kamacite source revision.
    pub kamacite_revision: String,
    /// Exact canonical codec identity.
    pub canonical_codec: String,
    /// Nominal source identity.
    pub source_identity: NominalIdentity,
    /// Nominal canonical value identity.
    pub canonical_identity: NominalIdentity,
    /// Core schema generation observed by the adapter.
    pub memory_ir_schema_version: u16,
    /// True only after packed bytes were encoded and verified in memory.
    pub canonical_projection_observed: bool,
    /// This adapter never executes a protected host effect.
    pub protected_effect_executed: bool,
    /// This adapter never authorizes publication.
    pub publication_authorized: bool,
    /// Explicit bounded non-claims.
    pub non_claims: Vec<String>,
}

/// Non-canonical JSON view for review and compatibility.
#[derive(Clone, Debug, serde::Serialize)]
pub struct InspectionProjection<'a, P> {
    /// Projection schema.
    pub schema: &'static str,
    /// Explicit declaration that packed Preserves remains canonical.
    pub canonical_role: &'static str,
    /// Nominal identity of the canonical bytes.
    pub canonical_identity: NominalIdentity,
    /// Typed value shown for inspection.
    pub value: &'a MemoryIrV2Envelope<P>,
}

/// Canonical and inspection artifacts observed in memory.
#[derive(Clone, Debug)]
pub struct ProjectionArtifacts<P> {
    /// Typed envelope supplied to Kamacite.
    pub envelope: MemoryIrV2Envelope<P>,
    /// Canonical packed Preserves bytes.
    pub canonical_preserves: Vec<u8>,
    /// Nominal source identity retained as a typed Kamacite value.
    pub source_identity: kamacite_core::SourceIdentity,
    /// Nominal adapter identity retained as a typed Kamacite value.
    pub adapter_identity: kamacite_core::AdapterIdentity,
    /// Nominal identity of canonical bytes.
    pub canonical_identity: kamacite_core::CanonicalValueIdentity,
    /// Deterministic packed Preserves receipt bytes.
    pub receipt_preserves: Vec<u8>,
    /// Nominal identity of receipt bytes.
    pub receipt_identity: kamacite_core::ReceiptIdentity,
    /// Receipt body encoded above.
    pub receipt: MemoryIrProjectionReceipt,
    /// Non-canonical JSON inspection bytes.
    pub inspection_json: Vec<u8>,
    /// Nominal identity of the exact inspection bytes.
    pub inspection_identity: kamacite_core::ProjectionIdentity,
}

/// Alias that states that the result is a shell observation, not authority.
pub type ArtifactProjection<P> = ProjectionArtifacts<P>;
