//! Pure bounded rendering and recorded generation structure.

pub mod ascii;
mod input;
pub use input::validate_inputs;

/// Maximum rendered input and model output bytes (independently).
pub const MAX_BYTES: usize = 131_072;

/// Declared literal template around ordered child bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Template {
    /// Explicit framing of each child, recorded alongside the literal template.
    pub framing: Framing,
    /// Literal bytes before the first child.
    pub prefix: alloc::vec::Vec<u8>,
    /// Literal bytes between children.
    pub separator: alloc::vec::Vec<u8>,
    /// Literal bytes after the last child.
    pub suffix: alloc::vec::Vec<u8>,
}

/// Framing is part of the model-visible input contract, not an adapter rewrite.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Framing {
    /// Original binary little-endian u64 byte count preceding each child.
    LengthPrefixed,
    /// Concatenate already serialized authorized child lines verbatim.
    Verbatim,
}

/// An exact ordered, independently authorized model input; raw lineage remains
/// in `Candidate.leaves` even when a generated node is consumed as a child.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InputChild {
    /// One original source span, in the canonical raw-leaf roster.
    Raw {
        /// Repository artifact identifier.
        artifact: alloc::string::String,
        /// Index into the candidate's raw leaves.
        leaf: u16,
        /// Independently observed source recorded minute.
        recorded_minute: i64,
        /// Source's authorized valid minute.
        valid_minute: i64,
    },
    /// Observed admitted candidate, covering this consecutive raw-leaf interval.
    Summary {
        /// Admitted repository artifact identifier.
        artifact: alloc::string::String,
        /// Exact immutable epoch containing the admitted candidate.
        node_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
        /// Canonical observed candidate payload.
        content: neural_stream_memory_ir_contracts_core::ContentIdentity,
        /// Canonical observed candidate manifest.
        manifest: neural_stream_memory_ir_contracts_core::ContentIdentity,
        /// First covered underlying raw leaf, inclusive.
        first_leaf: u16,
        /// Last covered underlying raw leaf, inclusive.
        last_leaf: u16,
    },
}

impl InputChild {
    /// Exact repository artifact ID, not a generated assertion.
    pub fn artifact(&self) -> &str {
        match self {
            Self::Raw { artifact, .. } | Self::Summary { artifact, .. } => artifact,
        }
    }
}

/// Complete deterministic model invocation parameters.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Decoding {
    /// Maximum tokens requested from the model.
    pub max_output_tokens: u32,
    /// Temperature in millionths.
    pub temperature_ppm: u32,
    /// Top-p in millionths.
    pub top_p_ppm: u32,
    /// Top-k cutoff; zero denotes an older record without a bound cutoff.
    pub top_k: u32,
    /// Explicit reproducibility seed.
    pub seed: u64,
}

/// Generation evidence stored in the same atomic canonical write as candidate bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    /// Repository parent at which this immutable candidate was committed.
    pub repository_parent: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Canonical input-manifest digest, separate from candidate lineage identity.
    pub input_manifest: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact canonical ordered input manifest bytes.
    pub input_manifest_bytes: alloc::vec::Vec<u8>,
    /// Versioned actual model-input children; empty only for legacy raw framing.
    pub input_children: alloc::vec::Vec<InputChild>,
    /// Complete chronological permutation over authoritative query-ordered leaves.
    pub raw_order: alloc::vec::Vec<u16>,
    /// Exact query-order source artifact IDs, disambiguating equal content/time.
    /// When present, lineage validation requires them to equal the artifact IDs
    /// of the page's (or the selected) records, in order.
    pub raw_artifacts: alloc::vec::Vec<alloc::string::String>,
    /// Declared template identity.
    pub template_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact declared template.
    pub template: Template,
    /// Digest of rendered bytes.
    pub input_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact bytes sent to model.
    pub rendered_input: alloc::vec::Vec<u8>,
    /// Immutable model revision.
    pub model_revision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// All decoding knobs and explicit seed.
    pub decoding: Decoding,
    /// Digest of raw model output.
    pub output_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact raw model output bytes.
    pub output: alloc::vec::Vec<u8>,
}

/// Closed structural failure before effects.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// Missing, overlong, or invalid parameter or identity.
    Bounds,
    /// Ordered children or exact rendered input does not match.
    Input,
}

/// Reject oversized ordered spans before any source port reads their content.
pub fn bounded_length(template: &Template, span_lengths_bytes: &[u64]) -> Result<u32, Error> {
    if span_lengths_bytes.is_empty() || span_lengths_bytes.len() > 64 {
        return Err(Error::Bounds);
    }
    debug_assert!(!span_lengths_bytes.is_empty());
    debug_assert!(span_lengths_bytes.len() <= 64);
    let mut size_bytes = template
        .prefix
        .len()
        .checked_add(template.suffix.len())
        .ok_or(Error::Bounds)?;
    size_bytes = size_bytes
        .checked_add(
            template
                .separator
                .len()
                .checked_mul(span_lengths_bytes.len().saturating_sub(1))
                .ok_or(Error::Bounds)?,
        )
        .ok_or(Error::Bounds)?;
    for length in span_lengths_bytes {
        size_bytes = size_bytes
            .checked_add(if matches!(template.framing, Framing::LengthPrefixed) {
                8
            } else {
                0
            })
            .and_then(|n| n.checked_add(usize::try_from(*length).ok()?))
            .ok_or(Error::Bounds)?;
    }
    if size_bytes > MAX_BYTES {
        return Err(Error::Bounds);
    }
    u32::try_from(size_bytes).map_err(|_| Error::Bounds)
}

/// Render only supplied ordered authorized child bytes, with explicit framing.
pub fn render(template: &Template, children: &[&[u8]]) -> Result<alloc::vec::Vec<u8>, Error> {
    if children.is_empty() || children.len() > 64 {
        return Err(Error::Bounds);
    }
    let mut lengths = [0_u64; 64];
    for (index, child) in children.iter().enumerate() {
        lengths[index] = u64::try_from(child.len()).map_err(|_| Error::Bounds)?;
    }
    let size_bytes = usize::try_from(bounded_length(template, &lengths[..children.len()])?)
        .map_err(|_| Error::Bounds)?;
    debug_assert!(size_bytes <= MAX_BYTES);
    debug_assert!(children.len() <= lengths.len());
    let mut bytes = alloc::vec::Vec::with_capacity(size_bytes);
    bytes.extend_from_slice(&template.prefix);
    for (index, child) in children.iter().enumerate() {
        if index > 0 {
            bytes.extend_from_slice(&template.separator);
        }
        if matches!(template.framing, Framing::LengthPrefixed) {
            bytes.extend_from_slice(
                &u64::try_from(child.len())
                    .map_err(|_| Error::Bounds)?
                    .to_le_bytes(),
            );
        }
        bytes.extend_from_slice(child);
    }
    bytes.extend_from_slice(&template.suffix);
    debug_assert_eq!(bytes.len(), size_bytes);
    Ok(bytes)
}

/// Validate pure fields; cryptographic hashing is performed by the shell.
pub fn validate(candidate: &super::Candidate, record: &Record) -> Result<(), Error> {
    let has_invalid_manifest = candidate.children.is_empty()
        || candidate.children.len() != candidate.leaves.len()
        || record.repository_parent.content_identity().digest_bytes() == [0; 32];
    let has_invalid_bytes = record.input_manifest_bytes.is_empty()
        || record.input_manifest_bytes.len() > MAX_BYTES
        || record.rendered_input.is_empty()
        || record.rendered_input.len() > MAX_BYTES
        || record.output.is_empty()
        || record.output.len() > MAX_BYTES;
    let has_invalid_template = record
        .template
        .prefix
        .len()
        .saturating_add(record.template.separator.len())
        .saturating_add(record.template.suffix.len())
        > MAX_BYTES;
    let has_invalid_decoding = record.decoding.max_output_tokens == 0
        || record.decoding.temperature_ppm > 1_000_000
        || record.decoding.top_p_ppm > 1_000_000
        || record.decoding.top_k > 4096;
    validate_inputs(
        candidate,
        &record.template,
        &record.raw_order,
        &record.raw_artifacts,
        &record.input_children,
    )?;
    let has_invalid_identity = [
        record.input_manifest,
        record.template_identity,
        record.input_identity,
        record.model_revision,
        record.output_identity,
    ]
    .iter()
    .any(|id| id.digest_bytes() == [0; 32]);
    if has_invalid_manifest || has_invalid_bytes || has_invalid_template {
        return Err(Error::Bounds);
    }
    if has_invalid_decoding || has_invalid_identity {
        return Err(Error::Bounds);
    }
    debug_assert_eq!(candidate.children.len(), candidate.leaves.len());
    debug_assert!(!record.output.is_empty());
    Ok(())
}
