//! Port implementations for independently observed retention effects.

use crate::retention::ports::{
    DisablePort, ReceiptPort, RemovalPort, RouteFencePort, WithdrawalPort,
};

impl WithdrawalPort for super::Harness {
    fn withdraw_eligibility(
        &mut self,
        request: &crate::retention::WithdrawalRequest,
    ) -> Result<crate::retention::WithdrawalObservation, crate::materialization::PortFailure> {
        self.withdrawal_calls = self.withdrawal_calls.saturating_add(1);
        #[cfg(test)]
        if matches!(self.withdrawal, super::Withdrawal::Unknown) {
            return Err(crate::materialization::PortFailure::Timeout);
        }
        let source = self
            .source
            .as_mut()
            .ok_or(crate::materialization::PortFailure::AuthorityRevoked)?;
        let previous_status = source.status;
        let is_same_source = source.artifact_id == request.artifact_id
            && source.content_identity == request.content_identity
            && source.policy_identity == request.policy_identity;
        let is_authorized = source.is_withdrawal_permitted
            && source.authority_decision == request.authority.decision_identity
            && request.current_time >= request.authority.observed_at
            && request.current_time < request.authority.valid_until;
        let is_eligible = previous_status == request.previous_status
            && request.next_status
                == neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted;
        let is_observed = is_same_source
            && is_authorized
            && is_eligible
            && matches!(self.withdrawal, super::Withdrawal::Observed);
        if is_observed {
            source.status = request.next_status;
        }
        Ok(crate::retention::WithdrawalObservation {
            artifact_id: source.artifact_id.clone(),
            content_identity: source.content_identity,
            previous_status,
            current_status: source.status,
            policy_identity: source.policy_identity,
            authority_decision: source.authority_decision,
            adapter_identity: super::WITHDRAWAL_ADAPTER.to_string(),
            record_identity: is_observed.then(|| super::super::sample::identity(0xa4)),
            is_observed,
        })
    }
}

impl RouteFencePort for super::Harness {
    fn fence_routes(
        &mut self,
        subject: &crate::retention::Subject,
    ) -> Result<crate::retention::FenceObservation, crate::materialization::PortFailure> {
        self.fence_calls = self.fence_calls.saturating_add(1);
        Ok(crate::retention::FenceObservation {
            label: subject.label.clone(),
            fence_identity: super::super::sample::identity(0xA1),
            adapter_identity: super::FENCE_ADAPTER.to_string(),
            is_fenced: self.is_fenced,
        })
    }
}

impl DisablePort for super::Harness {
    fn disable_subject(
        &mut self,
        subject: &crate::retention::Subject,
    ) -> Result<crate::retention::DisableObservation, crate::materialization::PortFailure> {
        self.disable_calls = self.disable_calls.saturating_add(1);
        Ok(crate::retention::DisableObservation {
            label: subject.label.clone(),
            disable_identity: super::super::sample::identity(0xA2),
            adapter_identity: super::DISABLE_ADAPTER.to_string(),
            is_disabled: self.is_disabled,
            in_flight: 0,
        })
    }
}

impl RemovalPort for super::Harness {
    fn remove_location(
        &mut self,
        request: &crate::retention::DeletionRequest,
    ) -> Result<crate::retention::RemovalObservation, crate::materialization::PortFailure> {
        self.removal_calls = self.removal_calls.saturating_add(1);
        let behaviour = self.behaviour_for(request.location_identity);
        if matches!(behaviour, super::Removal::Timeout) {
            return Err(crate::materialization::PortFailure::Timeout);
        }
        Ok(crate::retention::RemovalObservation {
            location_identity: request.location_identity,
            adapter_identity: super::REMOVAL_ADAPTER.to_string(),
            outcome: observed_outcome(behaviour),
            record_identity: Some(super::super::sample::identity(0xA3)),
        })
    }
}

impl super::Harness {
    /// Return the effective removal behaviour for one location.
    fn behaviour_for(
        &self,
        location: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> super::Removal {
        let is_scoped = self.target.is_some();
        let is_target = self.target.is_some_and(|target| target.eq(&location));
        if is_scoped && !is_target {
            return super::Removal::Succeeded;
        }
        self.removal
    }
}

/// Map one configured behaviour to its observed outcome.
const fn observed_outcome(removal: super::Removal) -> crate::retention::DeletionOutcome {
    if matches!(removal, super::Removal::Succeeded) {
        return crate::retention::DeletionOutcome::Succeeded;
    }
    if matches!(removal, super::Removal::Failed) {
        return crate::retention::DeletionOutcome::Failed;
    }
    if matches!(removal, super::Removal::Unbound) {
        return crate::retention::DeletionOutcome::Unavailable;
    }
    crate::retention::DeletionOutcome::Uncertain
}

impl ReceiptPort for super::Harness {
    fn prior_receipt(
        &mut self,
        idempotency: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<Option<crate::retention::Receipt>, crate::materialization::PortFailure> {
        let expected = crate::retention::evidence::identity_hex(idempotency);
        let prior = self
            .receipts
            .iter()
            .find(|receipt| receipt.idempotency_blake3.eq(&expected))
            .cloned();
        #[cfg(test)]
        if prior.is_some() {
            match self.replay_lookup_effect {
                Some(super::ReplayLookupEffect::Fence) => {
                    self.fence_calls = self.fence_calls.saturating_add(1);
                }
                Some(super::ReplayLookupEffect::Disable) => {
                    self.disable_calls = self.disable_calls.saturating_add(1);
                }
                Some(super::ReplayLookupEffect::Withdrawal) => {
                    self.withdrawal_calls = self.withdrawal_calls.saturating_add(1);
                }
                Some(super::ReplayLookupEffect::Removal) => {
                    self.removal_calls = self.removal_calls.saturating_add(1);
                }
                None => {}
            }
        }
        Ok(prior)
    }

    fn record_receipt(
        &mut self,
        receipt: &crate::retention::Receipt,
    ) -> Result<(), crate::materialization::PortFailure> {
        self.receipts.push(receipt.clone());
        Ok(())
    }
}

#[cfg(test)]
mod outcome_tests {
    //! The fixture's behaviour-to-outcome map, pinned for every behaviour.

    use super::*;

    #[test]
    fn every_fixture_behaviour_maps_to_its_observed_outcome() {
        assert_eq!(
            (
                observed_outcome(super::super::Removal::Succeeded),
                observed_outcome(super::super::Removal::Failed),
                observed_outcome(super::super::Removal::Unbound),
                observed_outcome(super::super::Removal::Timeout),
            ),
            (
                crate::retention::DeletionOutcome::Succeeded,
                crate::retention::DeletionOutcome::Failed,
                crate::retention::DeletionOutcome::Unavailable,
                crate::retention::DeletionOutcome::Uncertain,
            )
        );
    }
}
