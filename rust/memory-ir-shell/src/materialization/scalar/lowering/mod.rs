//! Native scalar expression projection, not input verification or execution.
//!
//! Only the composition root may dispatch this expression after source freeze,
//! current authority, verified inputs, and an admitted execution profile.

mod projection;
mod wire;

/// Maximum declared runtime closure entries before allocation or serialization.
pub const CLOSURE_LIMIT: usize = 64;
/// Conservative transport limit for each top-level Nix store root.
pub const ROOT_LIMIT_BYTES: usize = 512;
/// Maximum complete expression or native evaluator record.
pub const RECORD_LIMIT_BYTES: usize = 65_536;

/// Explicit source locations. These strings do not authenticate their contents.
#[derive(Clone, Copy)]
pub struct Sources<'a> {
    /// Store root containing `ns_scalar_native.scm` and its complete imports.
    pub code: &'a str,
    /// Store root containing the exact admitted `training.json` dataset.
    pub data: &'a str,
    /// Store root containing the reviewed `bin/steel` executable.
    pub runtime: &'a str,
    /// Complete runtime closure roots, including `runtime` itself.
    pub closure: &'a [&'a str],
}

/// Projection or comparison failure; no variant denotes native execution.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// A root is outside the conservative literal-safe Nix-store path subset.
    Root,
    /// Closure is empty, excessive, duplicated, or omits the runtime root.
    Closure,
    /// Complete expression or evaluation bytes exceed the transport ceiling.
    RecordLimit,
    /// Closed evaluation decoding or expression serialization failed.
    Wire,
    /// Native evaluation fields differ from the exact generated projection.
    Mismatch,
}

/// Private generated expression and expected native evaluation fields.
///
/// It is not an admitted training plan, native derivation key, or capability.
pub struct Lowered {
    document: String,
    expected: wire::Evaluation,
}

impl Lowered {
    /// Complete Nickel expression, with no host or file effects.
    #[must_use]
    pub fn expression(&self) -> &str {
        &self.document
    }

    /// Opaque-byte identity of the expression, not an owner realization key.
    #[must_use]
    pub fn expression_identity(&self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
            *blake3::hash(self.document.as_bytes()).as_bytes(),
        )
    }

    /// Check complete native evaluator bytes against the projected fields.
    ///
    /// JSON whitespace is irrelevant to field comparison, but the returned raw
    /// digest binds every byte. This does not authenticate the evaluator/capture.
    // r[impl parametric_memory.boundary]
    pub fn compare_evaluation(
        &self,
        record: &[u8],
    ) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, Error> {
        if record.is_empty() || record.len() > RECORD_LIMIT_BYTES {
            return Err(Error::RecordLimit);
        }
        let actual: wire::Evaluation =
            serde_json::from_slice(record).map_err(|_error| Error::Wire)?;
        if actual != self.expected {
            return Err(Error::Mismatch);
        }
        debug_assert_eq!(actual.inputs.len(), self.expected.inputs.len());
        debug_assert!(actual.env.is_empty());
        Ok(
            neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                *blake3::hash(record).as_bytes(),
            ),
        )
    }
}

impl core::fmt::Debug for Lowered {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("Lowered")
            .field("expression_bytes", &self.document.len())
            .field("expression_identity", &self.expression_identity())
            .finish_non_exhaustive()
    }
}

/// Produce a literal-safe fixed scalar expression with complete declared roots.
///
/// Declaration is not verification: the caller must independently verify actual
/// code, corpus, toolchain closure, native lowering, and all execution bindings.
// r[impl parametric_memory.boundary]
// r[impl parametric_memory.reuse]
pub fn lower(sources: Sources<'_>) -> Result<Lowered, Error> {
    let expected = projection::expected(sources)?;
    let document = projection::render(&expected)?;
    if document.len() > RECORD_LIMIT_BYTES {
        return Err(Error::RecordLimit);
    }
    debug_assert!(!document.is_empty());
    debug_assert_eq!(expected.outputs.len(), 2);
    Ok(Lowered { document, expected })
}
