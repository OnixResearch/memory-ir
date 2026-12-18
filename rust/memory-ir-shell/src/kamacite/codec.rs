const MAX_INPUT_BYTES: usize = 1_048_576;
const MAX_OUTPUT_BYTES: usize = 2_097_152;
const MAX_DEPTH: usize = 64;
const MAX_COLLECTION_ITEMS: usize = 4_096;
const MAX_ATOM_BYTES: usize = 262_144;
const MAX_VALUES: usize = 65_536;

const NON_CLAIM_TRUTH: &str = "canonical bytes do not prove artifact truth";
const NON_CLAIM_AUTHORITY: &str =
    "projection does not authorize persistence publication or promotion";
const NON_CLAIM_JSON: &str = "JSON is an inspection projection and is not canonical interchange";
const NON_CLAIM_SOURCE: &str =
    "source identity proves supplied byte identity, not source authenticity";

const PACKED_DECODER_PANIC: &str = "the pinned packed decoder panicked";
const TYPED_DECODER_PANIC: &str = "the pinned typed decoder panicked";

pub(super) const ADAPTER_DESCRIPTOR: &[u8] = b"neural-stream.memory-ir-kamacite-adapter.v2\nkamacite:39c2f8e88a2706f3eb7e5397a64795c41db9416d\n";

pub(crate) const fn limits() -> kamacite_core::PreservesLimits {
    kamacite_core::PreservesLimits {
        max_input_bytes: MAX_INPUT_BYTES,
        max_output_bytes: MAX_OUTPUT_BYTES,
        max_depth: MAX_DEPTH,
        max_collection_items: MAX_COLLECTION_ITEMS,
        max_atom_bytes: MAX_ATOM_BYTES,
        max_values: MAX_VALUES,
    }
}

/// Decode untrusted packed Preserves bytes into one typed value.
///
/// For readers that have no expected value: a verifier that has one compares
/// the bytes with that value's canonical encoding instead and never parses
/// untrusted input. The bytes must be canonical packed Preserves for `schema`
/// within `limits`, but the returned value may come from bytes that are not
/// its own canonical encoding: the pinned decoder reads only the first field
/// of `<Some x y>` or of a newtype enum variant, ignores the fields of a unit
/// variant, and accepts a set where a sequence is expected. A reader that
/// binds an identity to `packed` must therefore compare
/// `encode_typed_preserves(&value, schema, limits)?.packed_bytes` with
/// `packed` itself.
///
/// The pinned decoder (preserves 5.0.0-rc.7 under Kamacite) panics on some
/// hostile input instead of returning an error: a length prefix near
/// `u64::MAX` overflows an unchecked addition (`source.rs:207`), and a
/// non-record value where an enum is expected panics with "Not a record"
/// (`serde/value/de.rs`, `variant_seed`). Each decoding phase therefore runs
/// under [`std::panic::catch_unwind`], and a panic is returned as `Malformed`
/// (packed parsing) or `TypedDecode` (typed decoding). Unwinding is sound
/// here: each phase only reads the borrowed input and builds values that are
/// dropped when it panics. This relies on the default `panic = "unwind"`; no
/// profile in this workspace sets `abort`, and a build that does fails to
/// compile below rather than abort the process on hostile bytes.
///
/// # Errors
///
/// Returns the decoder's error, or one of the two errors above when it panics.
pub fn decode_untrusted<T: serde::de::DeserializeOwned>(
    packed: &[u8],
    schema: kamacite_core::PreservesSchema<'_>,
    limits: kamacite_core::PreservesLimits,
) -> Result<T, kamacite_core::PreservesCodecError> {
    let parsed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        kamacite_core::canonicalize_preserves(
            packed,
            kamacite_core::PreservesSyntax::Packed,
            schema,
            limits,
        )
    }));
    let canonical = match parsed {
        Ok(result) => result?,
        Err(_panic) => {
            return Err(kamacite_core::PreservesCodecError::Malformed(
                PACKED_DECODER_PANIC.to_string(),
            ));
        }
    };
    let typed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        kamacite_core::decode_typed_preserves(&canonical)
    }));
    match typed {
        Ok(result) => result,
        Err(_panic) => Err(kamacite_core::PreservesCodecError::TypedDecode(
            TYPED_DECODER_PANIC.to_string(),
        )),
    }
}

// `decode_untrusted` turns decoder panics into errors only when they unwind.
#[cfg(panic = "abort")]
compile_error!("kamacite::codec::decode_untrusted requires panic = \"unwind\"");

/// Refuse packed bytes that differ from the adapter's own canonical bytes.
pub(super) fn require_canonical(
    packed: &[u8],
    canonical: &[u8],
) -> Result<(), super::error::Failure> {
    if packed != canonical {
        return Err(kamacite_core::PreservesCodecError::TypedContentMismatch.into());
    }
    Ok(())
}

pub(super) const fn projection_schema() -> kamacite_core::PreservesSchema<'static> {
    kamacite_core::PreservesSchema {
        schema_version: super::model::PRESERVES_SCHEMA,
        root_label: super::model::PRESERVES_ROOT_LABEL,
    }
}

pub(super) const fn receipt_schema() -> kamacite_core::PreservesSchema<'static> {
    kamacite_core::PreservesSchema {
        schema_version: super::model::RECEIPT_SCHEMA,
        root_label: super::model::RECEIPT_ROOT_LABEL,
    }
}

pub(super) fn nominal_identity(
    identity: kamacite_core::WireIdentity,
) -> super::model::NominalIdentity {
    super::model::NominalIdentity {
        domain: identity.domain.to_string(),
        algorithm: identity.algorithm,
        hex: identity.hex.as_str().to_string(),
    }
}

pub(super) fn digest_hex(bytes: [u8; 32]) -> String {
    blake3::Hash::from_bytes(bytes).to_hex().to_string()
}

pub(super) fn non_claims() -> Vec<String> {
    vec![
        NON_CLAIM_TRUTH.to_string(),
        NON_CLAIM_AUTHORITY.to_string(),
        NON_CLAIM_JSON.to_string(),
        NON_CLAIM_SOURCE.to_string(),
    ]
}
