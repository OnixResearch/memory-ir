//! Protected-effect, traffic, observation, and incident-action flows.
//!
//! Every incident action passes core admission (role, reason, idempotency,
//! current authority) before any port runs, and settles only against an
//! observed execution. A port failure or an absent observation leaves the
//! action a plan. The admitted request is recorded with its `Planned` receipt
//! before its port runs, so a retry is replayed rather than run again, even
//! when the settled receipt cannot be recorded.

mod bridges;
mod signing;
mod telemetry;
mod traffic;

pub use bridges::{FencingAction, RestoreAction, RollbackAction};
pub use signing::{Protected, Protection, protect};
pub use telemetry::{Emitted, emit};
pub use traffic::{Candidate, Expanded, expand, join_all};

/// Result of one incident action.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Acted {
    /// Core admission denied the action; no port ran.
    Denied(neural_stream_memory_ir_core::operations::ActionDenial),
    /// An identical request is already recorded; no port ran in this call. Its
    /// recorded standing may still be `Planned`.
    Replayed,
    /// The action was admitted, handed to its port, and settled.
    Settled {
        /// Settled standing.
        standing: neural_stream_memory_ir_core::operations::Standing,
        /// Recorded operator receipt.
        receipt: Box<super::interfaces::ActionReceipt>,
    },
}

impl Acted {
    /// Return the settled standing, when the action was settled.
    #[must_use]
    pub const fn standing(&self) -> Option<neural_stream_memory_ir_core::operations::Standing> {
        if let Self::Settled { standing, .. } = self {
            Some(*standing)
        } else {
            None
        }
    }
}

/// A settled incident action whose receipt the receipt port did not record.
///
/// The action's port already ran, and the request is recorded with its
/// `Planned` receipt. [`record_settled`] records its receipt without running
/// the port again. Only [`act`] builds one, so a caller cannot hand
/// `record_settled` a settlement no admitted action produced.
///
/// ```compile_fail
/// fn forge(
///     request: neural_stream_memory_ir_core::operations::ActionRequest,
///     receipt: neural_stream_memory_ir_shell::operations::ActionReceipt,
/// ) -> neural_stream_memory_ir_shell::operations::UnrecordedReceipt {
///     neural_stream_memory_ir_shell::operations::UnrecordedReceipt {
///         request,
///         standing: neural_stream_memory_ir_core::operations::Standing::Executed,
///         receipt,
///     }
/// }
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnrecordedReceipt {
    /// Admitted request.
    request: neural_stream_memory_ir_core::operations::ActionRequest,
    /// Settled standing.
    standing: neural_stream_memory_ir_core::operations::Standing,
    /// Settled operator receipt the receipt port did not record.
    receipt: super::interfaces::ActionReceipt,
}

impl UnrecordedReceipt {
    /// Return the admitted request.
    #[must_use]
    pub const fn request(&self) -> &neural_stream_memory_ir_core::operations::ActionRequest {
        &self.request
    }

    /// Return the settled standing.
    #[must_use]
    pub const fn standing(&self) -> neural_stream_memory_ir_core::operations::Standing {
        self.standing
    }

    /// Return the settled operator receipt the receipt port did not record.
    #[must_use]
    pub const fn receipt(&self) -> &super::interfaces::ActionReceipt {
        &self.receipt
    }
}

/// Reviewed operator capabilities and current authority for one action.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Desk {
    /// Reviewed capabilities.
    pub capabilities: Vec<neural_stream_memory_ir_core::operations::Capability>,
    /// Current authority epoch.
    pub authority_epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

// r[impl memory_operations.incidents]
/// Admit, record, execute, settle, and record one incident action.
///
/// The admitted request is recorded with its `Planned` receipt before its
/// port runs, so an identical retry is replayed and never runs the port
/// again. An `Executed` or `Failed` settlement is then recorded too; an
/// action that stays a plan already has its receipt.
///
/// # Errors
///
/// Returns a receipt-port failure before the action's port runs, an encoding
/// failure, or [`super::Error::ReceiptUnrecorded`] when the port ran but its
/// settled receipt was not recorded; [`record_settled`] records that payload.
/// If a failed `Planned` write actually landed, the request is recorded as a
/// plan: later calls return [`Acted::Replayed`] and the port never runs.
pub fn act(
    desk: &Desk,
    request: &neural_stream_memory_ir_core::operations::ActionRequest,
    port: &mut impl super::interfaces::OperatorActionPort,
    receipts: &mut impl super::interfaces::ReceiptPort,
) -> Result<Acted, super::Error> {
    let admitted = receipts.admitted().map_err(super::Error::Port)?;
    let roster = neural_stream_memory_ir_core::operations::Roster {
        capabilities: desk.capabilities.clone(),
        authority_epoch: desk.authority_epoch,
        admitted,
    };
    let plan = match neural_stream_memory_ir_core::operations::admit_action(&roster, request) {
        Ok(plan) => plan,
        Err(denial) => return Ok(Acted::Denied(denial)),
    };
    if plan.is_replay {
        return Ok(Acted::Replayed);
    }
    let planned = receipt(
        request,
        neural_stream_memory_ir_core::operations::Standing::Planned,
    )?;
    receipts
        .record(request, &planned)
        .map_err(super::Error::Port)?;
    let observed = port.execute(&plan).ok().flatten();
    let standing = neural_stream_memory_ir_core::operations::settle(&plan, observed);
    debug_assert!(!plan.is_replay);
    if standing == neural_stream_memory_ir_core::operations::Standing::Planned {
        return Ok(Acted::Settled {
            standing,
            receipt: Box::new(planned),
        });
    }
    let receipt = receipt(request, standing)?;
    debug_assert_eq!(receipt.receipt_blake3.len(), 64);
    record_settled(
        receipts,
        UnrecordedReceipt {
            request: *request,
            standing,
            receipt,
        },
    )
}

/// Record a settled receipt that [`act`] could not record.
///
/// Pass the payload of [`super::Error::ReceiptUnrecorded`]. Only the receipt
/// port runs, never the action's port, and success returns the result the
/// failed call would have returned.
///
/// # Errors
///
/// Returns [`super::Error::ReceiptUnrecorded`] with the same payload when the
/// receipt port fails again.
pub fn record_settled(
    receipts: &mut impl super::interfaces::ReceiptPort,
    settled: UnrecordedReceipt,
) -> Result<Acted, super::Error> {
    if receipts.record(&settled.request, &settled.receipt).is_err() {
        return Err(super::Error::ReceiptUnrecorded(Box::new(settled)));
    }
    Ok(Acted::Settled {
        standing: settled.standing,
        receipt: Box::new(settled.receipt),
    })
}

/// Build one self-bound operator receipt.
fn receipt(
    request: &neural_stream_memory_ir_core::operations::ActionRequest,
    standing: neural_stream_memory_ir_core::operations::Standing,
) -> Result<super::interfaces::ActionReceipt, super::Error> {
    let mut receipt = super::interfaces::ActionReceipt {
        action: super::label(&request.action),
        role: super::label(&request.role),
        subject_blake3: super::hex(request.subject),
        operator_blake3: super::hex(request.operator),
        reason_blake3: super::hex(request.reason),
        idempotency_blake3: super::hex(request.idempotency),
        authority_epoch_blake3: super::hex(request.authority_epoch),
        standing: super::label(&standing),
        is_replay: false,
        receipt_blake3: String::new(),
    };
    receipt.receipt_blake3 = super::digest(&receipt)?;
    Ok(receipt)
}
