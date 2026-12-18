#[test]
fn protected_port_runs_only_for_an_exact_approved_plan() -> Result<(), Box<dyn std::error::Error>> {
    let mut denied_request = neural_stream_memory_ir_shell::patch::fixture::study::promotion();
    denied_request.verdict =
        neural_stream_memory_ir_core::patch::EvaluationVerdict::BaselinePreferred(
            neural_stream_memory_ir_core::patch::BaselineKind::Deterministic,
        );
    let denied = neural_stream_memory_ir_core::patch::decide_promotion(denied_request);
    let mut port = neural_stream_memory_ir_shell::patch::fixture::study::PromotionAdapter::new();
    let denied_receipt =
        neural_stream_memory_ir_shell::patch::execute_promotion(denied, &mut port)?;
    assert!(denied_receipt.denial.is_some());
    assert_eq!(port.calls(), 0);

    let approved = neural_stream_memory_ir_core::patch::decide_promotion(
        neural_stream_memory_ir_shell::patch::fixture::study::promotion(),
    );
    let approved_receipt =
        neural_stream_memory_ir_shell::patch::execute_promotion(approved, &mut port)?;
    assert!(approved_receipt.observation.is_some());
    assert_eq!(port.calls(), 1);
    Ok(())
}

#[test]
fn changed_external_observation_is_not_a_promotion_receipt() {
    let approved = neural_stream_memory_ir_core::patch::decide_promotion(
        neural_stream_memory_ir_shell::patch::fixture::study::promotion(),
    );
    let mut port = CorruptPromotion { calls: 0 };
    assert!(matches!(
        neural_stream_memory_ir_shell::patch::execute_promotion(approved, &mut port),
        Err(neural_stream_memory_ir_shell::patch::Error::PromotionObservationMismatch)
    ));
    assert_eq!(port.calls, 1);
}

// Each observed plan binding and the nonzero receipt identity are mandatory.
#[test]
fn promotion_observation_requires_each_plan_binding_and_nonzero_receipt() {
    let approved = neural_stream_memory_ir_core::patch::decide_promotion(
        neural_stream_memory_ir_shell::patch::fixture::study::promotion(),
    );
    for field in [
        ObservationDrift::Candidate,
        ObservationDrift::ParentSnapshot,
        ObservationDrift::Rollback,
        ObservationDrift::Receipt,
    ] {
        let mut port = DriftedPlanObservation { field, calls: 0 };
        let error =
            match neural_stream_memory_ir_shell::patch::execute_promotion(approved, &mut port) {
                Err(error) => error,
                Ok(_) => panic!("a changed observation must be rejected"),
            };
        assert_eq!(
            std::mem::discriminant(&error),
            std::mem::discriminant(
                &neural_stream_memory_ir_shell::patch::Error::PromotionObservationMismatch
            )
        );
        assert_eq!(port.calls, 1);
    }
}

#[derive(Clone, Copy)]
enum ObservationDrift {
    Candidate,
    ParentSnapshot,
    Rollback,
    Receipt,
}

struct DriftedPlanObservation {
    field: ObservationDrift,
    calls: u32,
}

impl neural_stream_memory_ir_shell::patch::PromotionPort for DriftedPlanObservation {
    fn promote(
        &mut self,
        plan: &neural_stream_memory_ir_core::patch::PromotionPlan,
    ) -> Result<neural_stream_memory_ir_shell::patch::PromotionObservation, &'static str> {
        self.calls = self.calls.saturating_add(1);
        let mut observation = neural_stream_memory_ir_shell::patch::PromotionObservation {
            candidate: plan.candidate,
            parent_snapshot: plan.parent_snapshot,
            rollback: plan.rollback,
            authority_decision: plan.authority_decision,
            receipt_identity: neural_stream_memory_ir_shell::patch::fixture::sample::id(99),
        };
        match self.field {
            ObservationDrift::Candidate => {
                observation.candidate =
                    neural_stream_memory_ir_core::patch::ProposalIdentity::from_content(
                        neural_stream_memory_ir_shell::patch::fixture::sample::id(0),
                    );
            }
            ObservationDrift::ParentSnapshot => {
                observation.parent_snapshot =
                    neural_stream_memory_ir_core::patch::SnapshotIdentity::from_content(
                        neural_stream_memory_ir_shell::patch::fixture::sample::id(0),
                    );
            }
            ObservationDrift::Rollback => {
                observation.rollback =
                    neural_stream_memory_ir_core::patch::RollbackIdentity::from_content(
                        neural_stream_memory_ir_shell::patch::fixture::sample::id(0),
                    );
            }
            ObservationDrift::Receipt => {
                observation.receipt_identity =
                    neural_stream_memory_ir_shell::patch::fixture::sample::id(0);
            }
        }
        Ok(observation)
    }
}

struct CorruptPromotion {
    calls: u32,
}

impl neural_stream_memory_ir_shell::patch::PromotionPort for CorruptPromotion {
    fn promote(
        &mut self,
        plan: &neural_stream_memory_ir_core::patch::PromotionPlan,
    ) -> Result<neural_stream_memory_ir_shell::patch::PromotionObservation, &'static str> {
        self.calls = self.calls.saturating_add(1);
        Ok(neural_stream_memory_ir_shell::patch::PromotionObservation {
            candidate: plan.candidate,
            parent_snapshot: plan.parent_snapshot,
            rollback: plan.rollback,
            authority_decision: neural_stream_memory_ir_shell::patch::fixture::sample::id(88),
            receipt_identity: neural_stream_memory_ir_shell::patch::fixture::sample::id(99),
        })
    }
}
