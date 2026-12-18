mod support;

#[test]
fn four_input_roles_produce_typed_persistence_plans() -> support::TestResult {
    let roles = [
        neural_stream_memory_ir_core::admission::EvidenceInputRole::Observation,
        neural_stream_memory_ir_core::admission::EvidenceInputRole::Assertion,
        neural_stream_memory_ir_core::admission::EvidenceInputRole::Execution,
        neural_stream_memory_ir_core::admission::EvidenceInputRole::DerivedSummary,
    ];
    for role in roles {
        let decision = neural_stream_memory_ir_core::admission::decide(
            support::command(role)?,
            support::policy(),
        );
        let neural_stream_memory_ir_core::admission::Decision::Accept(plan) = decision else {
            return Err("valid role must be accepted");
        };
        assert_eq!(plan.role, role);
        assert_eq!(
            plan.is_primary_evidence(),
            role != neural_stream_memory_ir_core::admission::EvidenceInputRole::DerivedSummary
        );
        assert!(!plan.events.is_empty());
    }
    Ok(())
}

#[test]
fn source_role_payload_and_record_time_mismatches_fail_closed() -> support::TestResult {
    let mut wrong_source =
        support::command(neural_stream_memory_ir_core::admission::EvidenceInputRole::Observation)?;
    wrong_source.source.role = neural_stream_memory_ir_core::admission::SourceRole::Model;
    let mut missing_time =
        support::command(neural_stream_memory_ir_core::admission::EvidenceInputRole::Execution)?;
    missing_time.time.recorded_at = None;
    let mut wrong_payload =
        support::command(neural_stream_memory_ir_core::admission::EvidenceInputRole::Assertion)?;
    wrong_payload.payload =
        support::payload(neural_stream_memory_ir_core::admission::EvidenceInputRole::Observation)?;
    let decisions = [
        neural_stream_memory_ir_core::admission::decide(wrong_source, support::policy()),
        neural_stream_memory_ir_core::admission::decide(missing_time, support::policy()),
        neural_stream_memory_ir_core::admission::decide(wrong_payload, support::policy()),
    ];
    assert!(matches!(
        decisions[0],
        neural_stream_memory_ir_core::admission::Decision::Reject(value) if value.reason == neural_stream_memory_ir_core::admission::Rejection::SourceRoleMismatch
    ));
    assert!(matches!(
        decisions[1],
        neural_stream_memory_ir_core::admission::Decision::Reject(value) if value.reason == neural_stream_memory_ir_core::admission::Rejection::MissingTime
    ));
    assert!(matches!(
        decisions[2],
        neural_stream_memory_ir_core::admission::Decision::Reject(value) if value.reason == neural_stream_memory_ir_core::admission::Rejection::PayloadRoleMismatch
    ));
    Ok(())
}

// Admission limits include their declared maximum and refuse the first excess item.
#[test]
fn provenance_and_prior_admission_limits_are_enforced() -> support::TestResult {
    use neural_stream_memory_ir_core::admission::{Decision, Rejection};

    let mut provenance =
        support::command(neural_stream_memory_ir_core::admission::EvidenceInputRole::Observation)?;
    provenance.provenance = (1..=8).map(support::identity).collect();
    assert!(matches!(
        neural_stream_memory_ir_core::admission::decide(provenance.clone(), support::policy()),
        Decision::Accept(_)
    ));
    provenance.provenance.push(support::identity(9));
    assert!(matches!(
        neural_stream_memory_ir_core::admission::decide(provenance, support::policy()),
        Decision::Reject(value) if value.reason == Rejection::InputLimitExceeded
    ));

    let mut priors =
        support::command(neural_stream_memory_ir_core::admission::EvidenceInputRole::Observation)?;
    priors.prior_admissions = (1..=16)
        .map(
            |index| neural_stream_memory_ir_core::admission::PriorFacts {
                admission_identity: support::identity(index + 100),
                idempotency_identity: support::identity(index + 120),
                artifact_id: priors.artifact_id.clone(),
                role: priors.role,
                content_identity: support::identity(90),
                source_identity: support::identity(4),
                provenance_identity: support::identity(6),
                temporal_identity: support::identity(7),
                receipt_identity: support::identity(index + 140),
                outcome: neural_stream_memory_ir_core::admission::PriorOutcome::Accepted,
            },
        )
        .collect();
    assert!(matches!(
        neural_stream_memory_ir_core::admission::decide(priors.clone(), support::policy()),
        Decision::Accept(_)
    ));
    priors
        .prior_admissions
        .push(neural_stream_memory_ir_core::admission::PriorFacts {
            admission_identity: support::identity(100),
            idempotency_identity: support::identity(101),
            artifact_id: priors.artifact_id.clone(),
            role: priors.role,
            content_identity: support::identity(90),
            source_identity: support::identity(4),
            provenance_identity: support::identity(6),
            temporal_identity: support::identity(7),
            receipt_identity: support::identity(102),
            outcome: neural_stream_memory_ir_core::admission::PriorOutcome::Accepted,
        });
    assert!(matches!(
        neural_stream_memory_ir_core::admission::decide(priors, support::policy()),
        Decision::Reject(value) if value.reason == Rejection::InputLimitExceeded
    ));
    Ok(())
}

// A prior row missing its admission identity is rejected as invalid input.
#[test]
fn an_unbound_prior_admission_is_rejected() -> support::TestResult {
    use neural_stream_memory_ir_core::admission::{Decision, PriorFacts, Rejection};

    let mut command =
        support::command(neural_stream_memory_ir_core::admission::EvidenceInputRole::Observation)?;
    command.prior_admissions.push(PriorFacts {
        admission_identity: support::identity(0),
        idempotency_identity: support::identity(101),
        artifact_id: command.artifact_id.clone(),
        role: command.role,
        content_identity: support::identity(102),
        source_identity: support::identity(103),
        provenance_identity: support::identity(104),
        temporal_identity: support::identity(105),
        receipt_identity: support::identity(106),
        outcome: neural_stream_memory_ir_core::admission::PriorOutcome::Accepted,
    });
    assert!(matches!(
        neural_stream_memory_ir_core::admission::decide(command, support::policy()),
        Decision::Reject(value) if value.reason == Rejection::InputLimitExceeded
    ));
    Ok(())
}

// Every identity of a prior admission row is bound: a row carrying the
// all-zero sentinel in any identity is refused rather than being matched,
// skipped, or linked by the replay and duplicate checks.
#[test]
fn a_prior_admission_with_any_unbound_identity_is_rejected() -> support::TestResult {
    use neural_stream_memory_ir_core::admission::{
        decide, Decision, Event, EvidenceInputRole, PriorFacts, RejectedEvidence, Rejection,
    };

    let rejected = |reason| {
        Decision::Reject(RejectedEvidence {
            admission_identity: support::identity(1),
            reason,
            event: Event::Rejected(reason),
        })
    };
    let command = support::command(EvidenceInputRole::Observation)?;
    let reference = PriorFacts {
        admission_identity: support::identity(90),
        idempotency_identity: support::identity(98),
        artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse("prior-evidence")
            .map_err(|_error| "artifact identity must validate")?,
        role: command.role,
        content_identity: command.content_identity,
        source_identity: command.source.source_identity,
        provenance_identity: command.provenance_identity,
        temporal_identity: command.time.temporal_identity,
        receipt_identity: support::identity(60),
        outcome: neural_stream_memory_ir_core::admission::PriorOutcome::Accepted,
    };
    let mut bound = command.clone();
    bound.prior_admissions.push(reference.clone());
    assert_eq!(
        decide(bound, support::policy()),
        rejected(Rejection::DuplicateContent)
    );

    let unbind: [fn(&mut PriorFacts); 7] = [
        |prior| prior.admission_identity = support::identity(0),
        |prior| prior.idempotency_identity = support::identity(0),
        |prior| prior.content_identity = support::identity(0),
        |prior| prior.source_identity = support::identity(0),
        |prior| prior.provenance_identity = support::identity(0),
        |prior| prior.temporal_identity = support::identity(0),
        |prior| prior.receipt_identity = support::identity(0),
    ];
    for (index, adjust) in unbind.into_iter().enumerate() {
        let mut prior = reference.clone();
        adjust(&mut prior);
        let mut unbound = command.clone();
        unbound.prior_admissions.push(prior);
        assert_eq!(
            decide(unbound, support::policy()),
            rejected(Rejection::InputLimitExceeded),
            "prior identity {index} must be bound"
        );
    }
    Ok(())
}

// Two prior rows may not share an admission identity or an idempotency
// identity: the first would let one admission be recorded twice, the second
// would let two attempts claim one retry identity.
#[test]
fn duplicate_prior_admission_and_idempotency_identities_are_refused() -> support::TestResult {
    use neural_stream_memory_ir_core::admission::{
        decide, Decision, EvidenceInputRole, PriorFacts, PriorOutcome, Rejection,
    };

    let command = support::command(EvidenceInputRole::Observation)?;
    let prior = |admission: u8, idempotency: u8, content: u8| PriorFacts {
        admission_identity: support::identity(admission),
        idempotency_identity: support::identity(idempotency),
        artifact_id: command.artifact_id.clone(),
        role: command.role,
        content_identity: support::identity(content),
        source_identity: support::identity(200),
        provenance_identity: support::identity(201),
        temporal_identity: support::identity(202),
        receipt_identity: support::identity(203),
        outcome: PriorOutcome::Accepted,
    };
    let refused = |command| {
        matches!(
            decide(command, support::policy()),
            Decision::Reject(value) if value.reason == Rejection::InputLimitExceeded
        )
    };

    let mut same_admission = command.clone();
    same_admission.prior_admissions.push(prior(210, 211, 212));
    same_admission.prior_admissions.push(prior(210, 213, 214));
    assert!(
        refused(same_admission),
        "a repeated admission identity must be refused"
    );

    let mut same_retry = command.clone();
    same_retry.prior_admissions.push(prior(220, 221, 222));
    same_retry.prior_admissions.push(prior(223, 221, 224));
    assert!(
        refused(same_retry),
        "a repeated retry identity must be refused"
    );

    let mut distinct = command.clone();
    distinct.prior_admissions.push(prior(230, 231, 232));
    distinct.prior_admissions.push(prior(233, 234, 235));
    assert!(
        !refused(distinct),
        "distinct prior rows must not be refused by this rule"
    );
    Ok(())
}

// Derived summaries cannot be accepted without source provenance.
#[test]
fn derived_summary_requires_provenance() -> support::TestResult {
    let mut ordinary =
        support::command(neural_stream_memory_ir_core::admission::EvidenceInputRole::Observation)?;
    ordinary.provenance.clear();
    assert!(matches!(
        neural_stream_memory_ir_core::admission::decide(ordinary, support::policy()),
        neural_stream_memory_ir_core::admission::Decision::Accept(_)
    ));

    let mut command = support::command(
        neural_stream_memory_ir_core::admission::EvidenceInputRole::DerivedSummary,
    )?;
    command.provenance.clear();
    assert!(matches!(
        neural_stream_memory_ir_core::admission::decide(command, support::policy()),
        neural_stream_memory_ir_core::admission::Decision::Reject(value)
            if value.reason == neural_stream_memory_ir_core::admission::Rejection::MissingDerivedProvenance
    ));
    Ok(())
}

// A derived summary cannot cite itself: provenance that names the summary's
// own content identity, at any position, is not source evidence linkage.
#[test]
fn derived_summary_provenance_cannot_name_the_summary_itself() -> support::TestResult {
    use neural_stream_memory_ir_core::admission::{
        decide, Decision, Event, EvidenceInputRole, RejectedEvidence, Rejection,
    };

    let mut sourced = support::command(EvidenceInputRole::DerivedSummary)?;
    sourced.provenance = vec![support::identity(70), support::identity(71)];
    assert!(matches!(
        decide(sourced.clone(), support::policy()),
        Decision::Accept(_)
    ));

    let own = sourced.content_identity;
    let circular = [
        vec![own],
        vec![own, support::identity(70)],
        vec![support::identity(70), own],
    ];
    for provenance in circular {
        let mut command = sourced.clone();
        command.provenance = provenance;
        assert_eq!(
            decide(command, support::policy()),
            Decision::Reject(RejectedEvidence {
                admission_identity: support::identity(1),
                reason: Rejection::MissingDerivedProvenance,
                event: Event::Rejected(Rejection::MissingDerivedProvenance),
            })
        );
    }
    Ok(())
}

// Malformed reviewed policies and unbound command identities are rejected before
// any admission plan is produced.
#[test]
fn malformed_policies_and_unbound_identities_are_rejected() -> support::TestResult {
    use neural_stream_memory_ir_contracts_core::ContentIdentity;
    use neural_stream_memory_ir_core::admission::{
        decide, Decision, EvidenceInputRole, Policy, RejectedEvidence, Rejection,
    };

    let reject = |command: neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
                  policy: Policy|
     -> Option<Rejection> {
        match decide(command, policy) {
            Decision::Reject(RejectedEvidence { reason, .. }) => Some(reason),
            _ => None,
        }
    };

    let command = || support::command(EvidenceInputRole::Observation).unwrap();
    let broken: [fn(&mut Policy); 5] = [
        |policy| policy.max_provenance = 0,
        |policy| policy.max_prior_admissions = 0,
        |policy| policy.max_input_age_seconds = 0,
        |policy| policy.max_future_skew_seconds = -1,
        |policy| policy.quarantine_restricted = false,
    ];
    for adjust in broken {
        let mut policy = support::policy();
        adjust(&mut policy);
        assert_eq!(
            reject(command(), policy),
            Some(Rejection::InvalidPolicy),
            "malformed policy must be refused"
        );
    }

    let mut foreign = support::policy();
    foreign.policy_identity = ContentIdentity::from_digest([41; 32]);
    assert_eq!(
        reject(command(), foreign),
        Some(Rejection::PolicyIdentityMismatch)
    );

    let mut unbound = command();
    unbound.admission_identity = ContentIdentity::from_digest([0; 32]);
    assert_eq!(
        reject(unbound, support::policy()),
        Some(Rejection::MissingIdentity)
    );

    let mut anonymous = command();
    anonymous.source.authenticated = false;
    assert_eq!(
        reject(anonymous, support::policy()),
        Some(Rejection::SourceUnauthenticated)
    );

    let mut unbound_policy = support::policy();
    unbound_policy.policy_identity = ContentIdentity::from_digest([0; 32]);
    let mut unbound_policy_command = command();
    unbound_policy_command.policy_identity = ContentIdentity::from_digest([0; 32]);
    assert_eq!(
        reject(unbound_policy_command, unbound_policy),
        Some(Rejection::InvalidPolicy)
    );

    let mut unbound_authentication = command();
    unbound_authentication.source.authentication_identity =
        Some(ContentIdentity::from_digest([0; 32]));
    assert_eq!(
        reject(unbound_authentication, support::policy()),
        Some(Rejection::SourceUnauthenticated)
    );
    Ok(())
}
