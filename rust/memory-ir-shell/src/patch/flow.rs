/// Complete shell input before a proposer adapter is called.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompileInput {
    /// Common bounded model request.
    pub model_request: neural_stream_memory_ir_core::patch::ModelRequest,
    /// Closed epoch.
    pub closed_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Boundary close time.
    pub boundary_closed_at: i64,
    /// Current shell-observed time.
    pub current_time: i64,
    /// Frozen untrusted note buffer.
    pub notes: Vec<neural_stream_memory_ir_core::patch::BufferedNote>,
    /// Deterministic validation facts.
    pub validation: neural_stream_memory_ir_core::patch::ValidationContext,
}

/// Call one replaceable proposer and route its output through the pure core.
///
/// The frozen facts no proposal can change are checked by the core's
/// `validate_frozen_inputs` before the proposer is called, so an open
/// boundary, a request parent or context clock that is not the closed
/// epoch's, an invalid note buffer, unusable proposal authority or a repeated
/// context fact is refused with the core's error and the proposer never runs.
/// A proposal with more operations than the admitted request's
/// `operation_limit` is refused with `Error::OperationLimitExceeded` before
/// consolidation, since no core function sees both the request and the draft.
/// An operation whose target names a family outside the request's
/// `available_families` is likewise refused before consolidation, with
/// `Error::TargetFamilyUnavailable`.
pub fn compile(
    port: &mut impl super::ProposalPort,
    input: CompileInput,
) -> Result<neural_stream_memory_ir_core::patch::ValidationPlan, super::Error> {
    let model_request =
        neural_stream_memory_ir_core::patch::admit_model_request(input.model_request)?;
    neural_stream_memory_ir_core::patch::validate_frozen_inputs(
        model_request.parent_epoch,
        input.closed_epoch,
        input.boundary_closed_at,
        input.current_time,
        &input.notes,
        &input.validation,
    )?;
    let proposal = port
        .propose(&model_request)
        .map_err(super::Error::ProposalAdapter)?;
    if proposal.family != model_request.family {
        return Err(super::Error::FamilyMismatch);
    }
    if proposal.parent_epoch != model_request.parent_epoch {
        return Err(super::Error::ParentMismatch);
    }
    let operation_count = neural_stream_memory_ir_contracts_core::ItemCount::from_items(
        u64::try_from(proposal.operations.len())
            .map_err(|_| super::Error::OperationLimitExceeded)?,
    );
    if operation_count > model_request.operation_limit {
        return Err(super::Error::OperationLimitExceeded);
    }
    let is_family_unavailable = proposal.operations.iter().any(|operation| {
        target_family(operation.target)
            .is_some_and(|family| !model_request.available_families.contains(&family))
    });
    if is_family_unavailable {
        return Err(super::Error::TargetFamilyUnavailable);
    }
    let plan = neural_stream_memory_ir_core::patch::consolidate(
        neural_stream_memory_ir_core::patch::ConsolidationRequest {
            closed_epoch: input.closed_epoch,
            boundary_closed_at: input.boundary_closed_at,
            current_time: input.current_time,
            notes: input.notes,
            proposal,
            validation: input.validation,
        },
    )?;
    debug_assert!(!plan.transaction_begun);
    debug_assert!(!plan.candidate.has_promotion_authority());
    Ok(plan)
}

// Every selector except `None` names the family it targets, including the broad
// selection that the core refuses as inexact.
const fn target_family(
    target: neural_stream_memory_ir_core::patch::TargetSelector,
) -> Option<neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily> {
    match target {
        neural_stream_memory_ir_core::patch::TargetSelector::None => None,
        neural_stream_memory_ir_core::patch::TargetSelector::Exact { family, .. }
        | neural_stream_memory_ir_core::patch::TargetSelector::DeclaredNew { family, .. }
        | neural_stream_memory_ir_core::patch::TargetSelector::AllRelated { family } => {
            Some(family)
        }
    }
}

/// Bounded shell receipt for an external promotion attempt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExecutionReceipt {
    /// Core denial when no port was called.
    pub denial: Option<neural_stream_memory_ir_core::patch::PromotionDenial>,
    /// Observed external promotion when a port was called.
    pub observation: Option<super::PromotionObservation>,
}

/// Execute only a core-approved promotion plan and validate the observation.
pub fn execute_promotion(
    decision: neural_stream_memory_ir_core::patch::PromotionDecision,
    port: &mut impl super::PromotionPort,
) -> Result<ExecutionReceipt, super::Error> {
    if let Some(reason) = decision.denial() {
        return Ok(ExecutionReceipt {
            denial: Some(reason),
            observation: None,
        });
    }
    let plan = decision
        .plan()
        .ok_or(super::Error::PromotionObservationMismatch)?;
    execute_plan(plan, port)
}

fn execute_plan(
    plan: neural_stream_memory_ir_core::patch::PromotionPlan,
    port: &mut impl super::PromotionPort,
) -> Result<ExecutionReceipt, super::Error> {
    let observation = port
        .promote(&plan)
        .map_err(super::Error::PromotionAdapter)?;
    validate_observation(&plan, observation)?;
    Ok(ExecutionReceipt {
        denial: None,
        observation: Some(observation),
    })
}

pub fn validate_observation(
    plan: &neural_stream_memory_ir_core::patch::PromotionPlan,
    observation: super::PromotionObservation,
) -> Result<(), super::Error> {
    let is_plan_match = observation.candidate == plan.candidate
        && observation.parent_snapshot == plan.parent_snapshot
        && observation.rollback == plan.rollback;
    let is_authority_match = observation.authority_decision == plan.authority_decision;
    let is_receipt_valid = observation.receipt_identity.digest_bytes() != [0; 32];
    if !is_plan_match || !is_authority_match || !is_receipt_valid {
        return Err(super::Error::PromotionObservationMismatch);
    }
    Ok(())
}
