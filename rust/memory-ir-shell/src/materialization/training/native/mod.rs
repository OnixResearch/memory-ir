//! Owned selected-check execution, not authenticated native materialization.
//! Concrete admission/custody and native output interpretation remain separate.

mod dispatch;
mod invocation;
/// Linux write-once storage, separate from live admission and input custody.
#[cfg(target_os = "linux")]
pub mod reservation;
pub use invocation::Context;

/// Safe adapter diagnostic without private context or output bytes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    /// Unsupported or malformed configuration/selection.
    Configuration,
    /// Request, selection or scope differs from this configured invocation.
    Binding,
    /// This adapter already consumed its one dispatch attempt.
    AlreadyUsed,
    /// Admission or custody could not be obtained.
    Admission(crate::materialization::PortFailure),
    /// Fresh leased facts failed deterministic admission.
    Policy(neural_stream_memory_ir_core::materialization::training::execution::Error),
    /// The pinned owner could not return a complete capture.
    Owner(animus_std_check_exec::ExecutorError),
}

/// Retained output from this adapter's actual call. No public constructor/Clone.
/// Request context and grants do not authenticate output meaning or native inputs.
///
/// ```compile_fail
/// fn forge(capture: animus_std_check_exec::CapturedCheck) -> neural_stream_memory_ir_shell::materialization::training::native::Run {
///     neural_stream_memory_ir_shell::materialization::training::native::Run {
///         context: todo!(), plan: todo!(), admission: todo!(), capture, postcheck: Ok(()),
///     }
/// }
/// ```
pub struct Run {
    context: std::sync::Arc<Context>,
    plan: neural_stream_memory_ir_core::materialization::training::Plan,
    admission: neural_stream_memory_ir_core::materialization::training::execution::Facts,
    capture: animus_std_check_exec::CapturedCheck,
    postcheck: Result<(), crate::materialization::PortFailure>,
}

impl Run {
    /// Exact retained configuration record and requested scope.
    #[must_use]
    pub fn context(&self) -> &Context {
        &self.context
    }
    /// Complete requested plan, not a success receipt.
    #[must_use]
    pub const fn plan(&self) -> &neural_stream_memory_ir_core::materialization::training::Plan {
        &self.plan
    }
    /// Validated leased facts supplied by the service, not independent authentication.
    #[must_use]
    pub const fn admission(
        &self,
    ) -> neural_stream_memory_ir_core::materialization::training::execution::Facts {
        self.admission
    }
    /// Genuine bounded capture from the owned call; bytes remain untrusted.
    #[must_use]
    pub const fn capture(&self) -> &animus_std_check_exec::CapturedCheck {
        &self.capture
    }
    /// Post-execution custody/authority result. Failure never discards the capture.
    pub const fn postcheck(&self) -> Result<(), crate::materialization::PortFailure> {
        self.postcheck
    }
}

impl std::fmt::Debug for Run {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Run")
            .field("target", &self.context.target)
            .field("capture", &self.capture)
            .field("postcheck", &self.postcheck)
            .finish_non_exhaustive()
    }
}

/// One configured invocation, one host call, with externally authenticated custody.
/// No credential discovery, default authority, retry, or witness conversion.
pub struct Executor<A> {
    context: std::sync::Arc<Context>,
    host: animus_std_check_exec::BoundedCheckExecutor,
    admission: A,
    cancellation: std::sync::Arc<std::sync::atomic::AtomicBool>,
    is_spent: bool,
    failure: Option<Failure>,
    completion_failure: Option<crate::materialization::PortFailure>,
}

impl<A> Executor<A> {
    /// Validate the owner configuration without running a child or admission call.
    pub fn new(
        context: Context,
        admission: A,
        cancellation: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> Result<Self, Failure> {
        let host = animus_std_check_exec::BoundedCheckExecutor::new(context.configuration.clone())
            .map_err(Failure::Owner)?;
        Ok(Self {
            context: std::sync::Arc::new(context),
            host,
            admission,
            cancellation,
            is_spent: false,
            failure: None,
            completion_failure: None,
        })
    }
    /// Most recent safe adapter failure.
    #[must_use]
    pub const fn failure(&self) -> Option<Failure> {
        self.failure
    }
    /// Custody finalization failure when no capture could be returned.
    #[must_use]
    pub const fn completion_failure(&self) -> Option<crate::materialization::PortFailure> {
        self.completion_failure
    }
}
