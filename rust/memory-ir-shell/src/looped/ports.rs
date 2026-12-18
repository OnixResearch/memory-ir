/// Bounded generation request derived from one admitted model request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GenerationRequest {
    /// Admitted cohort member.
    pub member: neural_stream_memory_ir_core::looped::CohortMember,
    /// Admitted immutable revision.
    pub revision: [u8; 20],
    /// Reviewed inference-code identity.
    pub code: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Pinned runtime identity.
    pub runtime: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Frozen prompt and output-protocol identity.
    pub prompt: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Maximum prompt tokens.
    pub max_prompt_tokens: u32,
    /// Maximum output tokens.
    pub max_output_tokens: u32,
    /// Requested steps, exit policy, and cache policy.
    pub invocation: neural_stream_memory_ir_core::looped::Invocation,
}

/// Output after shell decoding of the frozen output protocol.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Decoded {
    /// A typed model-neutral candidate patch.
    Candidate(Box<neural_stream_memory_ir_core::patch::ProposalDraft>),
    /// The response requested a direct repository commit.
    DirectCommit,
    /// The response claimed approval of its own proposal.
    SelfApproval,
    /// The response did not match the output protocol.
    Undecodable,
}

/// Runtime-private payload that must never cross into a core.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PrivatePayload {
    /// A hidden-state tensor with its element count.
    HiddenState(u64),
}

/// Typed runtime error observed by the shell.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuntimeFault {
    /// Out-of-memory report.
    OutOfMemory,
    /// Backend or kernel failure.
    Backend,
    /// Shell deadline expiry.
    Deadline,
}

/// Complete typed observation of one generation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GenerationObservation {
    /// Decoded output.
    pub decoded: Decoded,
    /// Typed recurrent-step trace.
    pub trace: neural_stream_memory_ir_core::looped::StepTrace,
    /// Observed prompt tokens.
    pub prompt_tokens: u32,
    /// Observed output tokens.
    pub output_tokens: u32,
    /// Shell-measured elapsed microseconds.
    pub elapsed_micros: u64,
    /// Shell-measured peak memory bytes.
    pub peak_memory_bytes: u64,
    /// Typed runtime errors.
    pub faults: Vec<RuntimeFault>,
    /// Runtime-private payload, if the runtime leaked one.
    pub private: Option<PrivatePayload>,
}

/// Outbound port for one pinned recurrent-model runtime.
pub trait GenerationPort {
    /// Execute one bounded generation and return typed observations only.
    fn generate(
        &mut self,
        request: &GenerationRequest,
    ) -> Result<GenerationObservation, &'static str>;
}

impl<P: GenerationPort + ?Sized> GenerationPort for &mut P {
    fn generate(
        &mut self,
        request: &GenerationRequest,
    ) -> Result<GenerationObservation, &'static str> {
        (**self).generate(request)
    }
}
