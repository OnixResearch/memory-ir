//! Operator-action adapters bridging admitted incident plans to the archived
//! recovery contract and the rollout port.
//!
//! Each bridge reports success only from an observation: a fence the adapter
//! saw hold, a restore the recovery contract recorded as published, or an
//! active-pointer switch observed at the verified predecessor. Before its port
//! runs, each refuses another action, and a subject other than its own target:
//! the fenced writer, the restored backup, or the release rolled back from.

/// Fence the repository writer through the recovery fencing port.
#[derive(Debug)]
pub struct FencingAction<'port> {
    /// Fencing adapter.
    pub fencer: &'port mut super::super::fakes::Fencer,
    /// Writer that must stop accepting writes.
    pub writer: neural_stream_memory_ir_core::recovery::WriterIdentity,
    /// Observation retained for the report.
    pub observation: Option<crate::recovery::FencingObservation>,
}

impl super::super::interfaces::OperatorActionPort for FencingAction<'_> {
    fn execute(
        &mut self,
        plan: &neural_stream_memory_ir_core::operations::ActionPlan,
    ) -> Result<
        Option<neural_stream_memory_ir_core::operations::Execution>,
        crate::materialization::PortFailure,
    > {
        let is_fence = matches!(
            plan.request.action,
            neural_stream_memory_ir_core::operations::Action::FenceWriter
        );
        if !is_fence || plan.request.subject != self.writer.content_identity() {
            return Err(crate::materialization::PortFailure::MissingCapability);
        }
        let observation =
            crate::recovery::FencingPort::fence_writer(&mut *self.fencer, self.writer)?;
        let is_fenced = observation.is_fenced && observation.writer == self.writer;
        self.observation = Some(observation);
        Ok(Some(neural_stream_memory_ir_core::operations::Execution {
            idempotency: plan.request.idempotency,
            is_succeeded: is_fenced,
        }))
    }
}

/// Restore through the archived isolated-restore flow.
///
/// A restore whose recovery receipt the host did not record already ran and
/// may have published, so it is never run again: the bridge records the
/// carried receipt with [`crate::recovery::record_unrecorded`] and settles
/// from it. When that fails too, the receipt is kept in `unrecorded` and the
/// action stays a plan; the next call records the kept receipt before
/// anything else runs, so a later request never restores again.
#[derive(Debug)]
pub struct RestoreAction<'port> {
    /// Restore host.
    pub restorer: &'port mut super::super::fakes::Restorer,
    /// Exact recovery request.
    pub request: crate::recovery::RestoreRequest,
    /// Recovery receipt retained for the report.
    pub receipt: Option<crate::recovery::Receipt>,
    /// Sealed receipt of a restore that ran but that the host recorded neither
    /// time. The next call records it first; a caller may also record it with
    /// [`crate::recovery::record_unrecorded`].
    pub unrecorded: Option<crate::recovery::Unrecorded>,
}

impl super::super::interfaces::OperatorActionPort for RestoreAction<'_> {
    fn execute(
        &mut self,
        plan: &neural_stream_memory_ir_core::operations::ActionPlan,
    ) -> Result<
        Option<neural_stream_memory_ir_core::operations::Execution>,
        crate::materialization::PortFailure,
    > {
        let is_restore = matches!(
            plan.request.action,
            neural_stream_memory_ir_core::operations::Action::Restore
        );
        let backup = self.request.backup_identity.content_identity();
        if !is_restore || plan.request.subject != backup {
            return Err(crate::materialization::PortFailure::MissingCapability);
        }
        // A kept receipt names a restore that already ran: it is recorded
        // before anything runs, so no later request stages or publishes again.
        let outcome = if let Some(kept) = self.unrecorded.take() {
            self.record(kept)?
        } else {
            match crate::recovery::execute_restore(&mut *self.restorer, self.request.clone()) {
                Ok(outcome) => outcome,
                Err(crate::recovery::Failure::Unrecorded(unrecorded)) => self.record(unrecorded)?,
                Err(_failure) => return Err(crate::materialization::PortFailure::Unavailable),
            }
        };
        let (crate::recovery::Outcome::Replay(receipt)
        | crate::recovery::Outcome::Observed(receipt)) = outcome;
        let is_published = matches!(receipt.status, crate::recovery::Status::RestorePublished);
        self.receipt = Some(*receipt);
        Ok(Some(neural_stream_memory_ir_core::operations::Execution {
            idempotency: plan.request.idempotency,
            is_succeeded: is_published,
        }))
    }
}

impl RestoreAction<'_> {
    /// Record the carried receipt of a restore that already ran, or keep it.
    fn record(
        &mut self,
        unrecorded: crate::recovery::Unrecorded,
    ) -> Result<crate::recovery::Outcome, crate::materialization::PortFailure> {
        match crate::recovery::record_unrecorded(&mut *self.restorer, unrecorded) {
            Ok(outcome) => Ok(outcome),
            Err(
                crate::recovery::Failure::Unrecorded(kept)
                | crate::recovery::Failure::ConflictingReceipt(kept),
            ) => {
                self.unrecorded = Some(kept);
                Err(crate::materialization::PortFailure::Unavailable)
            }
            Err(_failure) => Err(crate::materialization::PortFailure::Unavailable),
        }
    }
}

/// Roll back to the verified predecessor through the rollout port.
#[derive(Debug)]
pub struct RollbackAction<'port> {
    /// Traffic control plane.
    pub switchboard: &'port mut super::super::fakes::Switchboard,
    /// Core-admitted rollback plan.
    pub plan: neural_stream_memory_ir_core::operations::RollbackPlan,
    /// Observed routes retained for the report.
    pub routes: Option<neural_stream_memory_ir_core::operations::Routes>,
}

impl super::super::interfaces::OperatorActionPort for RollbackAction<'_> {
    fn execute(
        &mut self,
        plan: &neural_stream_memory_ir_core::operations::ActionPlan,
    ) -> Result<
        Option<neural_stream_memory_ir_core::operations::Execution>,
        crate::materialization::PortFailure,
    > {
        let is_rollback = matches!(
            plan.request.action,
            neural_stream_memory_ir_core::operations::Action::Rollback
        );
        if !is_rollback || plan.request.subject != self.plan.from {
            return Err(crate::materialization::PortFailure::MissingCapability);
        }
        let observed = super::super::interfaces::RolloutPort::switch_active(
            &mut *self.switchboard,
            self.plan.to,
        )?;
        let settled =
            neural_stream_memory_ir_core::operations::settle_rollback(self.plan, observed);
        let routes =
            super::super::interfaces::RolloutPort::apply_routes(&mut *self.switchboard, settled)?;
        self.routes = Some(routes);
        Ok(Some(neural_stream_memory_ir_core::operations::Execution {
            idempotency: plan.request.idempotency,
            is_succeeded: routes.active == self.plan.to && routes.is_serving,
        }))
    }
}
