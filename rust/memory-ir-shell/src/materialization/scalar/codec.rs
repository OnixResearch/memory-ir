// This is a tensor payload contract, not canonical Memory IR interchange.
const TENSOR_CONTRACT: &[u8] = b"neural-stream.scalar-tensor.v1;ascii-lf;binary64-decimal;shape=2;order=weight,bias;max-bytes=128;finite;abs<=1000000";
const TRANSCRIPT_CONTRACT: &[u8] = b"neural-stream.scalar-transcript.v1;ascii-lf;completed;steps=200;samples=32;rate=0.4;ordered=index,pre-update-loss,max-absolute-gradient-error;max-bytes=16384;error<1e-6";

/// Values remain in this shell-owned object. No inference or promotion permit.
#[derive(Debug, PartialEq)]
pub struct Decoded {
    parameters: [f64; 2],
    trace: neural_stream_memory_ir_core::materialization::scalar::Trace,
    summary: neural_stream_memory_ir_core::materialization::scalar::Summary,
}

impl Decoded {
    /// Ordered weight and bias values, not authenticated by decoding alone.
    #[must_use]
    pub const fn parameters(&self) -> &[f64; 2] {
        &self.parameters
    }
    /// Complete ordered observations, including pre-update loss semantics.
    #[must_use]
    pub const fn trace(&self) -> &neural_stream_memory_ir_core::materialization::scalar::Trace {
        &self.trace
    }
    /// Checked arithmetic metadata, not evidence that execution occurred.
    #[must_use]
    pub const fn summary(&self) -> &neural_stream_memory_ir_core::materialization::scalar::Summary {
        &self.summary
    }
}

/// Actor-owned interpreted contents with their retained acquisition evidence.
///
/// Current execution/inference authority must still be checked at each effect.
#[derive(Debug)]
pub struct Artifact {
    contents: crate::materialization::build::Loaded,
    decoded: Decoded,
}

impl Artifact {
    /// Numerical payload and complete trace; no mutable tensor access.
    #[must_use]
    pub const fn decoded(&self) -> &Decoded {
        &self.decoded
    }
    /// The original complete bytes and historical read-admission facts.
    #[must_use]
    pub const fn contents(&self) -> &crate::materialization::build::Loaded {
        &self.contents
    }
}

/// Exact schema identities to declare before the native build.
#[must_use]
pub fn output_contract() -> neural_stream_memory_ir_core::materialization::training::OutputContract
{
    neural_stream_memory_ir_core::materialization::training::OutputContract {
        tensor_format: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
            *blake3::hash(TENSOR_CONTRACT).as_bytes(),
        ),
        transcript_schema: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
            *blake3::hash(TRANSCRIPT_CONTRACT).as_bytes(),
        ),
    }
}

/// Inspect bounded untrusted product bytes. This does not authenticate anything.
pub fn decode(
    tensor: &[u8],
    transcript: &[u8],
    maximum_step_count: u64,
) -> Result<Decoded, super::Error> {
    let tensor = super::wire::text(tensor, super::TENSOR_LIMIT_BYTES)?;
    let transcript = super::wire::text(transcript, super::TRANSCRIPT_LIMIT_BYTES)?;
    let parameters = super::wire::tensor(tensor)?;
    let trace = super::wire::transcript(transcript)?;
    let facts = neural_stream_memory_ir_core::materialization::scalar::TensorFacts {
        element_count: 2,
        all_finite: parameters.iter().all(|value| value.is_finite()),
        maximum_magnitude: parameters[0].abs().max(parameters[1].abs()),
    };
    let summary = neural_stream_memory_ir_core::materialization::scalar::admit(
        facts,
        &trace,
        maximum_step_count,
    )
    .map_err(super::Error::Domain)?;
    assert_eq!(
        trace.observations.len(),
        neural_stream_memory_ir_core::materialization::scalar::STEP_COUNT
    );
    assert!(parameters.iter().all(|value| value.is_finite()));
    Ok(Decoded {
        parameters,
        trace,
        summary,
    })
}

/// Interpret only the declared scalar schemas from a completely acquired pair.
///
/// This rebinds the canonical plan but cannot supply a missing execution issuer.
/// No trained lifecycle status, verified claim, or promotion capability is minted.
pub fn interpret(
    plan: &neural_stream_memory_ir_core::materialization::training::Plan,
    contents: crate::materialization::build::Loaded,
) -> Result<Artifact, super::Error> {
    let projection = crate::materialization::training::project(plan.request())
        .map_err(|_| super::Error::Binding)?;
    if projection.binding != plan.binding()
        || contents.evidence().inspection().scope().training != plan.binding()
    {
        return Err(super::Error::Binding);
    }
    if plan.request().bindings().output != output_contract() {
        return Err(super::Error::OutputContract);
    }
    assert_eq!(
        projection.binding,
        contents.evidence().inspection().scope().training
    );
    let products = contents.products();
    let decoded = decode(
        &products[0],
        &products[1],
        plan.request().bindings().limits.steps,
    )?;
    assert_eq!(products.len(), 2);
    Ok(Artifact { contents, decoded })
}
