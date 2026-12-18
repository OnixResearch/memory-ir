#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Mode {
    Exact,
    Missing,
    Partial,
    Stale,
    Duplicate,
    Corrupt,
}

pub(super) struct Harness {
    pub(super) mode: Mode,
    pub(super) base_calls: u32,
    pub(super) accelerator_calls: u32,
    pub(super) receipts: Vec<super::super::evidence::Receipt>,
}

impl Harness {
    pub(super) const fn new(mode: Mode) -> Self {
        Self {
            mode,
            base_calls: 0,
            accelerator_calls: 0,
            receipts: Vec::new(),
        }
    }
}

impl super::super::ports::RepositoryPort for Harness {
    fn authoritative_scan(
        &mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
    ) -> Result<super::super::ports::ScanObservation, super::super::issue::OperationFailure> {
        let _plan_observation = Vec::from([plan.epoch]);
        self.base_calls = self.base_calls.saturating_add(1);
        Ok(super::super::ports::ScanObservation {
            binding: neural_stream_memory_ir_query_core::query::Binding::from_plan(plan),
            records: super::sample::records()?,
            adapter_identity: super::sample::identity(60),
            complete: true,
        })
    }

    fn accelerated_scan(
        &mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
        _kind: neural_stream_memory_ir_query_core::query::Kind,
    ) -> Result<Option<super::super::ports::ScanObservation>, super::super::issue::OperationFailure>
    {
        let _plan_observation = Vec::from([plan.epoch]);
        self.accelerator_calls = self.accelerator_calls.saturating_add(1);
        if self.mode == Mode::Missing {
            return Ok(None);
        }
        let mut records = super::sample::records()?;
        let mut binding = neural_stream_memory_ir_query_core::query::Binding::from_plan(plan);
        let mut adapter_identity = super::sample::identity(61);
        if self.mode == Mode::Partial {
            records.pop();
        } else if self.mode == Mode::Stale {
            binding.epoch = super::sample::epoch(99);
        } else if self.mode == Mode::Duplicate {
            records.push(records[0].clone());
        } else if self.mode == Mode::Corrupt {
            adapter_identity = super::sample::identity(0);
        }
        Ok(Some(super::super::ports::ScanObservation {
            binding,
            records,
            adapter_identity,
            complete: true,
        }))
    }
}

impl super::super::ports::ReceiptPort for Harness {
    fn record(
        &mut self,
        receipt: &super::super::evidence::Receipt,
    ) -> Result<(), super::super::issue::OperationFailure> {
        self.receipts.push(receipt.clone());
        Ok(())
    }
}
