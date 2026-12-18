/// One cost component. Unknown costs stay unknown and never become zero.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Cost {
    /// Measured integer cost.
    Known(u64),
    /// Not measured.
    Unknown,
}

/// Complete declared cost scope of one arm.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CostScope {
    /// Rendering and bounding the views.
    pub view_preparation: Cost,
    /// Policy training or adaptation.
    pub policy_adaptation: Cost,
    /// Proposal generation, including executed recurrent work.
    pub proposal_generation: Cost,
    /// Admitted memory access charged against the integer budget.
    pub memory_access: Cost,
    /// Deterministic decode and admission.
    pub verification: Cost,
    /// Evaluation harness work.
    pub evaluation: Cost,
}

impl CostScope {
    /// Total cost: unknown when any component is unknown.
    pub fn total(&self) -> Result<Cost, super::super::Error> {
        let components = [
            self.view_preparation,
            self.policy_adaptation,
            self.proposal_generation,
            self.memory_access,
            self.verification,
            self.evaluation,
        ];
        let mut total = 0_u64;
        for component in components {
            let Cost::Known(value) = component else {
                return Ok(Cost::Unknown);
            };
            total = total
                .checked_add(value)
                .ok_or(super::super::Error::CostOverflow)?;
        }
        Ok(Cost::Known(total))
    }
}

/// Executed recurrent work and whether any adaptive-compute saving is proven.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecurrentCost {
    /// Truthful work account.
    pub account: crate::looped::WorkAccount,
    /// Generation cost from executed, never selected, depth.
    pub generation: Cost,
    /// True only when a runtime trace proves later steps did not execute.
    pub has_adaptive_saving: bool,
}

/// Charge recurrent generation for executed work, not the selected intermediate step.
///
/// Executed work never reads as free:
/// [`account_work`](crate::looped::account_work) refuses a model with no
/// decoder layers as
/// [`looped::Error::DepthOutOfRange`](crate::looped::Error::DepthOutOfRange).
pub fn recurrent_cost(
    trace: &crate::looped::StepTrace,
    layers: u16,
) -> Result<RecurrentCost, crate::looped::Error> {
    let account = crate::looped::account_work(trace, layers)?;
    debug_assert!(account.block_applications_per_token > 0);
    debug_assert!(account.selected_step <= account.executed_steps);
    debug_assert!(account.is_early_termination || account.saved_steps == 0);
    Ok(RecurrentCost {
        account,
        generation: Cost::Known(u64::from(account.block_applications_per_token)),
        has_adaptive_saving: account.is_early_termination && account.saved_steps > 0,
    })
}
