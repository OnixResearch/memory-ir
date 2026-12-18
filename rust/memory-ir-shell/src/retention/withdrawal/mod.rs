//! Observe a source's eligibility transition before claiming withdrawal.

fn effect(
    subject: String,
    outcome: &'static str,
    adapter_identity: Option<String>,
    is_observed: bool,
) -> super::evidence::Effect {
    super::evidence::Effect {
        class: "artifact",
        subject,
        action: "withdraw-active-use",
        adapter_identity,
        outcome,
        is_observed,
    }
}

/// Plan-only or uncertain operations remain explicitly unresolved. The holds
/// the decision released are recorded whether or not the transition was
/// observed, as a purge records them whatever its outcome.
fn required(
    subject: String,
    outcome: &'static str,
    adapter_identity: Option<String>,
    released_holds: &[neural_stream_memory_ir_contracts_core::ContentIdentity],
) -> super::flow::Application {
    let mut application = super::flow::blank(
        super::evidence::Status::WithdrawalRequired,
        "withdraw",
        None,
        None,
    );
    application.released_holds = released_holds.to_vec();
    application
        .effects
        .push(effect(subject, outcome, adapter_identity, false));
    application
        .unresolved
        .push(String::from("source-eligibility-transition-unobserved"));
    application
}

pub(super) fn confirms(
    observation: &super::ports::WithdrawalObservation,
    transition: &super::ports::WithdrawalRequest,
) -> Result<bool, super::Failure> {
    if observation.artifact_id != transition.artifact_id
        || observation.content_identity != transition.content_identity
        || observation.previous_status != transition.previous_status
    {
        return Err(super::Failure::ObservationMismatch);
    }
    if observation.policy_identity != transition.policy_identity
        || observation.authority_decision != transition.authority.decision_identity
        || observation.adapter_identity.is_empty()
    {
        return Err(super::Failure::ObservationMismatch);
    }
    debug_assert_eq!(observation.artifact_id, transition.artifact_id);
    debug_assert_eq!(
        observation.authority_decision,
        transition.authority.decision_identity
    );
    let is_recorded = observation
        .record_identity
        .is_some_and(|identity| identity.digest_bytes() != [0; 32]);
    Ok(observation.is_observed
        && is_recorded
        && observation.current_status == transition.next_status)
}

/// Require a fresh, source-bound adapter observation of the status change.
pub(super) fn apply<Host: super::ports::WithdrawalPort>(
    host: &mut Host,
    request: &super::flow::Request,
    plan: &neural_stream_memory_ir_core::retention::WithdrawalPlan,
) -> Result<super::flow::Application, super::Failure> {
    let subject = format!("artifact:{}", plan.artifact_id.as_str());
    // The all-zero digest is the absent decision: it authorizes no source
    // transition, so the port is never called under it, as under no authority.
    let Some(authority) = request
        .facts
        .authority
        .filter(|authority| authority.decision_identity.digest_bytes() != [0; 32])
    else {
        return Ok(required(subject, "required", None, &plan.released_holds));
    };
    let Some(now) = request.facts.current_time else {
        return Ok(required(subject, "required", None, &plan.released_holds));
    };
    if now < authority.observed_at || now >= authority.valid_until {
        return Ok(required(subject, "required", None, &plan.released_holds));
    }
    if request.facts.status != neural_stream_memory_ir_contracts_core::ArtifactStatus::Active {
        return Ok(required(subject, "required", None, &plan.released_holds));
    }
    let transition = super::ports::WithdrawalRequest {
        artifact_id: plan.artifact_id.clone(),
        content_identity: request.facts.content_identity,
        previous_status: request.facts.status,
        next_status: plan.next_status,
        policy_identity: request.facts.policy.policy_identity,
        authority,
        current_time: now,
    };
    let observation = match host.withdraw_eligibility(&transition) {
        Ok(value) => value,
        Err(failure) => {
            let outcome = if matches!(
                failure,
                crate::materialization::PortFailure::Timeout
                    | crate::materialization::PortFailure::Cancelled
            ) {
                "uncertain"
            } else {
                "unavailable"
            };
            return Ok(required(subject, outcome, None, &plan.released_holds));
        }
    };
    let is_withdrawn = confirms(&observation, &transition)?;
    if !is_withdrawn {
        return Ok(required(
            subject,
            "unobserved",
            Some(observation.adapter_identity),
            &plan.released_holds,
        ));
    }
    let mut application = super::flow::blank(
        super::evidence::Status::Withdrawn,
        "withdraw",
        None,
        Some("withdrawn"),
    );
    application.released_holds = plan.released_holds.clone();
    application.effects.push(effect(
        subject,
        "observed",
        Some(observation.adapter_identity),
        true,
    ));
    debug_assert!(application.unresolved.is_empty());
    debug_assert!(!application.is_payload_deleted);
    Ok(application)
}

#[cfg(test)]
mod tests {
    fn valid_transition() -> super::super::ports::WithdrawalRequest {
        let facts = crate::retention::test_support::facts();
        super::super::ports::WithdrawalRequest {
            artifact_id: facts.artifact_id,
            content_identity: facts.content_identity,
            previous_status: facts.status,
            next_status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted,
            policy_identity: facts.policy.policy_identity,
            authority: facts.authority.expect("sample request has authority"),
            current_time: facts.current_time.expect("sample request has time"),
        }
    }

    fn valid_observation(
        transition: &super::super::ports::WithdrawalRequest,
    ) -> super::super::ports::WithdrawalObservation {
        super::super::ports::WithdrawalObservation {
            artifact_id: transition.artifact_id.clone(),
            content_identity: transition.content_identity,
            previous_status: transition.previous_status,
            current_status: transition.next_status,
            policy_identity: transition.policy_identity,
            authority_decision: transition.authority.decision_identity,
            adapter_identity: String::from("test.withdrawal"),
            record_identity: Some(crate::retention::test_support::identity(0xa4)),
            is_observed: true,
        }
    }

    fn assert_observation_mismatch(
        observation: &super::super::ports::WithdrawalObservation,
        transition: &super::super::ports::WithdrawalRequest,
    ) {
        let result = super::confirms(observation, transition);
        let failure = crate::retention::test_support::expect_failure(
            result,
            "mismatched observation must be refused",
        );
        assert_eq!(
            crate::retention::test_support::failure_name(&failure),
            "ObservationMismatch"
        );
    }

    fn apply_at(
        now: i64,
        host: &mut crate::retention::test_support::Host,
    ) -> Result<super::super::flow::Application, crate::retention::Failure> {
        let mut facts = crate::retention::test_support::facts();
        facts.policy.withdraw_on_expiry = true;
        facts.current_time = Some(now);
        let plan = neural_stream_memory_ir_core::retention::WithdrawalPlan {
            artifact_id: facts.artifact_id.clone(),
            next_status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted,
            released_holds: Vec::new(),
        };
        let request = crate::retention::test_support::request(facts);
        super::apply(host, &request, &plan)
    }

    #[test]
    // Pin exact source, content, and prior-status bindings in withdrawal observations.
    fn withdrawal_observation_binds_source_and_prior_status() {
        let transition = valid_transition();
        let observation = valid_observation(&transition);
        assert_eq!(
            (super::confirms(&observation, &transition).unwrap(),),
            (true,)
        );

        let mut mismatches = Vec::new();
        let mut candidate = observation.clone();
        candidate.artifact_id =
            neural_stream_memory_ir_contracts_core::ArtifactId::parse("artifact:evidence:other")
                .expect("valid alternative artifact identity");
        mismatches.push(candidate);
        let mut candidate = observation.clone();
        candidate.content_identity = crate::retention::test_support::identity(0x77);
        mismatches.push(candidate);
        let mut candidate = observation;
        candidate.previous_status = neural_stream_memory_ir_contracts_core::ArtifactStatus::Invalid;
        mismatches.push(candidate);

        for candidate in mismatches {
            assert_observation_mismatch(&candidate, &transition);
        }
    }

    #[test]
    // Pin exact policy, authority, and nonempty-adapter bindings in withdrawal observations.
    fn withdrawal_observation_binds_policy_authority_and_adapter() {
        let transition = valid_transition();
        let observation = valid_observation(&transition);
        let mut mismatches = Vec::new();
        let mut candidate = observation.clone();
        candidate.policy_identity = crate::retention::test_support::identity(0x78);
        mismatches.push(candidate);
        let mut candidate = observation.clone();
        candidate.authority_decision = crate::retention::test_support::identity(0x79);
        mismatches.push(candidate);
        let mut candidate = observation;
        candidate.adapter_identity.clear();
        mismatches.push(candidate);

        for candidate in mismatches {
            assert_observation_mismatch(&candidate, &transition);
        }
    }

    #[test]
    // Pin the inclusive authority start and exclusive authority expiry boundaries.
    fn withdrawal_authority_window_has_inclusive_start_and_exclusive_end()
    -> Result<(), crate::retention::Failure> {
        let mut below_start = crate::retention::test_support::Host::default();
        let application = apply_at(1_999, &mut below_start)?;
        assert_eq!(
            application.status,
            super::super::evidence::Status::WithdrawalRequired
        );
        assert_eq!(below_start.withdrawal_calls, 0);

        let mut at_start = crate::retention::test_support::Host::default();
        let application = apply_at(2_000, &mut at_start)?;
        assert_eq!(
            application.status,
            super::super::evidence::Status::Withdrawn
        );
        assert_eq!((application.effects[0].is_observed,), (true,));
        assert_eq!(at_start.withdrawal_calls, 1);

        let mut at_end = crate::retention::test_support::Host::default();
        let application = apply_at(9_000, &mut at_end)?;
        assert_eq!(
            application.status,
            super::super::evidence::Status::WithdrawalRequired
        );
        assert_eq!(at_end.withdrawal_calls, 0);
        Ok(())
    }

    #[test]
    // Pin cancellation as an uncertain withdrawal outcome rather than adapter unavailability.
    fn cancelled_withdrawal_is_uncertain() -> Result<(), crate::retention::Failure> {
        let mut host = crate::retention::test_support::Host {
            withdrawal_failure: Some(crate::materialization::PortFailure::Cancelled),
            ..Default::default()
        };
        let application = apply_at(4_000, &mut host)?;

        assert_eq!(
            application.status,
            super::super::evidence::Status::WithdrawalRequired
        );
        assert_eq!(application.effects[0].outcome, "uncertain");
        assert_eq!((application.effects[0].is_observed,), (false,));
        Ok(())
    }

    #[test]
    // Pin that a withdrawal whose source transition stays unobserved carries exactly the hold
    // the decision released, as an observed withdrawal and a failed purge do, on every path that
    // leaves it required: no authority, no clock, a time outside the authority window, a source
    // that is not active, a failed port call, and an observation that does not confirm.
    fn unobserved_withdrawal_carries_exactly_the_released_hold()
    -> Result<(), crate::retention::Failure> {
        let mut facts = crate::retention::test_support::facts();
        facts.policy.withdraw_on_expiry = true;
        let (hold, release) = super::super::fixture::test_support::releasable_hold();
        facts.holds = vec![hold];
        facts.release = Some(release);
        let plan = crate::retention::test_support::withdrawal_plan(&facts);
        let mut unauthorized = facts.clone();
        unauthorized.authority = None;
        let mut unclocked = facts.clone();
        unclocked.current_time = None;
        let mut early = facts.clone();
        early.current_time = Some(1_999);
        let mut inactive = facts.clone();
        inactive.status = neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted;
        let cases = [
            (
                "no authority",
                unauthorized,
                crate::retention::test_support::Host::default(),
                "required",
            ),
            (
                "no clock",
                unclocked,
                crate::retention::test_support::Host::default(),
                "required",
            ),
            (
                "before the authority window",
                early,
                crate::retention::test_support::Host::default(),
                "required",
            ),
            (
                "source not active",
                inactive,
                crate::retention::test_support::Host::default(),
                "required",
            ),
            (
                "port failed",
                facts.clone(),
                crate::retention::test_support::Host {
                    withdrawal_failure: Some(crate::materialization::PortFailure::Unavailable),
                    ..Default::default()
                },
                "unavailable",
            ),
            (
                "transition not confirmed",
                facts,
                crate::retention::test_support::Host {
                    is_withdrawn: false,
                    ..Default::default()
                },
                "unobserved",
            ),
        ];
        for (name, facts, mut host, outcome) in cases {
            let request = crate::retention::test_support::request(facts);
            let application = super::apply(&mut host, &request, &plan)?;
            assert_eq!(
                (
                    application.status,
                    application.effects[0].outcome,
                    application.released_holds
                ),
                (
                    super::super::evidence::Status::WithdrawalRequired,
                    outcome,
                    vec![crate::retention::test_support::identity(0x61)]
                ),
                "{name}"
            );
        }
        Ok(())
    }

    #[test]
    // Pin released hold identities in the observed withdrawal application.
    fn observed_withdrawal_carries_exactly_the_released_hold()
    -> Result<(), crate::retention::Failure> {
        let mut facts = crate::retention::test_support::facts();
        facts.policy.withdraw_on_expiry = true;
        let (hold, release) = super::super::fixture::test_support::releasable_hold();
        facts.holds = vec![hold];
        facts.release = Some(release);
        let plan = crate::retention::test_support::withdrawal_plan(&facts);
        let request = crate::retention::test_support::request(facts);
        let mut host = crate::retention::test_support::Host::default();

        let application = super::apply(&mut host, &request, &plan)?;
        assert_eq!(
            application.released_holds,
            [crate::retention::test_support::identity(0x61)]
        );
        assert_eq!(
            application.status,
            super::super::evidence::Status::Withdrawn
        );
        Ok(())
    }

    /// Run the expired withdrawal under the given authority decision.
    fn apply_under(
        decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
        host: &mut crate::retention::test_support::Host,
    ) -> Result<super::super::flow::Application, crate::retention::Failure> {
        let mut facts = crate::retention::test_support::facts();
        facts.policy.withdraw_on_expiry = true;
        let mut authority = facts.authority.expect("sample request has authority");
        authority.decision_identity = decision;
        facts.authority = Some(authority);
        let plan = crate::retention::test_support::withdrawal_plan(&facts);
        let request = crate::retention::test_support::request(facts);
        super::apply(host, &request, &plan)
    }

    #[test]
    // Pin that the all-zero absent authority decision never withdraws: the source transition is
    // required and unobserved with no port call. A decision whose only nonzero byte is its last
    // still withdraws.
    fn absent_authority_decision_never_withdraws() -> Result<(), crate::retention::Failure> {
        let mut host = crate::retention::test_support::Host::default();
        let application = apply_under(crate::retention::test_support::identity(0), &mut host)?;
        assert_eq!(
            application.status,
            super::super::evidence::Status::WithdrawalRequired
        );
        assert_eq!(
            application.effects,
            [super::effect(
                String::from("artifact:artifact:evidence:retention"),
                "required",
                None,
                false
            )]
        );
        assert_eq!(
            application.unresolved,
            ["source-eligibility-transition-unobserved"]
        );
        assert_eq!(host.withdrawal_calls, 0);

        let mut last = [0; 32];
        last[31] = 1;
        let mut host = crate::retention::test_support::Host::default();
        let application = apply_under(
            neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(last),
            &mut host,
        )?;
        assert_eq!(
            application.status,
            super::super::evidence::Status::Withdrawn
        );
        assert_eq!(
            (
                application.effects[0].outcome,
                application.effects[0].is_observed
            ),
            ("observed", true)
        );
        assert_eq!(host.withdrawal_calls, 1);
        Ok(())
    }
}
