//! Deterministic validation and conflict policy over the reviewed memory policy.

const POLICY_BYTES: &[u8] = include_bytes!("../../../../../config/generated/memory-policy.json");
const MANIFEST_BYTES: &[u8] =
    include_bytes!("../../../../../config/generated/memory-policy.manifest.json");

/// Current time for every conflict decision.
pub(super) const DECISION_TIME: i64 = 200;

fn text(
    value: &str,
) -> Result<neural_stream_memory_ir_contracts_core::contracts::DomainText, super::super::Error> {
    neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("pilot", value)
        .map_err(|_error| super::super::Error::Fixture("domain text"))
}

/// Load the reviewed Nickel-exported memory policy.
///
/// # Errors
///
/// Returns a fixture error when the committed export fails its manifest.
pub(super) fn reviewed_policy()
-> Result<neural_stream_memory_ir_policy_core::resolution::MemoryPolicy, super::super::Error> {
    crate::configuration::load_reviewed_policy(MANIFEST_BYTES, POLICY_BYTES)
        .map(crate::configuration::LoadedPolicy::into_policy)
        .map_err(|_error| super::super::Error::Fixture("reviewed memory policy"))
}

pub(super) const fn support(
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> neural_stream_memory_ir_policy_core::resolution::EvidenceFact {
    neural_stream_memory_ir_policy_core::resolution::EvidenceFact {
        identity,
        admitted: true,
        retracted: false,
        valid_until: Some(100_000),
    }
}

fn claim(
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    support: Vec<neural_stream_memory_ir_policy_core::resolution::EvidenceFact>,
) -> Result<neural_stream_memory_ir_policy_core::resolution::ClaimFacts, super::super::Error> {
    Ok(
        neural_stream_memory_ir_policy_core::resolution::ClaimFacts {
            identity,
            family:
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim,
            source_authority: text("research-observer")?,
            source_scope: text("memory-evidence")?,
            confidence: neural_stream_memory_ir_contracts_core::Confidence::from_confidence_ppm(
                800_000,
            )
            .map_err(|_error| super::super::Error::Fixture("confidence"))?,
            salience: neural_stream_memory_ir_contracts_core::Salience::from_salience_ppm(500_000)
                .map_err(|_error| super::super::Error::Fixture("salience"))?,
            recorded_at: 100,
            valid_until: Some(100_000),
            support,
            counterexamples: Vec::new(),
        },
    )
}

/// Resolver authority observed for the pilot.
pub(super) fn actor(
    capability: neural_stream_memory_ir_policy_core::resolution::ResolverCapability,
) -> neural_stream_memory_ir_policy_core::resolution::ActorFacts {
    neural_stream_memory_ir_policy_core::resolution::ActorFacts {
        decision_identity: super::super::id(0x49),
        capabilities: vec![capability],
        observed_at: 100,
        valid_until: 100_000,
        model_recommendation: None,
    }
}

pub(super) fn target(
    plan: &neural_stream_memory_ir_core::patch::ValidationPlan,
    family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
) -> Option<neural_stream_memory_ir_contracts_core::ContentIdentity> {
    plan.candidate
        .operations
        .iter()
        .filter_map(|operation| operation.target.as_ref())
        .find(|binding| binding.family == family)
        .map(|binding| binding.identity)
}

/// Decide the patch conflict under the reviewed policy.
pub(super) fn validation(run: &mut super::Run) -> Result<super::Step, super::super::Error> {
    let plan = run
        .context
        .patch
        .as_ref()
        .ok_or(super::super::Error::Fixture("patch plan"))?;
    let family = neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim;
    let conflict_family =
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Conflict;
    let (Some(winner), Some(conflict)) = (target(plan, family), target(plan, conflict_family))
    else {
        return Ok(super::Step::Denied(
            "validation:patch-targets-missing".to_string(),
        ));
    };
    let evidence = run
        .context
        .evidence
        .iter()
        .map(|entry| entry.0)
        .collect::<Vec<_>>();
    let [observation, assertion, execution] = evidence[..] else {
        return Ok(super::Step::Denied(
            "validation:evidence-incomplete".to_string(),
        ));
    };
    let rival_identity = super::super::id(0x35);
    let mut rival_support = vec![support(assertion)];
    if run.control == super::Control::UnresolvedConflict {
        rival_support.push(support(super::super::id(0x37)));
    }
    let claims = vec![
        claim(winner, vec![support(observation), support(execution)])?,
        claim(rival_identity, rival_support)?,
    ];
    debug_assert_eq!(claims.len(), 2);
    debug_assert_ne!(winner, rival_identity);
    let policy = reviewed_policy()?;
    let open = open_state(conflict, &claims);
    let resolver =
        actor(neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Resolve);
    let resolution = match decide(&policy, &open, &claims, &resolver, 0x90) {
        Ok(neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Resolve(plan)) => {
            plan
        }
        other => return Ok(super::Step::Denied(format!("validation:{other:?}"))),
    };
    if run.control == super::Control::ReopenedConflict {
        return Ok(reopened_before_commit(
            &policy,
            &resolution.next_state,
            &claims,
        ));
    }
    let input = super::super::bind(
        "neural-stream.pilot-conflict-input.v1",
        &[conflict, winner, rival_identity],
    );
    Ok(resolved(
        run,
        resolution,
        claims,
        [input, policy.identity()],
    ))
}

/// Retract the winner's first support before commit; the resolution must reopen.
fn reopened_before_commit(
    policy: &neural_stream_memory_ir_policy_core::resolution::MemoryPolicy,
    resolved_state: &neural_stream_memory_ir_policy_core::resolution::ConflictState,
    claims: &[neural_stream_memory_ir_policy_core::resolution::ClaimFacts],
) -> super::Step {
    let mut retracted = claims.to_vec();
    if let Some(fact) = retracted
        .first_mut()
        .and_then(|facts| facts.support.first_mut())
    {
        fact.retracted = true;
    }
    let reopener =
        actor(neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Reopen);
    let reopened = decide(policy, resolved_state, &retracted, &reopener, 0x92);
    super::Step::Denied(format!("validation:{reopened:?}"))
}

/// Record the resolved conflict and offer its observation.
fn resolved(
    run: &mut super::Run,
    resolution: neural_stream_memory_ir_policy_core::resolution::TransitionPlan,
    claims: Vec<neural_stream_memory_ir_policy_core::resolution::ClaimFacts>,
    bound: [neural_stream_memory_ir_contracts_core::ContentIdentity; 2],
) -> super::Step {
    let [input, policy] = bound;
    let output = super::super::Domain("neural-stream.pilot-resolution.v1")
        .named(&format!("{:?}", resolution.effect));
    let authority = resolution.effect.authority_decision_identity;
    let detail = format!(
        "selected={:?}",
        resolution.effect.selected_claim.map(super::super::hex)
    );
    run.context.resolution = Some(resolution);
    run.context.claims = claims;
    super::observed([input, output, policy, authority], detail)
}

fn open_state(
    conflict: neural_stream_memory_ir_contracts_core::ContentIdentity,
    claims: &[neural_stream_memory_ir_policy_core::resolution::ClaimFacts],
) -> neural_stream_memory_ir_policy_core::resolution::ConflictState {
    let mut evidence = claims
        .iter()
        .flat_map(|facts| facts.support.iter().map(|fact| fact.identity))
        .collect::<Vec<_>>();
    evidence.sort();
    evidence.dedup();
    neural_stream_memory_ir_policy_core::resolution::ConflictState::Open(
        neural_stream_memory_ir_policy_core::resolution::OpenState {
            conflict_identity: conflict,
            claims: claims.iter().map(|facts| facts.identity).collect(),
            evidence,
        },
    )
}

/// Decide one conflict request at the pilot decision time.
pub(super) fn decide(
    policy: &neural_stream_memory_ir_policy_core::resolution::MemoryPolicy,
    state: &neural_stream_memory_ir_policy_core::resolution::ConflictState,
    claims: &[neural_stream_memory_ir_policy_core::resolution::ClaimFacts],
    actor: &neural_stream_memory_ir_policy_core::resolution::ActorFacts,
    transition_byte: u8,
) -> Result<
    neural_stream_memory_ir_policy_core::resolution::ConflictDecision,
    neural_stream_memory_ir_policy_core::resolution::PolicyError,
> {
    debug_assert!(!claims.is_empty());
    debug_assert!(actor.valid_until > DECISION_TIME);
    let conflict_identity = match state {
        neural_stream_memory_ir_policy_core::resolution::ConflictState::Open(open) => {
            open.conflict_identity
        }
        neural_stream_memory_ir_policy_core::resolution::ConflictState::Resolved(resolved) => {
            resolved.conflict_identity
        }
        neural_stream_memory_ir_policy_core::resolution::ConflictState::Abstained(abstained) => {
            abstained.conflict_identity
        }
        neural_stream_memory_ir_policy_core::resolution::ConflictState::Reopened(reopened) => {
            reopened.conflict_identity
        }
    };
    neural_stream_memory_ir_policy_core::resolution::decide_conflict(
        neural_stream_memory_ir_policy_core::resolution::ConflictRequest {
            policy,
            policy_identity: Some(policy.identity()),
            conflict_identity,
            prior_state: state,
            claims,
            actor,
            current_time: Some(DECISION_TIME),
            transition_artifact_identity: super::super::id(transition_byte),
            event_identity: super::super::id(transition_byte.wrapping_add(1)),
        },
    )
}

/// Decide whether retracting one support reopens the committed resolution.
pub(super) fn reopen(
    run: &super::Run,
    retracted: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<String, super::super::Error> {
    let resolution = run
        .context
        .resolution
        .as_ref()
        .ok_or(super::super::Error::Fixture("resolution"))?;
    debug_assert!(!super::super::is_zero(retracted));
    let mut claims = run.context.claims.clone();
    for fact in claims.iter_mut().flat_map(|facts| facts.support.iter_mut()) {
        fact.retracted = fact.identity == retracted;
    }
    debug_assert!(
        claims
            .iter()
            .flat_map(|facts| facts.support.iter())
            .any(|fact| fact.retracted)
    );
    let policy = reviewed_policy()?;
    let reopener =
        actor(neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Reopen);
    let decision = decide(&policy, &resolution.next_state, &claims, &reopener, 0x94);
    Ok(match decision {
        Ok(neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Reopen(plan)) => {
            format!("reopened:{:?}", plan.effect.status)
        }
        other => format!("not-reopened:{other:?}"),
    })
}

#[cfg(test)]
mod tests {
    fn claims() -> Result<
        Vec<neural_stream_memory_ir_policy_core::resolution::ClaimFacts>,
        super::super::super::Error,
    > {
        Ok(vec![
            super::claim(
                super::super::super::id(0x32),
                vec![
                    super::support(super::super::super::id(0x30)),
                    super::support(super::super::super::id(0x33)),
                ],
            )?,
            super::claim(
                super::super::super::id(0x35),
                vec![super::support(super::super::super::id(0x31))],
            )?,
        ])
    }

    fn expiring_claims(
        valid_until: i64,
    ) -> Result<
        Vec<neural_stream_memory_ir_policy_core::resolution::ClaimFacts>,
        super::super::super::Error,
    > {
        let mut claims = claims()?;
        for fact in claims.iter_mut().flat_map(|claim| claim.support.iter_mut()) {
            fact.valid_until = Some(valid_until);
        }
        Ok(claims)
    }

    fn resolve_actor(
        valid_until: i64,
    ) -> neural_stream_memory_ir_policy_core::resolution::ActorFacts {
        let mut actor = super::actor(
            neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Resolve,
        );
        actor.valid_until = valid_until;
        actor
    }

    #[test]
    // Conflict evidence is unique and ordered by content identity.
    fn open_state_sorts_and_deduplicates_evidence() -> Result<(), super::super::super::Error> {
        let claims = vec![
            super::claim(
                super::super::super::id(0x32),
                vec![
                    super::support(super::super::super::id(0x33)),
                    super::support(super::super::super::id(0x31)),
                ],
            )?,
            super::claim(
                super::super::super::id(0x35),
                vec![
                    super::support(super::super::super::id(0x32)),
                    super::support(super::super::super::id(0x33)),
                ],
            )?,
        ];
        let state = super::open_state(super::super::super::id(0x39), &claims);
        let evidence = match state {
            neural_stream_memory_ir_policy_core::resolution::ConflictState::Open(open) => {
                open.evidence
            }
            _ => return Err(super::super::super::Error::Fixture("open conflict state")),
        };
        assert_eq!(
            evidence,
            [
                super::super::super::id(0x31),
                super::super::super::id(0x32),
                super::super::super::id(0x33),
            ]
        );
        Ok(())
    }

    #[test]
    // Evidence expiring at the decision time cannot contribute support.
    fn support_expiring_at_decision_time_is_excluded() -> Result<(), super::super::super::Error> {
        let claims = expiring_claims(200)?;
        let actor = resolve_actor(100_000);
        let state = super::open_state(super::super::super::id(0x38), &claims);
        let policy = super::reviewed_policy()?;
        let reason =
            super::decide(&policy, &state, &claims, &actor, 0x90).map(|decision| match decision {
                neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Abstain(
                    plan,
                ) => match plan.next_state {
                    neural_stream_memory_ir_policy_core::resolution::ConflictState::Abstained(
                        abstained,
                    ) => Some(abstained.reason),
                    _ => None,
                },
                _ => None,
            });
        assert_eq!(
            reason,
            Ok(Some(
                neural_stream_memory_ir_policy_core::resolution::AbstentionReason::InsufficientSupport
            ))
        );
        Ok(())
    }

    #[test]
    // Evidence remains valid immediately before its exclusive expiry boundary.
    fn support_expiring_after_decision_time_still_resolves()
    -> Result<(), super::super::super::Error> {
        let claims = expiring_claims(201)?;
        let winner = claims[0].identity;
        let actor = resolve_actor(100_000);
        let state = super::open_state(super::super::super::id(0x38), &claims);
        let policy = super::reviewed_policy()?;
        let selected =
            super::decide(&policy, &state, &claims, &actor, 0x90).map(|decision| match decision {
                neural_stream_memory_ir_policy_core::resolution::ConflictDecision::Resolve(
                    plan,
                ) => plan.effect.selected_claim,
                _ => None,
            });
        assert_eq!(selected, Ok(Some(winner)));
        Ok(())
    }
}
