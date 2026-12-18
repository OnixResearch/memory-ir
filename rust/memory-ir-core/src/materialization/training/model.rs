/// Exact retained inputs. No tensor result or verification result exists yet.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Inputs {
    /// Immutable base model.
    pub base_model: crate::patch::ModelIdentity,
    /// Ordered training corpus, including example and family membership.
    pub evidence_set: crate::patch::CorpusIdentity,
    /// Retained source dependencies. Admission canonicalizes this set.
    pub sources: alloc::vec::Vec<super::super::SourceDependency>,
    /// Semantic inputs, implementation, optimizer, and seed policy.
    pub recipe: super::super::TrainingBinding,
    /// Compiler contract.
    pub compiler: crate::patch::CompilerIdentity,
    /// Current admission policy.
    pub policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact application task scope.
    pub task_scope: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Immutable repository epoch from which sources were admitted.
    pub repository_epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Frozen evaluation procedure, not a claim that evaluation passed.
    pub evaluation_plan: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Existing deterministic fallback and its retained disable-path evidence.
    pub fallback: super::super::FallbackBinding,
    /// Proposal protocol for a learned coordinator, when applicable.
    pub coordinator: Option<super::super::CoordinatorBinding>,
}

/// Content-bound native build facts. These are not a generic process outcome.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BuildBinding {
    /// Complete native derivation, including builder and arguments.
    pub derivation: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Complete declared input closure and content identities.
    pub input_closure: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Target system, CPU, and operating-system contract.
    pub platform: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact toolchain closure.
    pub toolchains: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact sandbox constraints and hermeticity policy.
    pub sandbox: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Complete explicit normalized environment.
    pub environment: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Logical and output store mapping.
    pub store: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Materializer implementation and realizer profile.
    pub realizer: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Declared tensor/transcript outputs and their interpretation contract.
    pub outputs: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether the requested build enables network access. Version one denies it.
    pub network_allowed: bool,
}

/// Types of expected outputs, without predicting their future contents.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OutputContract {
    /// Tensor format, shapes, dtypes, and interpretation schema.
    pub tensor_format: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Training transcript schema, distinct from a verification report.
    pub transcript_schema: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Independent resource ceilings. All fields must be nonzero.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Limits {
    /// Maximum optimizer steps.
    pub steps: u64,
    /// Maximum wall time in milliseconds.
    pub wall_ms: u64,
    /// Maximum host memory use in bytes.
    pub memory_bytes: u64,
    /// Maximum admitted dataset bytes.
    pub dataset_bytes: u64,
    /// Maximum resulting tensor bytes.
    pub tensor_bytes: u64,
    /// Maximum captured transcript/log bytes.
    pub log_bytes: u64,
}

/// Required services and externally owned authority scope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Services {
    /// Exact trainer service contract and implementation cohort.
    pub trainer: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact materializer adapter cohort.
    pub materializer: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact external authority profile, resources, and allowed operations.
    pub authority_scope: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Untrusted request supplied by an inbound adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Draft {
    /// Caller-generated request identity, not a digest of this request body.
    pub request: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Complete input lineage.
    pub inputs: Inputs,
    /// Native build contract, preserved separately from trainer mechanics.
    pub build: BuildBinding,
    /// Declared future output schemas.
    pub output: OutputContract,
    /// Exact requested services and authority scope.
    pub services: Services,
    /// Requested resource ceilings.
    pub limits: Limits,
}

/// Explicit validated-policy input. Admission checks its identity and bounds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Policy {
    /// Identity of the policy that supplied these resource ceilings.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Maximum permitted resource use.
    pub limits: Limits,
}

/// Immutable, structurally admitted request. It is not execution authority.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Request(pub(super) Draft);

impl Request {
    /// Inspect every binding without granting host capabilities.
    #[must_use]
    pub const fn bindings(&self) -> &Draft {
        &self.0
    }
}

/// Required external capability, not a vendor-specific transport.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Service {
    /// Dataset-to-tensor training service.
    Trainer,
    /// Native build/materialization service.
    Materializer,
}

/// Deterministic rejection before a plan can be emitted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// A retained identity or source collection failed admission.
    Input(super::super::Error),
    /// The requested resource policy differs from the supplied policy.
    PolicyMismatch,
    /// A requested or policy limit is zero, or a request exceeds its ceiling.
    ResourceLimit,
    /// This contract does not permit network-enabled builds.
    NetworkDenied,
    /// Coordinator and source repository epochs differ.
    CoordinatorEpoch,
    /// A named required service was not supplied.
    MissingCapability(Service),
    /// A supplied service differs from the exact requested cohort.
    ServiceMismatch(Service),
    /// The readiness observation covers another request or stale source inputs.
    StaleInputs,
    /// Authority is denied, absent, or bound to another scope.
    AuthorityDenied,
    /// The authority observation is future-dated or expired.
    AuthorityTime,
}
