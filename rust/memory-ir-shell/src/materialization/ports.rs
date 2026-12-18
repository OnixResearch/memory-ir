/// Infrastructure failure. An effect failure can leave an unknown outcome.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PortFailure {
    /// The configured service does not exist. No host discovery is attempted.
    MissingCapability,
    /// The service is temporarily unavailable.
    Unavailable,
    /// The bounded request timed out. The effect may have occurred.
    Timeout,
    /// Cancellation was observed. The effect may have occurred.
    Cancelled,
    /// Authority changed before the atomic effect boundary.
    AuthorityRevoked,
}

/// Obtain live repository and authenticated authority facts for each dispatch.
pub trait AuthorityPort {
    /// No model output or cached grant can replace these current observations.
    fn current_authority(
        &mut self,
        command: neural_stream_memory_ir_core::materialization::quiescence::DispatchPlan,
    ) -> Result<
        neural_stream_memory_ir_core::materialization::quiescence::AuthorityFacts,
        PortFailure,
    >;
}

/// Durably fence new routes for an exact manifest.
pub trait RouteFencePort {
    /// Recheck the permit atomically. Preserve the fence through later failures.
    /// Use the complete command as the durable idempotency key, not the grant.
    fn fence_routes(
        &mut self,
        permit: neural_stream_memory_ir_core::materialization::quiescence::AuthorizedDispatch,
    ) -> Result<neural_stream_memory_ir_core::materialization::quiescence::Observation, PortFailure>;
}

/// Disable and drain the exact adapter after its routing fence is observed.
pub trait DisablePort {
    /// Recheck live authority and the durable preceding receipt atomically.
    /// Return the observed in-flight count, not a planned count.
    fn disable_adapter(
        &mut self,
        permit: neural_stream_memory_ir_core::materialization::quiescence::AuthorizedDispatch,
    ) -> Result<neural_stream_memory_ir_core::materialization::quiescence::Observation, PortFailure>;
}

/// Execute the exact admitted fallback without the disabled adapter.
pub trait FallbackPort {
    /// Recheck live authority and prior disablement before bounded execution.
    /// Keep model payloads and runtime state outside the returned observation.
    fn observe_fallback(
        &mut self,
        permit: neural_stream_memory_ir_core::materialization::quiescence::AuthorizedDispatch,
    ) -> Result<neural_stream_memory_ir_core::materialization::quiescence::Observation, PortFailure>;
}

/// Product role for the frozen scalar pilot. Unknown labels are never renamed.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProductRole {
    /// Opaque scalar tensor payload.
    Tensor,
    /// Ordered pre-update observation transcript.
    Transcript,
}

/// One observed complete product, bounded by the admitted reference.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ServedProduct {
    /// Role this product was served for.
    pub role: ProductRole,
    /// Complete observed bytes.
    pub bytes: Vec<u8>,
}

/// One observed complete product write.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
pub struct WrittenProduct {
    /// Role that was written.
    pub role: ProductRole,
    /// Completely written byte count.
    pub bytes: u64,
}

/// Observed held-out cohort for one admitted partition.
#[derive(Clone, Debug, PartialEq)]
pub struct CohortObservation {
    /// Exact validated partition.
    pub partition: neural_stream_memory_ir_core::materialization::evaluation::Partition,
    /// Ordered rows exactly as read, before core admission.
    pub rows: Vec<neural_stream_memory_ir_core::materialization::evaluation::CohortRow>,
}

/// One complete observed dataset and held-out cohort set.
#[derive(Clone, Debug, PartialEq)]
pub struct DatasetObservation {
    /// Content identity of the complete observed corpus bytes.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Observed corpus byte count.
    pub bytes: u64,
    /// Ordered training rows exactly as read, before core admission.
    pub training: Vec<neural_stream_memory_ir_core::materialization::evaluation::Retained>,
    /// Ordered cohorts for the development, selection, and final partitions.
    pub cohorts: Vec<CohortObservation>,
}

/// Injected training-corpus and held-out cohort source.
pub trait DatasetPort {
    /// Read once. The core admits the returned rows; reading grants no
    /// authority and never opens held-out outcomes by itself.
    fn observe(&mut self) -> Result<DatasetObservation, PortFailure>;
}

/// Model parameters observed from the admitted tensor payload.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct TensorParameters {
    /// Observed weight.
    pub weight: f64,
    /// Observed bias.
    pub bias: f64,
}

/// Injected tensor store. Bytes never enter the deterministic core.
pub trait TensorStorePort {
    /// Serve the complete bounded bytes for one role. Implementations MUST
    /// fail closed when the observed size differs from the admitted reference.
    fn serve(
        &mut self,
        role: ProductRole,
        expected_bytes: u64,
    ) -> Result<ServedProduct, PortFailure>;

    /// Write one complete product into the admitted output namespace. A short
    /// or failed write MUST be reported, never converted into a complete one.
    fn write(&mut self, role: ProductRole, text: &str) -> Result<WrittenProduct, PortFailure>;
}

/// One scored arm over the frozen pilot.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ArmKind {
    /// The immutable base returns one half on every row.
    NoMemory,
    /// The nearest retained training scalar, with stable ordinal ties.
    ExplicitMemory,
    /// The admitted base plus its observed parameter delta.
    Adapter,
}

/// Exact one-arm, one-row evaluation request.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EvaluationRequest<'a> {
    /// Admitted partition being evaluated.
    pub partition: neural_stream_memory_ir_core::materialization::evaluation::Partition,
    /// Frozen family of this row.
    pub family: u8,
    /// Frozen magnitude offset index of this row.
    pub step_index: u64,
    /// Signed frozen scalar.
    pub scalar: f64,
    /// Frozen target label, kept away from the arm before prediction.
    pub positive_label: bool,
    /// Arm that must produce this probability.
    pub arm: ArmKind,
    /// Observed model parameters for the adapter arm.
    pub parameters: TensorParameters,
    /// Admitted training corpus, available only to the explicit-memory arm.
    pub training: &'a [neural_stream_memory_ir_core::materialization::evaluation::Retained],
}

/// Injected probability evaluator. The shell supplies the actual probability
/// for one row; the core owns measurement, rounding, and totals.
pub trait EvaluatorPort {
    /// Evaluate exactly one arm on exactly one admitted row.
    fn probability(&mut self, request: EvaluationRequest<'_>) -> Result<f64, PortFailure>;
}

/// Exact request for one bounded rebuild.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RebuildRequest {
    /// Immutable derivative that must not be rewritten in place.
    pub manifest: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Fresh external authority decision covering this exact rebuild.
    pub decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current compiled source cohort.
    pub sources: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current shell-observed time.
    pub current_time: i64,
    /// Exclusive expiry of the supplied authority.
    pub valid_until: i64,
}

/// One observed rebuild. It is never a promotion or verification claim.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RebuildObservation {
    /// New derivative identity, distinct from the retained manifest.
    pub derivative: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Observed source cohort used by the rebuild.
    pub sources: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Rebuilt derivatives start unverified.
    pub verified: bool,
    /// No rebuild grants promotion.
    pub promoted: bool,
}

/// Injected rebuild service for a tainted derivative.
pub trait RebuildPort {
    /// Rebuild one tainted derivative from current sources. Implementations
    /// MUST recheck authority atomically and MUST NOT promote the result.
    fn rebuild(&mut self, request: RebuildRequest) -> Result<RebuildObservation, PortFailure>;
}
