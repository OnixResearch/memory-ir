/// Host ports for observed delivery, protected effects, and receipts.
pub trait RuntimePorts {
    /// Deliver one authority-neutral message plan and return an observed receipt.
    fn deliver_message(
        &mut self,
        plan: neural_stream_memory_ir_core::choreography::MessagePlan,
    ) -> Result<
        neural_stream_memory_ir_core::choreography::ReceiptIdentity,
        crate::choreography::ChoreographyFailure,
    >;

    /// Execute one authorized effect plan and return an observed effect.
    fn execute_effect(
        &mut self,
        plan: neural_stream_memory_ir_core::choreography::EffectPlan,
    ) -> Result<
        neural_stream_memory_ir_core::choreography::ObservedEffect,
        crate::choreography::ChoreographyFailure,
    >;

    /// Record the bounded result after all claimed observations exist.
    fn record_receipt(
        &mut self,
        receipt: &RuntimeReceipt,
    ) -> Result<(), crate::choreography::ChoreographyFailure>;
}

/// Complete explicit input to one message application operation.
pub struct RuntimeRequest<'a> {
    /// Validated critical protocol contract.
    pub contract: &'a neural_stream_memory_ir_core::choreography::ProtocolContract,
    /// Current immutable session state.
    pub state: &'a neural_stream_memory_ir_core::choreography::SessionState,
    /// Requested typed delivery.
    pub delivery: neural_stream_memory_ir_core::choreography::DeliveryRequest,
    /// Current sender authority facts.
    pub sender_authority: &'a neural_stream_memory_ir_core::choreography::AuthorityFacts,
    /// Current receiver authority facts.
    pub receiver_authority: &'a neural_stream_memory_ir_core::choreography::AuthorityFacts,
}

/// Bounded receipt from observed shell operations.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuntimeReceipt {
    /// Delivered message plan.
    pub message: neural_stream_memory_ir_core::choreography::MessagePlan,
    /// Observed delivery receipt.
    pub delivery_receipt: neural_stream_memory_ir_core::choreography::ReceiptIdentity,
    /// Prior or new effect observation, when the route requests an effect.
    pub effect: Option<neural_stream_memory_ir_core::choreography::ObservedEffect>,
    /// Whether this call executed a new external effect.
    pub is_new_effect_observed: bool,
    /// Receipt claim boundary.
    pub claim: &'static str,
    /// Receipt non-claims.
    pub non_claims: [&'static str; 3],
}

/// Result of one message application operation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RuntimeOutcome {
    /// An exact prior acknowledgement prevented all port calls.
    PriorAcknowledgement {
        /// Unchanged session state.
        state: neural_stream_memory_ir_core::choreography::SessionState,
        /// Prior delivery receipt.
        receipt: neural_stream_memory_ir_core::choreography::ReceiptIdentity,
    },
    /// The shell observed delivery and any requested effect.
    Observed {
        /// Updated session state.
        state: neural_stream_memory_ir_core::choreography::SessionState,
        /// Bounded observed receipt.
        receipt: Box<RuntimeReceipt>,
    },
}

/// Observed message whose receipt the receipt port did not record.
///
/// The message was delivered and any requested effect executed: its state
/// already holds the effect observation and the acknowledgement, as
/// [`RuntimeOutcome::Observed`] would. [`crate::choreography::record_observed`]
/// records its receipt without another delivery or effect. Only
/// [`crate::choreography::execute_message`] builds one, so a caller cannot
/// hand one to `record_observed` that no execution observed.
///
/// ```compile_fail
/// fn forge(
///     state: neural_stream_memory_ir_core::choreography::SessionState,
///     receipt: neural_stream_memory_ir_shell::choreography::RuntimeReceipt,
/// ) -> neural_stream_memory_ir_shell::choreography::UnrecordedReceipt {
///     neural_stream_memory_ir_shell::choreography::UnrecordedReceipt { state, receipt }
/// }
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnrecordedReceipt {
    /// Session state after the observed delivery and any effect.
    pub(super) state: neural_stream_memory_ir_core::choreography::SessionState,
    /// Complete receipt the receipt port did not record.
    pub(super) receipt: RuntimeReceipt,
}

impl UnrecordedReceipt {
    /// Return the session state after the observed delivery and any effect.
    #[must_use]
    pub const fn state(&self) -> &neural_stream_memory_ir_core::choreography::SessionState {
        &self.state
    }

    /// Return the complete receipt the receipt port did not record.
    #[must_use]
    pub const fn receipt(&self) -> &RuntimeReceipt {
        &self.receipt
    }
}
