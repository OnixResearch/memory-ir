mod denials;

fn request() -> Result<neural_stream_memory_ir_core::summary_zoom::admission::Request, &'static str>
{
    Ok(
        neural_stream_memory_ir_core::summary_zoom::admission::Request {
            principal: super::support::id(3),
            scope: super::support::scope()?,
            ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
            valid_at: 10,
            record_time: 100,
            now: 120,
        },
    )
}

fn facts(
    content: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<neural_stream_memory_ir_core::summary_zoom::admission::Facts, &'static str> {
    Ok(
        neural_stream_memory_ir_core::summary_zoom::admission::Facts {
            content,
            principal: super::support::id(3),
            authority: super::support::id(8),
            policy: super::support::id(73),
            observed_at: 100,
            authority_until: 200,
            authorized: true,
            sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
            scopes: vec![super::support::scope()?],
            derive_use: neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
            derive_purpose:
                neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
            expose_use: neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
            expose_purpose:
                neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
            retention: neural_stream_memory_ir_core::summary_zoom::admission::Retention::Retained,
            valid_time: super::support::time(),
            recorded_at: 10,
            record_until: None,
            status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
            dependencies_valid: true,
            conflict: neural_stream_memory_ir_core::summary_zoom::admission::Conflict::None,
        },
    )
}

fn node_item() -> Result<neural_stream_memory_ir_core::summary_zoom::admission::Item, &'static str>
{
    let mut node = facts(super::support::id(90))?;
    node.status = neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate;
    node.recorded_at = 110;
    Ok(
        neural_stream_memory_ir_core::summary_zoom::admission::Item {
            content: node.content,
            is_node: true,
            record_time: 110,
            recorded_policy: super::support::id(73),
            current_policy: super::support::id(73),
            recorded: node.clone(),
            current: node,
        },
    )
}

fn items() -> Result<Vec<neural_stream_memory_ir_core::summary_zoom::admission::Item>, &'static str>
{
    Ok(vec![
        node_item()?,
        neural_stream_memory_ir_core::summary_zoom::admission::Item {
            content: super::support::id(91),
            is_node: false,
            record_time: 100,
            recorded_policy: super::support::id(73),
            current_policy: super::support::id(73),
            recorded: facts(super::support::id(91))?,
            current: facts(super::support::id(91))?,
        },
    ])
}

#[test]
fn raw_source_admits_without_forging_a_candidate_node() -> Result<(), &'static str> {
    let request = request()?;
    let source = items()?.remove(1);
    let accepted =
        neural_stream_memory_ir_core::summary_zoom::admission::decide_source(&request, &source);
    assert_eq!(
        accepted.visibility,
        neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Available
    );
    assert!(accepted.exclusions.is_empty());
    assert_eq!(
        accepted.effective_sensitivity,
        neural_stream_memory_ir_contracts_core::Sensitivity::Public
    );
    // A source whose current sensitivity rose is treated at the higher level.
    let mut escalated = source.clone();
    escalated.current.sensitivity = neural_stream_memory_ir_contracts_core::Sensitivity::Internal;
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::admission::decide_source(&request, &escalated)
            .effective_sensitivity,
        neural_stream_memory_ir_contracts_core::Sensitivity::Internal
    );
    let mut revoked = source.clone();
    revoked.current.retention =
        neural_stream_memory_ir_core::summary_zoom::admission::Retention::Withdrawn;
    let denied =
        neural_stream_memory_ir_core::summary_zoom::admission::decide_source(&request, &revoked);
    assert_eq!(
        denied.exclusions[0].reason,
        neural_stream_memory_ir_core::summary_zoom::admission::Reason::Retention
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::admission::decide_source(
            &request,
            &items()?[0]
        )
        .visibility,
        neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Unavailable
    );
    Ok(())
}

#[test]
fn every_descendant_and_node_must_admit_in_both_time_frames() -> Result<(), &'static str> {
    let input = request()?;
    let accepted = neural_stream_memory_ir_core::summary_zoom::admission::decide(&input, &items()?);
    assert_eq!(
        accepted.visibility,
        neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Available
    );
    assert!(accepted.exclusions.is_empty());
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::admission::decide(&input, &[]).visibility,
        neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Unavailable
    );
    let mut duplicate_nodes = items()?;
    duplicate_nodes[1].is_node = true;
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::admission::decide(&input, &duplicate_nodes)
            .visibility,
        neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Unavailable
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::admission::decide(&input, &items()?[1..])
            .visibility,
        neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Unavailable
    );
    let mut restricted = items()?;
    restricted[1].current.sensitivity =
        neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    let denied = neural_stream_memory_ir_core::summary_zoom::admission::decide(&input, &restricted);
    assert_eq!(
        denied.visibility,
        neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Unavailable
    );
    assert_eq!(
        denied.exclusions[0].reason,
        neural_stream_memory_ir_core::summary_zoom::admission::Reason::Sensitivity
    );
    assert_eq!(denied.exclusions[0].content, restricted[0].content);
    assert_eq!(denied.exclusions[1].content, restricted[1].content);
    assert_eq!(
        denied.effective_sensitivity,
        neural_stream_memory_ir_contracts_core::Sensitivity::Restricted
    );
    let mut entitled = input.clone();
    entitled.ceiling = neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::admission::decide(&entitled, &restricted)
            .visibility,
        neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Unavailable
    );
    restricted[0].recorded.sensitivity =
        neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    restricted[0].current.sensitivity =
        neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::admission::decide(&entitled, &restricted)
            .visibility,
        neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Available
    );
    Ok(())
}

#[test]
fn scope_and_retention_withdrawal_exclude_node() -> Result<(), &'static str> {
    let input = request()?;
    let mut restricted = items()?;
    restricted[0].recorded.scopes.clear();
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::admission::decide(&input, &restricted)
            .exclusions[0]
            .reason,
        neural_stream_memory_ir_core::summary_zoom::admission::Reason::Scope
    );
    restricted[0] = node_item()?;
    restricted[0].current.retention =
        neural_stream_memory_ir_core::summary_zoom::admission::Retention::Withdrawn;
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::admission::decide(&input, &restricted)
            .exclusions[0]
            .reason,
        neural_stream_memory_ir_core::summary_zoom::admission::Reason::Retention
    );
    Ok(())
}

// The historical observation is checked against its own policy and content, and
// purpose and expose permissions are separate grants.
#[test]
fn recorded_identity_policy_and_each_permission_axis_deny() -> Result<(), &'static str> {
    use neural_stream_memory_ir_core::summary_zoom::admission::{
        decide, Permission, Reason, Visibility,
    };

    let expect = |altered: Vec<neural_stream_memory_ir_core::summary_zoom::admission::Item>,
                  reason: Reason,
                  request: &neural_stream_memory_ir_core::summary_zoom::admission::Request|
     -> Result<(), &'static str> {
        let decision = decide(request, &altered);
        assert_eq!(decision.visibility, Visibility::Unavailable);
        assert_eq!(decision.exclusions[0].reason, reason);
        Ok(())
    };
    let input = request()?;

    let mut foreign_content = items()?;
    foreign_content[1].recorded.content = super::support::id(75);
    expect(foreign_content, Reason::Identity, &input)?;

    let mut recorded_policy = items()?;
    recorded_policy[1].recorded_policy = super::support::id(74);
    expect(recorded_policy, Reason::Policy, &input)?;

    let mut denied_purpose = items()?;
    denied_purpose[1].recorded.derive_purpose = Permission::Unknown;
    expect(denied_purpose, Reason::UseOrPurpose, &input)?;

    let mut denied_expose = items()?;
    denied_expose[1].recorded.expose_use = Permission::Unknown;
    expect(denied_expose, Reason::UseOrPurpose, &input)?;

    let mut zero_policy = items()?;
    zero_policy[1].recorded.policy =
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);
    zero_policy[1].recorded_policy =
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);
    expect(zero_policy, Reason::Policy, &input)?;

    let mut foreign_principal = items()?;
    foreign_principal[1].recorded.principal = super::support::id(44);
    expect(foreign_principal, Reason::Authority, &input)?;

    let mut zero_authority = items()?;
    zero_authority[1].recorded.authority =
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);
    expect(zero_authority, Reason::Authority, &input)?;

    let mut future_observation = items()?;
    future_observation[1].recorded.observed_at = 101;
    expect(future_observation, Reason::Authority, &input)?;

    let mut denied_expose_purpose = items()?;
    denied_expose_purpose[1].recorded.expose_purpose = Permission::Unknown;
    expect(denied_expose_purpose, Reason::UseOrPurpose, &input)?;

    Ok(())
}

// The all-zero content identity is the absent identity: a node, a descendant
// or a raw source carrying it is refused even when both observations repeat it.
#[test]
fn absent_content_identity_denies_node_descendant_and_raw_source() -> Result<(), &'static str> {
    use neural_stream_memory_ir_core::summary_zoom::admission::{
        decide, decide_source, Decision, Exclusion, Item, Reason, Visibility,
    };

    let absent = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);
    let input = request()?;
    let without_identity = |mut item: Item| {
        item.content = absent;
        item.recorded.content = absent;
        item.current.content = absent;
        item
    };
    let decision = |exclusions: Vec<Exclusion>| Decision {
        visibility: if exclusions.is_empty() {
            Visibility::Available
        } else {
            Visibility::Unavailable
        },
        exclusions,
        effective_sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
    };
    let refused = decision(vec![Exclusion {
        content: absent,
        reason: Reason::Identity,
    }]);

    let mut absent_node = items()?;
    absent_node[0] = without_identity(absent_node[0].clone());
    assert_eq!(decide(&input, &absent_node), refused);
    let mut absent_descendant = items()?;
    absent_descendant[1] = without_identity(absent_descendant[1].clone());
    assert_eq!(decide(&input, &absent_descendant), refused);
    assert_eq!(
        decide_source(&input, &without_identity(items()?.remove(1))),
        refused
    );

    // The same node, descendant and source with their nonzero identities admit.
    assert_eq!(decide(&input, &items()?), decision(Vec::new()));
    assert_eq!(
        decide_source(&input, &items()?.remove(1)),
        decision(Vec::new())
    );
    Ok(())
}

// The all-zero principal is the absent identity: a request carrying it is
// refused for the node, each descendant and a raw source, even when every
// observation was made for that same principal.
#[test]
fn absent_request_principal_denies_every_item() -> Result<(), &'static str> {
    use neural_stream_memory_ir_core::summary_zoom::admission::{
        decide, decide_source, Decision, Exclusion, Reason, Visibility,
    };

    let with_principal = |principal| -> Result<_, &'static str> {
        let mut input = request()?;
        input.principal = principal;
        let mut observed = items()?;
        for item in &mut observed {
            item.recorded.principal = principal;
            item.current.principal = principal;
        }
        Ok((input, observed))
    };
    let decision = |exclusions: Vec<Exclusion>| Decision {
        visibility: if exclusions.is_empty() {
            Visibility::Available
        } else {
            Visibility::Unavailable
        },
        exclusions,
        effective_sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
    };

    let (input, observed) = with_principal(
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]),
    )?;
    let denied = |index: usize| Exclusion {
        content: observed[index].content,
        reason: Reason::Authority,
    };
    assert_eq!(
        decide(&input, &observed),
        decision(vec![denied(0), denied(1)])
    );
    assert_eq!(
        decide_source(&input, &observed[1]),
        decision(vec![denied(1)])
    );

    // Another nonzero principal, observed the same way, is admitted.
    let (input, observed) = with_principal(super::support::id(44))?;
    assert_eq!(decide(&input, &observed), decision(Vec::new()));
    assert_eq!(decide_source(&input, &observed[1]), decision(Vec::new()));
    Ok(())
}

// The as-of window is half-open at the recorded boundaries, and no observation
// may be recorded after the current time it claims.
#[test]
fn validity_windows_and_record_times_bind_the_source_epoch() -> Result<(), &'static str> {
    use neural_stream_memory_ir_core::summary_zoom::admission::{decide, Reason, Visibility};

    let expect = |altered: Vec<neural_stream_memory_ir_core::summary_zoom::admission::Item>,
                  request: neural_stream_memory_ir_core::summary_zoom::admission::Request|
     -> Result<(), &'static str> {
        let decision = decide(&request, &altered);
        assert_eq!(decision.visibility, Visibility::Unavailable);
        assert_eq!(decision.exclusions[0].reason, Reason::Time);
        Ok(())
    };

    let mut expired_validity = items()?;
    expired_validity[1].recorded.valid_time.until = Some(10);
    expired_validity[1].current.valid_time.until = Some(10);
    expect(expired_validity, request()?)?;

    let mut not_yet_valid = items()?;
    not_yet_valid[1].recorded.valid_time.from = Some(11);
    expect(not_yet_valid, request()?)?;

    let mut withdrawn_record = items()?;
    withdrawn_record[1].recorded.record_until = Some(100);
    expect(withdrawn_record, request()?)?;

    let mut future_request = request()?;
    future_request.record_time = 130;
    let request_time_decision = decide(&future_request, &items()?[..1]);
    assert_eq!(request_time_decision.visibility, Visibility::Unavailable);
    assert_eq!(request_time_decision.exclusions[0].reason, Reason::Time);

    let mut future_node = items()?;
    future_node[0].record_time = 130;
    expect(future_node, request()?)?;

    let mut at_request_time = request()?;
    at_request_time.record_time = at_request_time.now;
    let mut request_boundary_items = items()?;
    request_boundary_items[1].record_time = at_request_time.record_time;
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::admission::decide(
            &at_request_time,
            &request_boundary_items
        )
        .visibility,
        neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Available
    );
    let mut at_item_time = items()?;
    at_item_time[0].record_time = at_item_time[0].record_time.max(request()?.now);
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::admission::decide(&request()?, &at_item_time)
            .visibility,
        neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Available
    );
    Ok(())
}

// A failed node already has its one exclusion; sensitivity cannot duplicate it.
#[test]
fn sensitivity_does_not_duplicate_an_existing_node_exclusion() -> Result<(), &'static str> {
    let mut input = items()?;
    input[1].recorded.sensitivity = neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    input[1].current.sensitivity = neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    input[0].recorded.retention =
        neural_stream_memory_ir_core::summary_zoom::admission::Retention::Withdrawn;
    let decision =
        neural_stream_memory_ir_core::summary_zoom::admission::decide(&request()?, &input);
    assert_eq!(
        decision
            .exclusions
            .iter()
            .filter(|exclusion| exclusion.content == input[0].content)
            .count(),
        1
    );
    assert_eq!(
        decision
            .exclusions
            .iter()
            .find(|exclusion| exclusion.content == input[0].content)
            .expect("the node's retention failure remains visible")
            .reason,
        neural_stream_memory_ir_core::summary_zoom::admission::Reason::Retention
    );
    Ok(())
}

// A current sensitivity above the principal ceiling keeps its exact audit reason.
#[test]
fn source_sensitivity_refusal_reports_sensitivity() -> Result<(), &'static str> {
    let mut source = items()?.remove(1);
    source.current.sensitivity = neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    let decision =
        neural_stream_memory_ir_core::summary_zoom::admission::decide_source(&request()?, &source);
    assert_eq!(decision.exclusions.len(), 1);
    assert_eq!(
        decision.exclusions[0],
        neural_stream_memory_ir_core::summary_zoom::admission::Exclusion {
            content: source.content,
            reason: neural_stream_memory_ir_core::summary_zoom::admission::Reason::Sensitivity,
        }
    );
    Ok(())
}
