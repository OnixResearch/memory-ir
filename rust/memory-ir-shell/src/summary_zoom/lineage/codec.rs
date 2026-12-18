//! Reviewed Kamacite packed Preserves form for the ordered raw-span manifest.

use serde::Serializer;
use serde::ser::SerializeSeq;

pub(crate) mod generation;
mod legacy;

const SCHEMA: &str = "neural-stream.summary-lineage.v1";
const ROOT: &str = "SummaryLineageV1";

/// Half-open byte offsets in the immutable full source.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ByteRange {
    /// Inclusive start of the span.
    pub start_bytes: u64,
    /// Exclusive end of the span.
    pub end_bytes: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
struct LeafWire {
    child: [u8; 32],
    source: [u8; 32],
    start_bytes: u64,
    end_bytes: u64,
    chronology: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename = "SummaryLineageV1")]
struct ManifestWire {
    schema: String,
    epoch: [u8; 32],
    children: Vec<[u8; 32]>,
    leaves: Vec<LeafWire>,
    from: i64,
    until: i64,
    compiler_version: [u8; 32],
    compiler_config: [u8; 32],
    policy: [u8; 32],
    authority: [u8; 32],
    tests: Vec<[u8; 32]>,
    known_loss: String,
    uncertainty: String,
    generation: Option<generation::Wire>,
}

#[derive(serde::Serialize)]
#[serde(rename = "SummaryLineageV1")]
struct ManifestRef<'a> {
    schema: &'static str,
    epoch: [u8; 32],
    children: IdentitySeq<'a>,
    leaves: LeafSeq<'a>,
    from: i64,
    until: i64,
    compiler_version: [u8; 32],
    compiler_config: [u8; 32],
    policy: [u8; 32],
    authority: [u8; 32],
    tests: IdentitySeq<'a>,
    known_loss: &'a str,
    uncertainty: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    generation: Option<generation::Ref<'a>>,
}

struct IdentitySeq<'a>(&'a [neural_stream_memory_ir_contracts_core::ContentIdentity]);

impl serde::Serialize for IdentitySeq<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for identity in self.0 {
            seq.serialize_element(&identity.digest_bytes())?;
        }
        seq.end()
    }
}

struct LeafSeq<'a>(&'a [neural_stream_memory_ir_core::summary_zoom::RawLeaf]);

impl serde::Serialize for LeafSeq<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for leaf in self.0 {
            seq.serialize_element(&LeafWire {
                child: leaf.child.digest_bytes(),
                source: leaf.source.digest_bytes(),
                start_bytes: leaf.start_bytes,
                end_bytes: leaf.end_bytes,
                chronology: leaf.chronology,
            })?;
        }
        seq.end()
    }
}

impl<'a> ManifestRef<'a> {
    fn from_candidate(value: &'a neural_stream_memory_ir_core::summary_zoom::Candidate) -> Self {
        Self {
            schema: SCHEMA,
            epoch: value.epoch.content_identity().digest_bytes(),
            children: IdentitySeq(&value.children),
            leaves: LeafSeq(&value.leaves),
            from: value.from,
            until: value.until,
            compiler_version: value.compiler_version.digest_bytes(),
            compiler_config: value.compiler_config.digest_bytes(),
            policy: value.policy.digest_bytes(),
            authority: value.authority.digest_bytes(),
            tests: IdentitySeq(&value.tests),
            known_loss: &value.known_loss,
            uncertainty: &value.uncertainty,
            generation: value.generation.as_ref().map(generation::Ref::from),
        }
    }
}

impl ManifestWire {
    fn candidate(
        self,
        content: neural_stream_memory_ir_contracts_core::ContentIdentity,
        manifest: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<neural_stream_memory_ir_core::summary_zoom::Candidate, super::model::Error> {
        Ok(neural_stream_memory_ir_core::summary_zoom::Candidate {
            epoch: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
                neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(self.epoch),
            ),
            content,
            manifest,
            children: self
                .children
                .into_iter()
                .map(neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest)
                .collect(),
            leaves: self
                .leaves
                .into_iter()
                .map(|leaf| neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                    child: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                        leaf.child,
                    ),
                    source: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                        leaf.source,
                    ),
                    start_bytes: leaf.start_bytes,
                    end_bytes: leaf.end_bytes,
                    chronology: leaf.chronology,
                })
                .collect(),
            from: self.from,
            until: self.until,
            compiler_version: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                self.compiler_version,
            ),
            compiler_config: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                self.compiler_config,
            ),
            policy: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                self.policy,
            ),
            authority: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                self.authority,
            ),
            tests: self
                .tests
                .into_iter()
                .map(neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest)
                .collect(),
            known_loss: self.known_loss,
            uncertainty: self.uncertainty,
            generation: self.generation.map(TryInto::try_into).transpose()?,
        })
    }
}

const fn schema() -> kamacite_core::PreservesSchema<'static> {
    kamacite_core::PreservesSchema {
        schema_version: SCHEMA,
        root_label: ROOT,
    }
}

/// Codec limits for the lineage manifest. A generation record carries its
/// input manifest, template, rendered input and output as byte sequences, one
/// Preserves item per byte, and `validate_structure` admits each of them up to
/// `generation::MAX_BYTES` bytes; the shared limits allow 4,096 items in one
/// collection, which every eight-leaf root's input manifest outgrows. So the
/// collection limit is that admitted maximum, and the value count is bounded
/// by the shared input-byte limit alone, since every packed value takes at
/// least one byte. The input, output, depth and atom limits stay the shared
/// ones: a manifest whose packed bytes exceed the input-byte limit is still
/// refused.
/// Limits for the lineage manifest record: the byte fields the structure check
/// admits (input manifest, rendered input, output, and the template's literal
/// parts, each up to `MAX_BYTES`) are encoded one collection item per byte, and
/// a packed byte above `0x7f` takes two bytes, so the record can reach
/// `8 * MAX_BYTES` plus the scalar fields around it. The collection limit is
/// the longest single byte field; the value and input-byte limits cover all of
/// them together, so every record the producer can admit is encodable.
const fn limits() -> kamacite_core::PreservesLimits {
    let shared = crate::kamacite::codec::limits();
    kamacite_core::PreservesLimits {
        max_collection_items: neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES,
        max_input_bytes: 9 * neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES,
        max_output_bytes: 9 * neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES,
        max_values: 4 * neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES,
        ..shared
    }
}

pub(crate) fn digest(bytes: &[u8]) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *blake3::hash(bytes).as_bytes(),
    )
}

/// The references a candidate claim carries, in the contracts core's order and
/// each with its wire role and family labels: every distinct leaf source as
/// episode evidence, the compiler and policy as symbolic rules, and every test
/// as evidence.
pub(crate) fn candidate_references(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> std::collections::BTreeMap<
    neural_stream_memory_ir_contracts_core::contracts::ArtifactReference,
    (&'static str, &'static str),
> {
    let mut references = std::collections::BTreeMap::new();
    for leaf in &candidate.leaves {
        references.insert(
            neural_stream_memory_ir_contracts_core::contracts::ArtifactReference::bind(
                neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Evidence,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
                leaf.source,
            ),
            ("evidence", "episode"),
        );
    }
    references.insert(
        neural_stream_memory_ir_contracts_core::contracts::ArtifactReference::bind(
            neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Compiler,
            neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::SymbolicRule,
            candidate.compiler_version,
        ),
        ("compiler", "symbolic-rule"),
    );
    references.insert(
        neural_stream_memory_ir_contracts_core::contracts::ArtifactReference::bind(
            neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Policy,
            neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::SymbolicRule,
            candidate.policy,
        ),
        ("policy", "symbolic-rule"),
    );
    for test in &candidate.tests {
        references.insert(
            neural_stream_memory_ir_contracts_core::contracts::ArtifactReference::bind(
                neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Test,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
                *test,
            ),
            ("test", "evidence"),
        );
    }
    references
}

/// True only when the payload lists exactly the candidate's references, each
/// once, under its role and family, in the encoder's order: any other
/// reference is a claim the lineage never verified.
pub(crate) fn payload_references(
    payload: &crate::kamacite::families::PayloadWire,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> bool {
    let expected = candidate_references(candidate);
    payload.references.len() == expected.len()
        && payload
            .references
            .iter()
            .zip(&expected)
            .all(|(item, (reference, (role, family)))| {
                item.role == *role
                    && item.expected_family == *family
                    && item.content_blake3
                        == blake3::Hash::from_bytes(reference.content_identity().digest_bytes())
                            .to_hex()
                            .as_str()
            })
}

/// Bind a child to exact immutable full-source and half-open span bytes.
pub fn leaf_identity(
    source: neural_stream_memory_ir_contracts_core::ContentIdentity,
    range: ByteRange,
    bytes: &[u8],
) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"neural-stream.summary-leaf.v1\n");
    hasher.update(&source.digest_bytes());
    hasher.update(&range.start_bytes.to_le_bytes());
    hasher.update(&range.end_bytes.to_le_bytes());
    hasher.update(bytes);
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *hasher.finalize().as_bytes(),
    )
}

/// Encode the complete ordered source manifest via reviewed packed Preserves.
pub fn canonical_manifest(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> Result<Vec<u8>, super::model::Error> {
    Ok(kamacite_core::encode_typed_preserves(
        &ManifestRef::from_candidate(candidate),
        schema(),
        limits(),
    )?
    .packed_bytes)
}

pub(crate) fn decode_manifest(
    bytes: &[u8],
    content: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<neural_stream_memory_ir_core::summary_zoom::Candidate, super::model::Error> {
    // Stored or caller bytes go through the panic-free decoder; only a typed
    // decoding failure falls back to the strict historical reader.
    let wire: ManifestWire =
        match crate::kamacite::codec::decode_untrusted(bytes, schema(), limits()) {
            Ok(wire) => wire,
            Err(kamacite_core::PreservesCodecError::TypedDecode(_)) => legacy::decode(bytes)?,
            Err(error) => return Err(error.into()),
        };
    if wire.schema != SCHEMA {
        return Err(super::model::Error::Binding);
    }
    let candidate = wire.candidate(content, digest(bytes))?;
    // The pinned decoder reads only the first field of an optional record,
    // ignores trailing fields of an enum record and reads a set where a
    // sequence was written, so another byte string could stand for the same
    // lineage. Only the bytes the encoder writes for it are accepted.
    if canonical_manifest(&candidate)? != bytes {
        return Err(super::model::Error::Binding);
    }
    Ok(candidate)
}

/// Decode stored candidate-claim payload bytes only when they are exactly the
/// bytes admission writes for `candidate`. The stored family version, content
/// and inputs are admitted again as a candidate claim with the candidate's
/// derived references, no evidence kind and its manifest as the attachment,
/// and the canonical encoding of that payload must equal `bytes`. So another
/// schema or family label, family identity or version 0, an evidence kind,
/// content or inputs admission refuses or reorders, any other reference or
/// attachment, and any other encoding of the same value are refused.
pub(crate) fn decode_payload(
    bytes: &[u8],
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> Result<crate::kamacite::families::PayloadWire, super::model::Error> {
    let stored: crate::kamacite::families::PayloadWire = crate::kamacite::codec::decode_untrusted(
        bytes,
        crate::kamacite::families::payload_schema(),
        crate::kamacite::codec::limits(),
    )?;
    let content = neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
        "stored summary",
        stored.content,
    )
    .map_err(|_| super::model::Error::Binding)?;
    let inputs = stored
        .inputs
        .into_iter()
        .map(|input| {
            neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
                "stored summary input",
                input,
            )
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| super::model::Error::Binding)?;
    let admitted = neural_stream_memory_ir_contracts_core::contracts::admit_candidate_claim(
        neural_stream_memory_ir_contracts_core::contracts::PayloadDraft {
            schema_version: stored.schema_version,
            content,
            inputs,
            references: candidate_references(candidate).into_keys().collect(),
            evidence_kind: None,
            attachment_identity: Some(candidate.manifest),
        },
    )
    .map_err(|_| super::model::Error::Binding)?;
    let rebuilt = crate::kamacite::families::canonical_payload(&admitted)
        .map_err(super::model::Error::Payload)?;
    if rebuilt.canonical_preserves != bytes {
        return Err(super::model::Error::Binding);
    }
    Ok(rebuilt.value)
}

#[cfg(test)]
mod tests;
