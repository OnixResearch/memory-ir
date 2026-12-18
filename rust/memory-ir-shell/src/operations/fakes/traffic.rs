//! Controlled route, canary, and repository-writer fakes.

/// Fake traffic control plane: canary observations and route state.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Switchboard {
    /// Current observed routes.
    pub routes: neural_stream_memory_ir_core::operations::Routes,
    /// Canary observations available per release.
    pub canaries: Vec<neural_stream_memory_ir_core::operations::Canary>,
    /// Whether the next active-pointer switch is interrupted before observation.
    pub is_switch_interrupted: bool,
    /// Active-pointer switch requests received.
    pub switch_count: u32,
}

impl super::super::interfaces::RolloutPort for Switchboard {
    fn canary(
        &mut self,
        release: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<neural_stream_memory_ir_core::operations::Canary, crate::materialization::PortFailure>
    {
        self.canaries
            .iter()
            .find(|row| row.release.eq(&release))
            .cloned()
            .ok_or(crate::materialization::PortFailure::Unavailable)
    }

    fn switch_active(
        &mut self,
        target: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> super::Switched {
        self.switch_count = self.switch_count.saturating_add(1);
        if self.is_switch_interrupted {
            return Ok(None);
        }
        self.routes.active = target;
        Ok(Some(target))
    }

    fn apply_routes(
        &mut self,
        routes: neural_stream_memory_ir_core::operations::Routes,
    ) -> Result<neural_stream_memory_ir_core::operations::Routes, crate::materialization::PortFailure>
    {
        self.routes = routes;
        Ok(self.routes)
    }
}

impl super::super::interfaces::OperatorActionPort for Switchboard {
    fn execute(
        &mut self,
        plan: &neural_stream_memory_ir_core::operations::ActionPlan,
    ) -> super::Executed {
        let request = plan.request;
        let is_disable = matches!(
            request.action,
            neural_stream_memory_ir_core::operations::Action::DisableRoute
        );
        if !is_disable || self.routes.canary.ne(&Some(request.subject)) {
            return Err(crate::materialization::PortFailure::MissingCapability);
        }
        self.routes = neural_stream_memory_ir_core::operations::disable_route(self.routes);
        Ok(Some(neural_stream_memory_ir_core::operations::Execution {
            idempotency: request.idempotency,
            is_succeeded: self.routes.canary.is_none(),
        }))
    }
}

/// Fake repository writer counting every repository operation it performs.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Writer {
    /// Repository operations performed.
    pub operation_count: u32,
    /// Committed subjects in order.
    pub committed: Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Quarantined evidence subjects in order.
    pub quarantined: Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

impl Writer {
    /// Commit one subject and return its identity.
    pub fn commit(
        &mut self,
        subject: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.operation_count = self.operation_count.saturating_add(1);
        self.committed.push(subject);
        subject
    }
}

impl super::super::interfaces::OperatorActionPort for Writer {
    fn execute(
        &mut self,
        plan: &neural_stream_memory_ir_core::operations::ActionPlan,
    ) -> super::Executed {
        let request = plan.request;
        if !matches!(
            request.action,
            neural_stream_memory_ir_core::operations::Action::Quarantine
        ) {
            return Err(crate::materialization::PortFailure::MissingCapability);
        }
        self.operation_count = self.operation_count.saturating_add(1);
        self.quarantined.push(request.subject);
        Ok(Some(neural_stream_memory_ir_core::operations::Execution {
            idempotency: request.idempotency,
            is_succeeded: true,
        }))
    }
}
