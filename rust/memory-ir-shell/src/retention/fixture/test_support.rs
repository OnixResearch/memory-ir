//! Narrow accessors for retention fixtures used by sibling unit tests.

/// Return the standard retention request facts.
pub(in crate::retention) fn request()
-> Result<neural_stream_memory_ir_core::retention::Request, crate::retention::Failure> {
    super::sample::request()
}

/// Wrap request facts in a shell request.
pub(in crate::retention) fn application(
    facts: neural_stream_memory_ir_core::retention::Request,
    identity: u8,
) -> super::super::flow::Request {
    super::sample::application(facts, identity)
}

/// Return one pending dependent used to exercise remediation.
pub(in crate::retention) fn pending_dependent()
-> Result<neural_stream_memory_ir_core::retention::Dependent, crate::retention::Failure> {
    super::sample::dependent(
        "artifact:image:task",
        neural_stream_memory_ir_core::retention::DependentState::Pending,
    )
}

/// Return one dependent left unresolved by a recorded policy approval.
pub(in crate::retention) fn approved_dependent(
    approval: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<neural_stream_memory_ir_core::retention::Dependent, crate::retention::Failure> {
    super::sample::dependent(
        "artifact:image:task",
        neural_stream_memory_ir_core::retention::DependentState::ApprovedUnresolved { approval },
    )
}

/// Return one active derivative used to exercise remediation.
pub(in crate::retention) const fn active_derivative(
    identity: u8,
) -> neural_stream_memory_ir_core::retention::Derivative {
    super::sample::derivative(
        identity,
        neural_stream_memory_ir_core::retention::DerivativeState::RoutingActive,
    )
}

/// Return one route-disabled derivative used to test purge accounting.
pub(in crate::retention) const fn disabled_derivative(
    identity: u8,
) -> neural_stream_memory_ir_core::retention::Derivative {
    super::sample::derivative(
        identity,
        neural_stream_memory_ir_core::retention::DerivativeState::RoutingDisabled,
    )
}

/// Return the active hold and its authorized release used by withdrawal tests.
pub(in crate::retention) fn releasable_hold() -> (
    neural_stream_memory_ir_core::retention::Hold,
    neural_stream_memory_ir_core::retention::HoldRelease,
) {
    (
        super::sample::hold(),
        super::sample::release(super::sample::Grant::Release),
    )
}
