//! Controlled observability collector, runbook console, and receipt ledger fakes.

/// Fake observability collector holding every exported record.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Collector {
    /// Exported records in order.
    pub exports: Vec<neural_stream_memory_ir_core::operations::Export>,
    /// Incident evidence bundles exported in order.
    pub bundles: Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

impl super::super::interfaces::ObservationPort for Collector {
    fn export(
        &mut self,
        export: &neural_stream_memory_ir_core::operations::Export,
    ) -> Result<(), crate::materialization::PortFailure> {
        self.exports.push(export.clone());
        Ok(())
    }
}

impl super::super::interfaces::OperatorActionPort for Collector {
    fn execute(
        &mut self,
        plan: &neural_stream_memory_ir_core::operations::ActionPlan,
    ) -> super::Executed {
        let request = plan.request;
        if !matches!(
            request.action,
            neural_stream_memory_ir_core::operations::Action::ExportEvidence
        ) {
            return Err(crate::materialization::PortFailure::MissingCapability);
        }
        self.bundles.push(request.subject);
        Ok(Some(neural_stream_memory_ir_core::operations::Execution {
            idempotency: request.idempotency,
            is_succeeded: true,
        }))
    }
}

/// Fake runbook console. It accepts a plan but reports execution only when
/// an operator's completion was observed.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Console {
    /// Whether the operator's completion is observed.
    pub is_completion_observed: bool,
    /// Plans handed to the console.
    pub handed_count: u32,
}

impl super::super::interfaces::OperatorActionPort for Console {
    fn execute(
        &mut self,
        plan: &neural_stream_memory_ir_core::operations::ActionPlan,
    ) -> super::Executed {
        self.handed_count = self.handed_count.saturating_add(1);
        if !self.is_completion_observed {
            return Ok(None);
        }
        Ok(Some(neural_stream_memory_ir_core::operations::Execution {
            idempotency: plan.request.idempotency,
            is_succeeded: true,
        }))
    }
}

/// Fake operator receipt ledger.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Ledger {
    /// Admitted requests and their receipts in order: each request's
    /// `Planned` receipt, recorded before its port ran, then any settled one.
    pub entries: Vec<(
        neural_stream_memory_ir_core::operations::ActionRequest,
        super::super::interfaces::ActionReceipt,
    )>,
}

impl super::super::interfaces::ReceiptPort for Ledger {
    fn admitted(&mut self) -> super::Admitted {
        Ok(self.entries.iter().map(|entry| entry.0).collect())
    }

    fn record(
        &mut self,
        request: &neural_stream_memory_ir_core::operations::ActionRequest,
        receipt: &super::super::interfaces::ActionReceipt,
    ) -> Result<(), crate::materialization::PortFailure> {
        self.entries.push((*request, receipt.clone()));
        Ok(())
    }
}
