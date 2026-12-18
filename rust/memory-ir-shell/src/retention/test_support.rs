//! Retention unit-test fixtures and observed-port fake.

/// Fake ports with successful observed outcomes by default.
pub(super) struct Host {
    /// Prior receipt returned by the retry lookup.
    pub(super) prior: Option<super::evidence::Receipt>,
    /// Failure from the retry lookup, when injected.
    pub(super) prior_failure: Option<crate::materialization::PortFailure>,
    /// Failure from receipt persistence, when injected.
    pub(super) record_failure: Option<crate::materialization::PortFailure>,
    /// Failure from a route-fence call, when injected.
    pub(super) fence_failure: Option<crate::materialization::PortFailure>,
    /// Whether route-fence observations bind their requested subject.
    pub(super) fence_label_matches: bool,
    /// Observed route-fence result.
    pub(super) is_fenced: bool,
    /// Fence record identity reported by a route-fence observation.
    pub(super) fence_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Adapter identity reported by a route-fence observation.
    pub(super) fence_adapter: &'static str,
    /// Failure from a disable call, when injected.
    pub(super) disable_failure: Option<crate::materialization::PortFailure>,
    /// Whether disable observations bind their requested subject.
    pub(super) disable_label_matches: bool,
    /// Observed disable result.
    pub(super) is_disabled: bool,
    /// Disable record identity reported by a disable observation.
    pub(super) disable_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Adapter identity reported by a disable observation.
    pub(super) disable_adapter: &'static str,
    /// Failure from a location-removal call, when injected.
    pub(super) removal_failure: Option<crate::materialization::PortFailure>,
    /// Location a removal observation names instead of the requested one.
    pub(super) observed_location: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Observed location-removal result.
    pub(super) removal_outcome: super::ports::DeletionOutcome,
    /// Adapter identity reported by a location-removal observation.
    pub(super) removal_adapter: &'static str,
    /// Failure from a source-withdrawal call, when injected.
    pub(super) withdrawal_failure: Option<crate::materialization::PortFailure>,
    /// Whether a source-withdrawal observation confirms the transition.
    pub(super) is_withdrawn: bool,
    /// Number of route-fence calls.
    pub(super) fence_calls: usize,
    /// Number of disable calls.
    pub(super) disable_calls: usize,
    /// Number of location-removal calls.
    pub(super) removal_calls: usize,
    /// Number of withdrawal calls.
    pub(super) withdrawal_calls: usize,
    /// Receipts accepted by the fake receipt port.
    pub(super) receipts: Vec<super::evidence::Receipt>,
    /// Retry identities the prior-receipt lookup was asked for.
    pub(super) lookups: Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

impl Default for Host {
    fn default() -> Self {
        Self {
            prior: None,
            prior_failure: None,
            record_failure: None,
            fence_failure: None,
            fence_label_matches: true,
            is_fenced: true,
            fence_identity: identity(0xa1),
            fence_adapter: "test.fence",
            disable_failure: None,
            disable_label_matches: true,
            is_disabled: true,
            disable_identity: identity(0xa2),
            disable_adapter: "test.disable",
            removal_failure: None,
            observed_location: None,
            removal_outcome: super::ports::DeletionOutcome::Succeeded,
            removal_adapter: "test.removal",
            withdrawal_failure: None,
            is_withdrawn: true,
            fence_calls: 0,
            disable_calls: 0,
            removal_calls: 0,
            withdrawal_calls: 0,
            receipts: Vec::new(),
            lookups: Vec::new(),
        }
    }
}

impl super::ports::WithdrawalPort for Host {
    fn withdraw_eligibility(
        &mut self,
        request: &super::ports::WithdrawalRequest,
    ) -> Result<super::ports::WithdrawalObservation, crate::materialization::PortFailure> {
        self.withdrawal_calls += 1;
        if let Some(failure) = self.withdrawal_failure {
            return Err(failure);
        }
        Ok(super::ports::WithdrawalObservation {
            artifact_id: request.artifact_id.clone(),
            content_identity: request.content_identity,
            previous_status: request.previous_status,
            current_status: request.next_status,
            policy_identity: request.policy_identity,
            authority_decision: request.authority.decision_identity,
            adapter_identity: String::from("test.withdrawal"),
            record_identity: Some(identity(0xa4)),
            is_observed: self.is_withdrawn,
        })
    }
}

impl super::ports::RouteFencePort for Host {
    fn fence_routes(
        &mut self,
        subject: &super::ports::Subject,
    ) -> Result<super::ports::FenceObservation, crate::materialization::PortFailure> {
        self.fence_calls += 1;
        if let Some(failure) = self.fence_failure {
            return Err(failure);
        }
        Ok(super::ports::FenceObservation {
            label: if self.fence_label_matches {
                subject.label.clone()
            } else {
                String::from("mismatched-subject")
            },
            fence_identity: self.fence_identity,
            adapter_identity: String::from(self.fence_adapter),
            is_fenced: self.is_fenced,
        })
    }
}

impl super::ports::DisablePort for Host {
    fn disable_subject(
        &mut self,
        subject: &super::ports::Subject,
    ) -> Result<super::ports::DisableObservation, crate::materialization::PortFailure> {
        self.disable_calls += 1;
        if let Some(failure) = self.disable_failure {
            return Err(failure);
        }
        Ok(super::ports::DisableObservation {
            label: if self.disable_label_matches {
                subject.label.clone()
            } else {
                String::from("mismatched-subject")
            },
            disable_identity: self.disable_identity,
            adapter_identity: String::from(self.disable_adapter),
            is_disabled: self.is_disabled,
            in_flight: 0,
        })
    }
}

impl super::ports::RemovalPort for Host {
    fn remove_location(
        &mut self,
        request: &super::ports::DeletionRequest,
    ) -> Result<super::ports::RemovalObservation, crate::materialization::PortFailure> {
        self.removal_calls += 1;
        if let Some(failure) = self.removal_failure {
            return Err(failure);
        }
        Ok(super::ports::RemovalObservation {
            location_identity: self.observed_location.unwrap_or(request.location_identity),
            adapter_identity: String::from(self.removal_adapter),
            outcome: self.removal_outcome,
            record_identity: Some(identity(0xa3)),
        })
    }
}

impl super::ports::ReceiptPort for Host {
    fn prior_receipt(
        &mut self,
        idempotency: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<Option<super::evidence::Receipt>, crate::materialization::PortFailure> {
        self.lookups.push(idempotency);
        if let Some(failure) = self.prior_failure {
            return Err(failure);
        }
        Ok(self.prior.clone())
    }

    fn record_receipt(
        &mut self,
        receipt: &super::evidence::Receipt,
    ) -> Result<(), crate::materialization::PortFailure> {
        if let Some(failure) = self.record_failure {
            return Err(failure);
        }
        self.receipts.push(receipt.clone());
        Ok(())
    }
}

/// Return one deterministic content identity.
pub(super) const fn identity(value: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([value; 32])
}

/// Return the standard expired, authorized retention request.
pub(super) fn facts() -> neural_stream_memory_ir_core::retention::Request {
    super::fixture::test_support::request().expect("valid retention fixture request")
}

/// Wrap request facts in a shell request with stable identities.
pub(super) fn request(
    facts: neural_stream_memory_ir_core::retention::Request,
) -> super::flow::Request {
    super::fixture::test_support::application(facts, 0xd1)
}

/// Produce the valid purge plan selected by the deterministic core.
pub(super) fn purge_plan(
    facts: &neural_stream_memory_ir_core::retention::Request,
) -> neural_stream_memory_ir_core::retention::PurgePlan {
    let neural_stream_memory_ir_core::retention::Decision::PurgePlan(plan) =
        neural_stream_memory_ir_core::retention::decide(facts)
            .expect("valid retention facts produce a decision")
    else {
        panic!("fixture request must produce a purge plan");
    };
    *plan
}

/// Produce the remediation plan selected by the deterministic core.
pub(super) fn remediation_plan(
    facts: &neural_stream_memory_ir_core::retention::Request,
) -> neural_stream_memory_ir_core::retention::PendingRemediation {
    let neural_stream_memory_ir_core::retention::Decision::RemediationRequired(plan) =
        neural_stream_memory_ir_core::retention::decide(facts)
            .expect("valid retention facts produce a decision")
    else {
        panic!("fixture facts must require remediation");
    };
    *plan
}

/// Produce the withdrawal plan selected by the deterministic core.
pub(super) fn withdrawal_plan(
    facts: &neural_stream_memory_ir_core::retention::Request,
) -> neural_stream_memory_ir_core::retention::WithdrawalPlan {
    let neural_stream_memory_ir_core::retention::Decision::Withdraw(plan) =
        neural_stream_memory_ir_core::retention::decide(facts)
            .expect("valid retention facts produce a decision")
    else {
        panic!("fixture facts must produce a withdrawal plan");
    };
    *plan
}

/// Name a shell failure for exact, variant-level assertions.
pub(super) fn failure_name(failure: &super::Failure) -> &'static str {
    match failure {
        super::Failure::Domain(_) => "Domain",
        super::Failure::ReceiptAdapter => "ReceiptAdapter",
        super::Failure::Unrecorded(_) => "Unrecorded",
        super::Failure::ConflictingRetry => "ConflictingRetry",
        super::Failure::ConflictingReceipt(_) => "ConflictingReceipt",
        super::Failure::ObservationMismatch => "ObservationMismatch",
        super::Failure::Fixture => "Fixture",
    }
}

/// Return a failure or panic when an operation unexpectedly succeeds.
pub(super) fn expect_failure<T>(
    result: Result<T, super::Failure>,
    message: &str,
) -> super::Failure {
    match result {
        Err(failure) => failure,
        Ok(_) => panic!("{message}"),
    }
}
