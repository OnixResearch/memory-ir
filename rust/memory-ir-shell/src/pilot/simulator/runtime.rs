//! Query, runtime memory, and adapter-routing ports on the shared host.

/// Scope shared by every pilot record, image, and task.
pub const SCOPE: &str = "task:pilot";

type Inferred = Result<
    neural_stream_memory_ir_core::materialization::routing::Observation,
    crate::materialization::PortFailure,
>;

/// Query fields every pilot record exposes.
pub const FIELDS: [neural_stream_memory_ir_query_core::query::Field; 2] = [
    neural_stream_memory_ir_query_core::query::Field::Identity,
    neural_stream_memory_ir_query_core::query::Field::Metadata,
];

/// Project one visible artifact into a query record.
///
/// # Errors
///
/// Returns a fixture error when the frozen scope text is invalid.
pub fn record(
    artifact: &neural_stream_memory_ir_store_core::store::ArtifactRecord,
) -> Result<neural_stream_memory_ir_query_core::query::Record, super::super::Error> {
    debug_assert!(!super::super::is_zero(artifact.content_identity));
    let family = if artifact.is_evidence {
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence
    } else {
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim
    };
    let record = neural_stream_memory_ir_query_core::query::Record {
        artifact_id: artifact.artifact_id.clone(),
        content_identity: artifact.content_identity,
        family,
        scope: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("scope", SCOPE)
            .map_err(|_error| super::super::Error::Fixture("scope text"))?,
        valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
            from: Some(50),
            until: Some(250),
        },
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
        sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
        available_fields: FIELDS.to_vec(),
    };
    debug_assert!(record.valid_time.from < record.valid_time.until);
    Ok(record)
}

impl crate::query::RepositoryPort for super::Host {
    fn authoritative_scan(
        &mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
    ) -> Result<crate::query::ScanObservation, crate::query::OperationFailure> {
        if plan.epoch != self.state.active_epoch.identity() {
            return Err(crate::query::OperationFailure::ObservationMismatch);
        }
        let records = self
            .active_artifacts()
            .iter()
            .map(record)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_error| crate::query::OperationFailure::Fixture)?;
        debug_assert_eq!(plan.epoch, self.state.active_epoch.identity());
        debug_assert!(
            records.iter().all(|found| found.status
                == neural_stream_memory_ir_contracts_core::ArtifactStatus::Active)
        );
        self.effects.memory_read_count = self.effects.memory_read_count.saturating_add(1);
        self.charge();
        Ok(crate::query::ScanObservation {
            binding: neural_stream_memory_ir_query_core::query::Binding::from_plan(plan),
            records,
            adapter_identity: super::super::wiring::adapter_identity(
                super::super::wiring::ADAPTERS[1].1,
            ),
            complete: true,
        })
    }

    fn accelerated_scan(
        &mut self,
        _plan: &neural_stream_memory_ir_query_core::query::Plan,
        _kind: neural_stream_memory_ir_query_core::query::Kind,
    ) -> Result<Option<crate::query::ScanObservation>, crate::query::OperationFailure> {
        Ok(None)
    }
}

impl crate::query::ReceiptPort for super::Host {
    fn record(
        &mut self,
        receipt: &crate::query::Receipt,
    ) -> Result<(), crate::query::OperationFailure> {
        self.query_receipts.push(receipt.clone());
        Ok(())
    }
}

impl crate::coordinator::MemoryPort for super::Host {
    fn observe(
        &mut self,
        observed_at: i64,
    ) -> neural_stream_memory_ir_core::coordinator::EpochObservation {
        neural_stream_memory_ir_core::coordinator::EpochObservation {
            repository_epoch: self.state.active_epoch.identity(),
            policy_epoch: self.policy_epoch,
            observed_at,
        }
    }

    fn read(
        &mut self,
        request: crate::coordinator::ReadRequest,
    ) -> Result<crate::coordinator::ReadObservation, &'static str> {
        Ok(self.observe_read(request))
    }
}

impl crate::materialization::routing::ContextPort for super::Host {
    fn current_context(
        &mut self,
        _scope: neural_stream_memory_ir_core::materialization::routing::Scope,
    ) -> Result<crate::materialization::routing::Facts, crate::materialization::PortFailure> {
        let mut facts = self
            .routing
            .clone()
            .ok_or(crate::materialization::PortFailure::Unavailable)?;
        facts.evidence.fenced = self.quiescence.fenced() > 0;
        Ok(facts)
    }
}

impl crate::materialization::routing::InferencePort for super::Host {
    fn infer(
        &mut self,
        permit: neural_stream_memory_ir_core::materialization::routing::Permit,
    ) -> Inferred {
        Ok(self.observe_inference(permit))
    }
}

impl super::Host {
    /// Read one subject from the active epoch; invisible subjects read as the zero identity.
    pub(super) fn observe_read(
        &mut self,
        request: crate::coordinator::ReadRequest,
    ) -> crate::coordinator::ReadObservation {
        let is_visible = self
            .active_artifacts()
            .iter()
            .any(|artifact| artifact.content_identity == request.subject);
        self.effects.memory_read_count = self.effects.memory_read_count.saturating_add(1);
        self.charge();
        crate::coordinator::ReadObservation {
            subject: request.subject,
            content: if is_visible {
                request.subject
            } else {
                super::super::id(0)
            },
            epoch: request.epoch,
        }
    }

    /// Observe one admitted adapter or fallback inference; an outside-world effect.
    pub(super) fn observe_inference(
        &mut self,
        permit: neural_stream_memory_ir_core::materialization::routing::Permit,
    ) -> neural_stream_memory_ir_core::materialization::routing::Observation {
        self.effects.inference_count = self.effects.inference_count.saturating_add(1);
        self.charge();
        let target = match permit.target() {
            neural_stream_memory_ir_core::materialization::routing::Target::Adapter(_) => 0x39,
            neural_stream_memory_ir_core::materialization::routing::Target::Fallback(_) => 0x3A,
        };
        neural_stream_memory_ir_core::materialization::routing::Observation {
            permit,
            receipt: super::super::bind(
                "neural-stream.pilot-inference-receipt.v1",
                &[permit.decision(), super::super::id(target)],
            ),
            candidate: super::super::id(target),
            admitted_at: permit.not_before(),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    // Evidence artifacts remain evidence-family query records.
    fn record_preserves_evidence_family() -> Result<(), crate::pilot::Error> {
        let artifact = super::super::persistence::artifact("evidence-test", 0x31, true)?;
        let record = super::record(&artifact)?;
        assert_eq!(
            record.family,
            neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence
        );
        Ok(())
    }

    #[test]
    // Query and coordinator reads are all included in the observed memory-read count.
    fn runtime_counts_query_and_coordinator_reads() -> Result<(), crate::pilot::Error> {
        let mut root = crate::pilot::compose(&crate::pilot::declaration())?;
        let run = crate::pilot::run_until(
            &mut root,
            crate::pilot::Control::None,
            neural_stream_memory_ir_core::pilot::Stage::Runtime,
        )?;
        let runtime = run
            .rows
            .iter()
            .find(|row| row.stage == "Runtime")
            .ok_or(crate::pilot::Error::Fixture("runtime stage row"))?;
        let read_count = runtime
            .detail
            .strip_prefix("reads=")
            .and_then(|detail| detail.split_whitespace().next())
            .ok_or(crate::pilot::Error::Fixture("runtime read count"))?
            .parse::<usize>()
            .map_err(|_error| crate::pilot::Error::Fixture("runtime read count"))?;
        assert_eq!(root.host.effects.memory_read_count as usize, 1 + read_count);
        Ok(())
    }

    #[test]
    // An authoritative query receipt is retained after the scan succeeds.
    fn authoritative_query_records_its_receipt() -> Result<(), crate::pilot::Error> {
        let mut root = crate::pilot::compose(&crate::pilot::declaration())?;
        let _run = crate::pilot::run_until(
            &mut root,
            crate::pilot::Control::None,
            neural_stream_memory_ir_core::pilot::Stage::Query,
        )?;
        assert_eq!(root.host.query_receipts.len(), 1);
        Ok(())
    }
}
