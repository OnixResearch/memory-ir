//! Composition, authority, identity, rollout, and observation controls.

/// Run one signing request on a fresh root after one adapter perturbation.
fn signing(
    perturb: impl FnOnce(&mut super::super::Root, &mut super::super::drills::Protection),
) -> Result<(String, bool), super::super::Error> {
    let mut root = super::sample::root()?;
    let mut protection = super::sample::protection();
    perturb(&mut root, &mut protection);
    let observed = match super::super::drills::protect(&mut root, &protection) {
        Ok(protected) => super::super::label(&protected),
        Err(error) => super::super::label(&error),
    };
    Ok((observed, root.adapters.custody.signing_request_count == 0))
}

/// Stable control identity and the observation it expects.
struct Expectation {
    id: &'static str,
    expected: &'static str,
}

fn authority_check(
    expectation: Expectation,
    control: Option<neural_stream_memory_ir_core::operations::Control>,
    outcome: (String, bool),
) -> super::Check {
    super::Check {
        id: expectation.id,
        control,
        requirement: "memory_operations.authority",
        expected: expectation.expected,
        observed: outcome.0,
        is_holding: outcome.1,
    }
}

fn authority_checks() -> Result<Vec<super::Check>, super::super::Error> {
    let stale_policy = signing(|_root, protection| {
        protection.policy = super::super::id(super::sample::STALE_POLICY_BYTE);
    })?;
    let stale_revocation = signing(|root, _protection| {
        root.adapters.feed =
            super::super::fakes::Feed::observed_at(super::sample::NOW_MS.saturating_sub(60_001));
    })?;
    let unknown_revocation = signing(|root, _protection| {
        root.adapters.feed.revocation =
            neural_stream_memory_ir_core::operations::Revocation::Unknown;
    })?;
    let key_loss = signing(|root, _protection| {
        root.adapters.custody.key.state = neural_stream_memory_ir_core::operations::KeyState::Lost;
    })?;
    let infrastructure = signing(|root, _protection| {
        root.adapters.custody.class = super::super::interfaces::FactClass::InfrastructureObject;
    })?;
    let control = |value| Some(value);
    let mut checks = vec![
        authority_check(
            Expectation {
                id: "stale-policy",
                expected: "Denied(StalePolicy)",
            },
            control(neural_stream_memory_ir_core::operations::Control::StalePolicy),
            stale_policy,
        ),
        authority_check(
            Expectation {
                id: "stale-revocation",
                expected: "Denied(StaleRevocation)",
            },
            control(neural_stream_memory_ir_core::operations::Control::StaleRevocation),
            stale_revocation,
        ),
        authority_check(
            Expectation {
                id: "unknown-revocation",
                expected: "Denied(UnknownRevocation)",
            },
            control(neural_stream_memory_ir_core::operations::Control::UnknownRevocation),
            unknown_revocation,
        ),
        authority_check(
            Expectation {
                id: "key-loss",
                expected: "Denied(KeyLost)",
            },
            control(neural_stream_memory_ir_core::operations::Control::KeyLoss),
            key_loss,
        ),
        authority_check(
            Expectation {
                id: "infrastructure-object",
                expected: "InfrastructureValue",
            },
            None,
            infrastructure,
        ),
    ];
    checks[4].requirement = "memory_operations.ports";
    debug_assert_eq!(checks.len(), 5);
    Ok(checks)
}

fn composition_checks() -> Result<Vec<super::Check>, super::super::Error> {
    let mut discovered = super::sample::selection();
    discovered
        .declared
        .bindings
        .retain(|row| row.service != neural_stream_memory_ir_core::operations::Service::Writer);
    debug_assert!(discovered.frozen.bindings.len() > discovered.declared.bindings.len());
    let refused = super::super::compose(&discovered, super::sample::adapters())
        .err()
        .ok_or(super::super::Error::Fixture("writerless profile composed"))?;
    let model_signing = neural_stream_memory_ir_core::operations::Trust {
        service: neural_stream_memory_ir_core::operations::Service::Proposer,
        effect: neural_stream_memory_ir_core::operations::Effect::Sign,
    };
    debug_assert!(!neural_stream_memory_ir_core::operations::is_permitted(
        model_signing
    ));
    let mut over_trusted = super::sample::selection();
    over_trusted.frozen.trust.push(model_signing);
    over_trusted.declared.trust.push(model_signing);
    let over_trust = neural_stream_memory_ir_core::operations::compose(&over_trusted);
    let mut joins = super::sample::joins();
    let query = joins
        .iter_mut()
        .find(|join| join.service == neural_stream_memory_ir_core::operations::Service::Query)
        .ok_or(super::super::Error::Fixture("query join"))?;
    query.observed.schema = super::sample::Domain("schema").named("memory-ir-payload-v1");
    let root = super::sample::root()?;
    let joined = super::super::drills::join_all(&root, &joins);
    let drifted = joined.iter().find_map(|row| row.err());
    Ok(vec![
        super::Check {
            id: "missing-writer",
            control: None,
            requirement: "memory_operations.composition",
            expected: "MissingWriter",
            observed: super::super::label(&refused.error),
            is_holding: refused.adapters.writer.operation_count == 0,
        },
        super::Check {
            id: "model-signing-authority",
            control: None,
            requirement: "memory_operations.authority",
            expected: "ProfileInvalid",
            observed: over_trust
                .err()
                .map_or_else(String::new, |error| super::super::label(&error)),
            is_holding: true,
        },
        super::Check {
            id: "identity-drift",
            control: Some(neural_stream_memory_ir_core::operations::Control::IdentityDrift),
            requirement: "memory_operations.identity",
            expected: "Changed(Schema)",
            observed: drifted.map_or_else(String::new, |mismatch| super::super::label(&mismatch)),
            is_holding: joined.iter().filter(|row| row.is_err()).count() == 1,
        },
    ])
}

fn rollout_checks() -> Result<Vec<super::Check>, super::super::Error> {
    let mut root = super::sample::root()?;
    let regressed = super::super::drills::expand(
        &mut root,
        &super::sample::candidate(super::sample::REGRESSED_BYTE),
    )?;
    debug_assert_eq!(
        regressed.canary.release,
        super::super::id(super::sample::REGRESSED_BYTE)
    );
    let predecessor = super::super::id(super::sample::PREDECESSOR_BYTE);
    let mut unverified = super::sample::candidate(super::sample::RELEASE_BYTE);
    unverified.predecessor.is_verified = false;
    debug_assert_eq!(unverified.predecessor.identity, predecessor);
    let mut fresh = super::sample::root()?;
    let unverified = super::super::drills::expand(&mut fresh, &unverified)?;
    let label = |decision: Result<_, neural_stream_memory_ir_core::operations::TrafficDenial>| {
        decision.map_or_else(
            |denial| super::super::label(&denial),
            |_traffic: neural_stream_memory_ir_core::operations::Traffic| "Expanded".to_string(),
        )
    };
    Ok(vec![
        super::Check {
            id: "canary-regression",
            control: Some(neural_stream_memory_ir_core::operations::Control::CanaryRegression),
            requirement: "memory_operations.rollout",
            expected: "GateFailed(Authority)",
            observed: label(regressed.decision),
            is_holding: regressed.canary.throughput_delta_ppm > 0
                && regressed.routes.active == predecessor
                && regressed.routes.canary.is_none(),
        },
        super::Check {
            id: "unverified-predecessor",
            control: None,
            requirement: "memory_operations.rollout",
            expected: "PredecessorUnverified",
            observed: label(unverified.decision),
            is_holding: unverified.routes.active == predecessor,
        },
    ])
}

fn observation_checks() -> Result<Vec<super::Check>, super::super::Error> {
    let mut root = super::sample::root()?;
    let operational = neural_stream_memory_ir_core::operations::Sensitivity::Operational;
    let trace = super::sample::reviewed::record(
        neural_stream_memory_ir_core::operations::Signal::Trace,
        &[
            (operational, 40),
            (
                neural_stream_memory_ir_core::operations::Sensitivity::Credential,
                300,
            ),
        ],
    );
    let payload = super::sample::reviewed::record(
        neural_stream_memory_ir_core::operations::Signal::Log,
        &[
            (operational, 40),
            (
                neural_stream_memory_ir_core::operations::Sensitivity::EvidencePayload,
                128,
            ),
        ],
    );
    debug_assert!(trace.fields.iter().any(|field| {
        field.sensitivity == neural_stream_memory_ir_core::operations::Sensitivity::Credential
    }));
    debug_assert!(payload.fields.iter().any(|field| {
        field.sensitivity == neural_stream_memory_ir_core::operations::Sensitivity::EvidencePayload
    }));
    let redacted = super::super::drills::emit(&mut root, &trace, super::sample::reviewed::BOUNDS)?;
    let collected_count = root.adapters.collector.exports.len();
    let refused = super::super::drills::emit(&mut root, &payload, super::sample::reviewed::BOUNDS)?;
    let is_credential_free = root.adapters.collector.exports.iter().all(|export| {
        export.fields.iter().all(|field| {
            field.sensitivity != neural_stream_memory_ir_core::operations::Sensitivity::Credential
        })
    });
    let redacted_label = if let super::super::drills::Emitted::Exported(export) = &redacted {
        format!("redacted={}", export.redacted_field_count)
    } else {
        super::super::label(&redacted)
    };
    Ok(vec![
        super::Check {
            id: "secret-log",
            control: Some(neural_stream_memory_ir_core::operations::Control::SecretLog),
            requirement: "memory_operations.observability",
            expected: "redacted=1",
            observed: redacted_label,
            is_holding: is_credential_free && collected_count == 1,
        },
        super::Check {
            id: "payload-log",
            control: None,
            requirement: "memory_operations.observability",
            expected: "Refused(EvidencePayload)",
            observed: super::super::label(&refused),
            is_holding: root.adapters.collector.exports.len() == collected_count,
        },
    ])
}

/// Run every composition, authority, identity, rollout, and observation control.
pub(super) fn run() -> Result<Vec<super::ControlRow>, super::super::Error> {
    let mut checks = composition_checks()?;
    checks.extend(authority_checks()?);
    checks.extend(rollout_checks()?);
    checks.extend(observation_checks()?);
    checks.push(super::coverage_check());
    debug_assert_eq!(checks.len(), 13);
    let rows: Vec<super::ControlRow> = checks.into_iter().map(super::row).collect();
    debug_assert!(rows.iter().all(|row| !row.id.is_empty()));
    Ok(rows)
}
