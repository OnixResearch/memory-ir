// r[verify memory_operations.composition]
#[test]
fn reviewed_profile_composes_every_service_with_frozen_ceilings() -> super::support::TestResult {
    let deployment = super::support::deployment()?;
    assert_eq!(deployment.bindings().len(), 16);
    assert_eq!(deployment.ceilings(), super::support::CEILINGS);
    assert_eq!(deployment.authority_epoch(), super::support::id(90));
    assert!(
        deployment.allows(neural_stream_memory_ir_core::operations::Trust {
            service: neural_stream_memory_ir_core::operations::Service::Signer,
            effect: neural_stream_memory_ir_core::operations::Effect::Sign,
        })
    );
    Ok(())
}

// The admitted topology comes back in canonical order whatever order the
// reviewed profile lists it in: bindings in service order, links and trust by
// their services and effect. So the same profile admits one deployment.
#[test]
fn admitted_topology_follows_canonical_order() -> super::support::TestResult {
    let canonical = super::support::deployment()?;
    let mut selection = super::support::selection();
    for profile in [&mut selection.frozen, &mut selection.declared] {
        profile.bindings.reverse();
        profile.links.reverse();
        profile.trust.reverse();
    }
    let reordered = neural_stream_memory_ir_core::operations::compose(&selection)
        .map_err(|_error| "a reordered reviewed profile must compose")?;
    assert_eq!(
        reordered
            .bindings()
            .iter()
            .map(|row| row.service)
            .collect::<Vec<_>>(),
        neural_stream_memory_ir_core::operations::SERVICES
    );
    assert!(reordered
        .links()
        .windows(2)
        .all(|pair| (pair[0].source, pair[0].target) < (pair[1].source, pair[1].target)));
    assert!(reordered
        .trust()
        .windows(2)
        .all(|pair| (pair[0].service, pair[0].effect) < (pair[1].service, pair[1].effect)));
    assert_eq!(reordered, canonical);
    Ok(())
}

// Composition retains only links and trust rows actually declared at startup.
#[test]
fn undeclared_topology_rows_do_not_survive_composition() -> super::support::TestResult {
    let mut selection = super::support::selection();
    let omitted_link = selection.frozen.links[0];
    let omitted_trust = selection.frozen.trust[0];
    selection.declared.links.retain(|row| *row != omitted_link);
    selection.declared.trust.retain(|row| *row != omitted_trust);

    let deployment = neural_stream_memory_ir_core::operations::compose(&selection)
        .map_err(|_error| "declaring a subset of the reviewed topology must compose")?;
    let mut declared_links = selection.declared.links.clone();
    declared_links.sort_by_key(|row| (row.source, row.target));
    let mut declared_trust = selection.declared.trust.clone();
    declared_trust.sort_by_key(|row| (row.service, row.effect));
    assert_eq!(deployment.links(), declared_links.as_slice());
    assert_eq!(deployment.trust(), declared_trust.as_slice());
    assert!(!deployment.links().contains(&omitted_link));
    assert!(!deployment.trust().contains(&omitted_trust));
    Ok(())
}

// r[verify memory_operations.composition]
#[test]
pub(super) fn profile_without_admitted_writer_fails_before_any_repository_operation() {
    let mut discovered = super::support::selection();
    discovered
        .declared
        .bindings
        .retain(|row| row.service != neural_stream_memory_ir_core::operations::Service::Writer);
    let mut unreviewed = super::support::selection();
    unreviewed
        .frozen
        .bindings
        .retain(|row| row.service != neural_stream_memory_ir_core::operations::Service::Writer);
    assert!(discovered.declared.bindings.iter().all(|row| !matches!(
        row.service,
        neural_stream_memory_ir_core::operations::Service::Writer
    )));
    assert!(unreviewed.frozen.bindings.iter().all(|row| !matches!(
        row.service,
        neural_stream_memory_ir_core::operations::Service::Writer
    )));
    let outcomes = [
        neural_stream_memory_ir_core::operations::compose(&discovered),
        neural_stream_memory_ir_core::operations::compose(&unreviewed),
    ];
    assert_eq!(
        outcomes.map(Result::err),
        [
            Some(neural_stream_memory_ir_core::operations::CompositionError::MissingWriter),
            Some(neural_stream_memory_ir_core::operations::CompositionError::MissingWriter),
        ]
    );
}

// r[verify memory_operations.composition]
#[test]
fn substituted_duplicated_and_widened_selections_are_rejected() {
    let mut substituted = super::support::selection();
    substituted.declared.bindings[3].host = super::support::id(250);
    let mut duplicated = super::support::selection();
    let replica = duplicated.declared.bindings[2];
    duplicated.declared.bindings.push(replica);
    let mut linked = super::support::selection();
    let extra_link = neural_stream_memory_ir_core::operations::Link {
        source: neural_stream_memory_ir_core::operations::Service::Proposer,
        target: neural_stream_memory_ir_core::operations::Service::Signer,
    };
    linked.declared.links.push(extra_link);
    let mut widened = super::support::selection();
    widened.declared.ceilings.signing_request_count = 3;
    assert_eq!(
        duplicated.declared.bindings.len(),
        super::support::selection()
            .declared
            .bindings
            .len()
            .saturating_add(1)
    );
    assert_eq!(linked.declared.links.last(), Some(&extra_link));
    let outcomes = [
        neural_stream_memory_ir_core::operations::compose(&substituted),
        neural_stream_memory_ir_core::operations::compose(&duplicated),
        neural_stream_memory_ir_core::operations::compose(&linked),
        neural_stream_memory_ir_core::operations::compose(&widened),
    ];
    assert_eq!(
        outcomes.map(Result::err),
        [
            Some(
                neural_stream_memory_ir_core::operations::CompositionError::UnadmittedBinding(
                    neural_stream_memory_ir_core::operations::Service::Query
                )
            ),
            Some(
                neural_stream_memory_ir_core::operations::CompositionError::DuplicateService(
                    neural_stream_memory_ir_core::operations::Service::Replica
                )
            ),
            Some(
                neural_stream_memory_ir_core::operations::CompositionError::UnadmittedLink(
                    extra_link
                )
            ),
            Some(neural_stream_memory_ir_core::operations::CompositionError::CeilingsMismatch),
        ]
    );
}

// r[verify memory_operations.authority]
#[test]
fn model_signing_authority_is_never_reviewable() {
    let model_signing = neural_stream_memory_ir_core::operations::Trust {
        service: neural_stream_memory_ir_core::operations::Service::Proposer,
        effect: neural_stream_memory_ir_core::operations::Effect::Sign,
    };
    let mut selection = super::support::selection();
    selection.frozen.trust.push(model_signing);
    selection.declared.trust.push(model_signing);
    assert!(!neural_stream_memory_ir_core::operations::is_permitted(
        model_signing
    ));
    assert_eq!(
        neural_stream_memory_ir_core::operations::compose(&selection),
        Err(neural_stream_memory_ir_core::operations::CompositionError::ProfileInvalid)
    );
}

// r[verify memory_operations.identity]
#[test]
fn query_service_with_stale_schema_is_denied_traffic() -> super::support::TestResult {
    let deployment = super::support::deployment()?;
    let query =
        super::support::binding_of(neural_stream_memory_ir_core::operations::Service::Query)?;
    let exact = neural_stream_memory_ir_core::operations::Join {
        service: query.service,
        observed: query.identities,
        host: query.host,
    };
    let mut stale_schema = exact;
    stale_schema.observed.schema = super::support::id(199);
    let mut stale_policy = exact;
    stale_policy.observed.policy = super::support::id(198);
    let mut moved = exact;
    moved.host = super::support::id(251);
    assert_eq!(
        neural_stream_memory_ir_core::operations::admit_traffic(&deployment, &exact),
        Ok(neural_stream_memory_ir_core::operations::Service::Query)
    );
    let outcomes = [stale_schema, stale_policy, moved]
        .map(|join| neural_stream_memory_ir_core::operations::admit_traffic(&deployment, &join));
    assert_eq!(
        outcomes.map(Result::err),
        [
            Some(neural_stream_memory_ir_core::operations::Mismatch::Changed(
                neural_stream_memory_ir_core::operations::Component::Schema
            )),
            Some(neural_stream_memory_ir_core::operations::Mismatch::Changed(
                neural_stream_memory_ir_core::operations::Component::Policy
            )),
            Some(neural_stream_memory_ir_core::operations::Mismatch::Misplaced),
        ]
    );
    Ok(())
}

// r[verify memory_operations.identity]
#[test]
fn every_component_drift_is_detected() -> super::support::TestResult {
    let deployment = super::support::deployment()?;
    let writer =
        super::support::binding_of(neural_stream_memory_ir_core::operations::Service::Writer)?;
    let components = neural_stream_memory_ir_core::operations::COMPONENTS;
    assert_eq!(components.len(), 8);
    for (component, byte) in components.into_iter().zip(230_u8..) {
        let drifted = drift(writer.identities, component, super::support::id(byte));
        let join = neural_stream_memory_ir_core::operations::Join {
            service: writer.service,
            observed: drifted,
            host: writer.host,
        };
        assert_eq!(
            neural_stream_memory_ir_core::operations::admit_traffic(&deployment, &join),
            Err(neural_stream_memory_ir_core::operations::Mismatch::Changed(
                component
            ))
        );
    }
    Ok(())
}

fn drift(
    identities: neural_stream_memory_ir_core::operations::Identities,
    component: neural_stream_memory_ir_core::operations::Component,
    replacement: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> neural_stream_memory_ir_core::operations::Identities {
    let mut drifted = identities;
    let slots = [
        (
            neural_stream_memory_ir_core::operations::Component::Binary,
            &mut drifted.binary,
        ),
        (
            neural_stream_memory_ir_core::operations::Component::Configuration,
            &mut drifted.configuration,
        ),
        (
            neural_stream_memory_ir_core::operations::Component::Policy,
            &mut drifted.policy,
        ),
        (
            neural_stream_memory_ir_core::operations::Component::Schema,
            &mut drifted.schema,
        ),
        (
            neural_stream_memory_ir_core::operations::Component::Protocol,
            &mut drifted.protocol,
        ),
        (
            neural_stream_memory_ir_core::operations::Component::Repository,
            &mut drifted.repository,
        ),
        (
            neural_stream_memory_ir_core::operations::Component::Model,
            &mut drifted.model,
        ),
        (
            neural_stream_memory_ir_core::operations::Component::Adapter,
            &mut drifted.adapter,
        ),
    ];
    assert_eq!(
        slots.len(),
        neural_stream_memory_ir_core::operations::COMPONENTS.len()
    );
    let mut replaced_count = 0_usize;
    for (slot, value) in slots {
        if slot == component {
            *value = replacement;
            replaced_count = replaced_count.saturating_add(1);
        }
    }
    assert_eq!(replaced_count, 1);
    drifted
}

// A reviewed profile may not route one service to itself: the frozen topology is
// structural evidence, and a degenerate link is not a reviewed composition.
#[test]
fn a_self_linked_reviewed_profile_is_invalid() {
    let mut selection = super::support::selection();
    let self_link = neural_stream_memory_ir_core::operations::Link {
        source: neural_stream_memory_ir_core::operations::Service::Signer,
        target: neural_stream_memory_ir_core::operations::Service::Signer,
    };
    selection.frozen.links.push(self_link);
    assert_eq!(
        neural_stream_memory_ir_core::operations::compose(&selection),
        Err(neural_stream_memory_ir_core::operations::CompositionError::ProfileInvalid)
    );
}

// Declared trust entries and the authority epoch must come from the reviewed
// profile; neither may be widened or substituted.
#[test]
fn unadmitted_trust_and_authority_epoch_are_rejected() {
    use neural_stream_memory_ir_core::operations::{
        compose, CompositionError, Effect, Service, Trust,
    };

    let mut extra_trust = super::support::selection();
    let unadmitted = Trust {
        service: Service::Replica,
        effect: Effect::Sign,
    };
    extra_trust.declared.trust.push(unadmitted);
    assert_eq!(
        compose(&extra_trust),
        Err(CompositionError::UnadmittedTrust(unadmitted))
    );

    let mut foreign_epoch = super::support::selection();
    foreign_epoch.declared.authority_epoch = super::support::id(91);
    assert_eq!(
        compose(&foreign_epoch),
        Err(CompositionError::AuthorityEpochMismatch)
    );

    let mut absent_epoch = super::support::selection();
    absent_epoch.frozen.authority_epoch = super::support::id(0);
    assert_eq!(
        compose(&absent_epoch),
        Err(CompositionError::ProfileInvalid)
    );
}

// A profile with matching but absent service identity must not be reviewable.
#[test]
fn unbound_service_identity_invalidates_the_reviewed_profile() {
    use neural_stream_memory_ir_core::operations::{compose, CompositionError, Service};

    let mut selection = super::support::selection();
    for profile in [&mut selection.frozen, &mut selection.declared] {
        let query = profile
            .bindings
            .iter_mut()
            .find(|row| row.service == Service::Query)
            .expect("query binding");
        query.identities.binary = super::support::id(0);
    }
    assert_eq!(compose(&selection), Err(CompositionError::ProfileInvalid));

    let mut extra_unbound = super::support::selection();
    let mut unbound = super::support::binding_of(Service::Query).expect("query binding");
    unbound.identities.binary = super::support::id(0);
    extra_unbound.frozen.bindings.push(unbound);
    assert_eq!(
        compose(&extra_unbound),
        Err(CompositionError::ProfileInvalid)
    );
}

// Only the owning service may hold sign, promote or write; the writer is bound
// exactly once with every identity and host present.
#[test]
fn reserved_effects_and_the_single_writer_are_enforced() {
    use neural_stream_memory_ir_core::operations::{
        compose, CompositionError, Effect, Service, Trust,
    };

    // Signing, promotion and repository writes belong to their owning service; a
    // grant to any other service makes the profile unreviewable.
    for effect in [Effect::Sign, Effect::Promote, Effect::Write] {
        let smuggled = Trust {
            service: Service::Proposer,
            effect,
        };
        let mut overreaching = super::support::selection();
        overreaching.declared.trust.push(smuggled);
        let mut frozen_overreach = super::support::selection();
        frozen_overreach.frozen.trust.push(smuggled);
        assert_eq!(
            compose(&overreaching),
            Err(CompositionError::UnadmittedTrust(smuggled))
        );
        assert_eq!(
            compose(&frozen_overreach),
            Err(CompositionError::ProfileInvalid)
        );
    }

    // Two writers, and a writer whose host is absent, are both refused.
    let mut duplicated_writer = super::support::selection();
    let writer = super::support::profile()
        .bindings
        .into_iter()
        .find(|row| row.service == Service::Writer);
    if let Some(writer) = writer {
        duplicated_writer.declared.bindings.push(writer);
    }
    assert_eq!(
        compose(&duplicated_writer),
        Err(CompositionError::MissingWriter)
    );

    let mut homeless = super::support::selection();
    for row in &mut homeless.frozen.bindings {
        if row.service == Service::Writer {
            row.host = super::support::id(0);
        }
    }
    for row in &mut homeless.declared.bindings {
        if row.service == Service::Writer {
            row.host = super::support::id(0);
        }
    }
    assert_eq!(compose(&homeless), Err(CompositionError::MissingWriter));
}
