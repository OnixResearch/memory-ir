/// Bounded text rendering of policy-facing views.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Rendered {
    /// Rendered text shown to a policy.
    pub text: String,
    /// Rendered byte count.
    pub byte_count: u64,
    /// Whether lines were dropped to respect the byte bound.
    pub is_truncated: bool,
}

/// Everything a policy adapter may observe for one step.
#[derive(Clone, Copy, Debug)]
pub struct PolicyRequest<'request> {
    /// Bounded rendered views.
    pub rendered: &'request Rendered,
    /// Typed bounded views.
    pub views: &'request neural_stream_memory_ir_core::coordinator::PolicyViews,
    /// Earlier proposals and outcomes.
    pub history: &'request [neural_stream_memory_ir_core::coordinator::HistoryEntry],
    /// Frozen action protocol.
    pub protocol: &'request neural_stream_memory_ir_core::coordinator::Protocol,
}

/// Replaceable policy adapter. Its output is an untrusted draft.
pub trait PolicyPort {
    /// Return one draft, or `None` to stop proposing.
    fn propose(
        &mut self,
        request: &PolicyRequest<'_>,
    ) -> Result<Option<neural_stream_memory_ir_core::coordinator::ActionDraft>, &'static str>;
}

/// Outbound text-completion port used by the prompt policy adapter.
pub trait CompletionPort {
    /// Complete one bounded prompt; `None` means the model stopped.
    fn complete(&mut self, prompt: &str) -> Result<Option<String>, &'static str>;
}

/// One admitted read request against the frozen repository epoch.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReadRequest {
    /// Admitted action kind.
    pub kind: neural_stream_memory_ir_core::coordinator::ActionKind,
    /// Requested item.
    pub subject: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Frozen repository epoch.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
}

/// Observed read result, validated by the shell before use.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReadObservation {
    /// Item that was read.
    pub subject: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Content identity of the bytes returned.
    pub content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Epoch the read observed.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
}

/// Outbound memory port for epoch observation and admitted reads only.
pub trait MemoryPort {
    /// Observe the current repository and policy epochs at `observed_at`, the
    /// shell's step time. The shell fences reads at that time and denies an
    /// observation reporting any other time as outside the batch.
    fn observe(
        &mut self,
        observed_at: i64,
    ) -> neural_stream_memory_ir_core::coordinator::EpochObservation;

    /// Execute one admitted read.
    fn read(&mut self, request: ReadRequest) -> Result<ReadObservation, &'static str>;
}
