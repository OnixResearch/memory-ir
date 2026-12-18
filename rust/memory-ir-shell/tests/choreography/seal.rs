#[derive(Clone, Copy)]
pub struct ViewBindings<'a> {
    lineage: &'a str,
    durable_binding: &'a str,
    adapter: &'a str,
    services: &'a str,
}

fn expected_views(
    bindings: ViewBindings<'_>,
) -> Vec<animus_session_core::runtime_authority_seal::RuntimeAuthorityExpectedViewDraft<'_>> {
    animus_session_core::runtime_authority_seal::RuntimeAuthorityViewClass::ALL
        .into_iter()
        .map(|class| {
            animus_session_core::runtime_authority_seal::RuntimeAuthorityExpectedViewDraft {
                class,
                identity: view_identity(class, bindings),
            }
        })
        .collect()
}

fn observed_views(
    bindings: ViewBindings<'_>,
) -> Vec<animus_session_core::runtime_authority_seal::RuntimeAuthorityObservedViewDraft<'_>> {
    animus_session_core::runtime_authority_seal::RuntimeAuthorityViewClass::ALL
        .into_iter()
        .map(|class| {
            animus_session_core::runtime_authority_seal::RuntimeAuthorityObservedViewDraft {
                class,
                identity: view_identity(class, bindings),
                status: animus_session_core::runtime_authority_seal::RuntimeAuthorityObservationStatus::Current,
            }
        })
        .collect()
}

pub fn view_identity<'a>(
    class: animus_session_core::runtime_authority_seal::RuntimeAuthorityViewClass,
    bindings: ViewBindings<'a>,
) -> &'a str {
    match class {
        animus_session_core::runtime_authority_seal::RuntimeAuthorityViewClass::SessionLineage => {
            bindings.lineage
        }
        animus_session_core::runtime_authority_seal::RuntimeAuthorityViewClass::DurableBinding => {
            bindings.durable_binding
        }
        animus_session_core::runtime_authority_seal::RuntimeAuthorityViewClass::AdapterCohort => {
            bindings.adapter
        }
        animus_session_core::runtime_authority_seal::RuntimeAuthorityViewClass::RuntimeServices => {
            bindings.services
        }
        animus_session_core::runtime_authority_seal::RuntimeAuthorityViewClass::AuthorityProfile
        | animus_session_core::runtime_authority_seal::RuntimeAuthorityViewClass::EnforcementObservation
        | animus_session_core::runtime_authority_seal::RuntimeAuthorityViewClass::OperationSet
        | animus_session_core::runtime_authority_seal::RuntimeAuthorityViewClass::ResourceProfile
        | animus_session_core::runtime_authority_seal::RuntimeAuthorityViewClass::ResourceBudget => {
            crate::support::FIXED
        }
    }
}

fn authority_plan(
    session: &neural_stream_memory_ir_core::choreography::SessionState,
    actor: neural_stream_memory_ir_core::choreography::ActorIdentity,
    role: neural_stream_memory_ir_core::choreography::MemoryRole,
    capabilities: &neural_stream_memory_ir_shell::choreography::RuntimeCapabilityRequest,
) -> Result<animus_session_core::runtime_authority_seal::RuntimeAuthoritySealPlan, &'static str> {
    authority_plan_with(
        session,
        actor,
        role,
        capabilities,
        AuthorityOverrides::default(),
    )
}

#[derive(Default)]
struct AuthorityOverrides<'a> {
    session_id: Option<&'a str>,
    lineage: Option<&'a str>,
    durable_binding: Option<&'a str>,
    adapter: Option<&'a str>,
    services: Option<&'a str>,
}

fn authority_plan_with(
    session: &neural_stream_memory_ir_core::choreography::SessionState,
    actor: neural_stream_memory_ir_core::choreography::ActorIdentity,
    role: neural_stream_memory_ir_core::choreography::MemoryRole,
    capabilities: &neural_stream_memory_ir_shell::choreography::RuntimeCapabilityRequest,
    overrides: AuthorityOverrides<'_>,
) -> Result<animus_session_core::runtime_authority_seal::RuntimeAuthoritySealPlan, &'static str> {
    let operations =
        neural_stream_memory_ir_shell::choreography::authority_operation_identities(capabilities)
            .map_err(|_error| "operation identities must validate")?;
    let operation_refs = operations.iter().map(String::as_str).collect::<Vec<_>>();
    let resources = [crate::support::FIXED];
    let expected_binding = neural_stream_memory_ir_shell::choreography::authority_binding_identity(
        session,
        actor,
        role,
        crate::support::location_for(role),
    );
    let expected_session_id = crate::support::identity_hex(session.session().bytes());
    let expected_lineage = crate::support::identity_hex(session.protocol().bytes());
    let expected_adapter =
        neural_stream_memory_ir_shell::choreography::authority_adapter_identity();
    let expected_services =
        neural_stream_memory_ir_shell::choreography::runtime_services_identity();
    let session_id = overrides.session_id.unwrap_or(expected_session_id.as_str());
    let lineage = overrides.lineage.unwrap_or(expected_lineage.as_str());
    let binding = overrides
        .durable_binding
        .unwrap_or(expected_binding.as_str());
    let adapter = overrides.adapter.unwrap_or(expected_adapter.as_str());
    let services = overrides.services.unwrap_or(expected_services.as_str());
    let view_bindings = ViewBindings {
        lineage,
        durable_binding: binding,
        adapter,
        services,
    };
    let expected = expected_views(view_bindings);
    let observed = observed_views(view_bindings);
    debug_assert!(operations.is_sorted());
    debug_assert_eq!(expected.len(), observed.len());
    animus_session_core::runtime_authority_seal::prepare_runtime_authority_seal(
        animus_session_core::runtime_authority_seal::RuntimeAuthorityUnitDraft {
            session_id,
            dispatch_id: "dispatch.critical-memory-choreography",
            session_lineage_identity: lineage,
            durable_binding_identity: binding,
            authority_profile_identity: crate::support::FIXED,
            enforcement_observation_identity: crate::support::FIXED,
            operation_set_identity: crate::support::FIXED,
            adapter_cohort_identity: adapter,
            resource_profile_identity: crate::support::FIXED,
            resource_budget_identity: crate::support::FIXED,
            runtime_services_identity: services,
            operation_identities: &operation_refs,
            resource_identities: &resources,
            expected_views: &expected,
            observed_views: &observed,
        },
        animus_session_core::runtime_authority_seal::RuntimeAuthorityReceiptDraft {
            sensitive:
                animus_session_core::runtime_authority_seal::RuntimeAuthoritySensitiveDraft {
                    raw_grant: None,
                    descriptor: None,
                    host_path: None,
                    credential: None,
                    prompt: None,
                    provider_payload: None,
                    tool_body: None,
                    model_output: None,
                    environment_value: None,
                },
            semantic_claims: &[],
        },
    )
    .map_err(|_error| "authority plan must validate")
}

fn authority_inputs() -> Result<
    (
        neural_stream_memory_ir_core::choreography::SessionState,
        neural_stream_memory_ir_core::choreography::ActorIdentity,
        neural_stream_memory_ir_core::choreography::MemoryRole,
        neural_stream_memory_ir_core::choreography::OperationIdentity,
        neural_stream_memory_ir_shell::choreography::RuntimeCapabilityRequest,
    ),
    &'static str,
> {
    let compiled = neural_stream_memory_ir_shell::choreography::compile_protocol(
        neural_stream_memory_ir_core::choreography::CriticalProtocol::ToolEffect,
    )
    .map_err(|_error| "protocol must compile")?;
    let session = crate::support::state(&compiled)?;
    let actor = neural_stream_memory_ir_core::choreography::ActorIdentity::from_bytes([92; 32]);
    let role = neural_stream_memory_ir_core::choreography::MemoryRole::Executor;
    let protected = compiled
        .contract()
        .routes()
        .iter()
        .find_map(|route| route.protected_operation())
        .ok_or("protected operation must exist")?;
    let capabilities = neural_stream_memory_ir_shell::choreography::RuntimeCapabilityRequest {
        can_join: true,
        can_send: true,
        can_receive: true,
        protected_operations: vec![protected],
    };
    Ok((session, actor, role, protected, capabilities))
}

fn sealed_unit(
    plan: &animus_session_core::runtime_authority_seal::RuntimeAuthoritySealPlan,
) -> Result<animus_session_core::runtime_authority_seal::RuntimeAuthorityUnit, &'static str> {
    animus_session_core::runtime_authority_seal::commit_runtime_authority_seal(
        plan,
        plan.receipt().receipt_identity.as_str(),
    )
    .map_err(|_error| "authority unit must seal")
}

fn assert_binding_rejected(
    unit: &animus_session_core::runtime_authority_seal::RuntimeAuthorityUnit,
    session: &neural_stream_memory_ir_core::choreography::SessionState,
    actor: neural_stream_memory_ir_core::choreography::ActorIdentity,
    role: neural_stream_memory_ir_core::choreography::MemoryRole,
    capabilities: neural_stream_memory_ir_shell::choreography::RuntimeCapabilityRequest,
) {
    assert_eq!(
        neural_stream_memory_ir_shell::choreography::bind_animus_authority(
            neural_stream_memory_ir_shell::choreography::AuthorityBindingRequest {
                unit,
                state: session,
                actor,
                role,
                location: crate::support::location_for(role),
                capabilities,
            },
        ),
        Err(
            neural_stream_memory_ir_shell::choreography::ChoreographyFailure::AuthoritySealMismatch
        )
    );
}

#[test]
fn sealed_animus_scope_maps_to_current_session_facts() -> crate::support::TestResult {
    let compiled = neural_stream_memory_ir_shell::choreography::compile_protocol(
        neural_stream_memory_ir_core::choreography::CriticalProtocol::ToolEffect,
    )
    .map_err(|_error| "protocol must compile")?;
    let session = crate::support::state(&compiled)?;
    let actor = neural_stream_memory_ir_core::choreography::ActorIdentity::from_bytes([92; 32]);
    let role = neural_stream_memory_ir_core::choreography::MemoryRole::Executor;
    let location = crate::support::location_for(role);
    let protected = compiled
        .contract()
        .routes()
        .iter()
        .find_map(|route| route.protected_operation())
        .ok_or("protected operation must exist")?;
    let capabilities = neural_stream_memory_ir_shell::choreography::RuntimeCapabilityRequest {
        can_join: true,
        can_send: true,
        can_receive: true,
        protected_operations: vec![protected],
    };
    let plan = authority_plan(&session, actor, role, &capabilities)?;
    let unit = animus_session_core::runtime_authority_seal::commit_runtime_authority_seal(
        &plan,
        plan.receipt().receipt_identity.as_str(),
    )
    .map_err(|_error| "authority unit must seal")?;
    let facts = neural_stream_memory_ir_shell::choreography::bind_animus_authority(
        neural_stream_memory_ir_shell::choreography::AuthorityBindingRequest {
            unit: &unit,
            state: &session,
            actor,
            role,
            location,
            capabilities: capabilities.clone(),
        },
    )
    .map_err(|_error| "sealed unit must bind")?;
    assert!(facts.capabilities.can_join);
    assert!(facts.capabilities.can_send);
    assert!(facts.capabilities.can_receive);
    assert_eq!(facts.location, location);
    assert_eq!(facts.capabilities.operations(), [protected]);

    assert_narrow_scope_rejected(&unit, &session, actor, role, protected);
    assert_eq!(
        neural_stream_memory_ir_shell::choreography::bind_animus_authority(
            neural_stream_memory_ir_shell::choreography::AuthorityBindingRequest {
                unit: plan.unit(),
                state: &session,
                actor,
                role,
                location,
                capabilities,
            },
        ),
        Err(
            neural_stream_memory_ir_shell::choreography::ChoreographyFailure::AuthoritySealMismatch
        )
    );
    Ok(())
}

fn assert_narrow_scope_rejected(
    unit: &animus_session_core::runtime_authority_seal::RuntimeAuthorityUnit,
    session: &neural_stream_memory_ir_core::choreography::SessionState,
    actor: neural_stream_memory_ir_core::choreography::ActorIdentity,
    role: neural_stream_memory_ir_core::choreography::MemoryRole,
    protected: neural_stream_memory_ir_core::choreography::OperationIdentity,
) {
    assert_eq!(
        unit.state(),
        animus_session_core::runtime_authority_seal::RuntimeAuthorityUnitState::Sealed
    );
    let narrower = neural_stream_memory_ir_shell::choreography::RuntimeCapabilityRequest {
        can_join: true,
        can_send: false,
        can_receive: true,
        protected_operations: vec![protected],
    };
    assert_eq!(
        neural_stream_memory_ir_shell::choreography::bind_animus_authority(
            neural_stream_memory_ir_shell::choreography::AuthorityBindingRequest {
                unit,
                state: session,
                actor,
                role,
                location: crate::support::location_for(role),
                capabilities: narrower,
            },
        ),
        Err(
            neural_stream_memory_ir_shell::choreography::ChoreographyFailure::AuthoritySealMismatch
        )
    );
}

fn rejected_binding_override(overrides: AuthorityOverrides<'_>) -> crate::support::TestResult {
    let (session, actor, role, _protected, capabilities) = authority_inputs()?;
    let plan = authority_plan_with(&session, actor, role, &capabilities, overrides)?;
    let unit = sealed_unit(&plan)?;
    assert_binding_rejected(&unit, &session, actor, role, capabilities);
    Ok(())
}

// An Animus unit with a different session identity cannot bind to this session.
#[test]
fn sealed_authority_requires_exact_session_identity() -> crate::support::TestResult {
    let different = crate::support::identity_hex([93; 32]);
    rejected_binding_override(AuthorityOverrides {
        session_id: Some(different.as_str()),
        ..AuthorityOverrides::default()
    })
}

// An Animus unit with a different lineage cannot bind to this protocol.
#[test]
fn sealed_authority_requires_exact_lineage_identity() -> crate::support::TestResult {
    let different = crate::support::identity_hex([94; 32]);
    rejected_binding_override(AuthorityOverrides {
        lineage: Some(different.as_str()),
        ..AuthorityOverrides::default()
    })
}

// An Animus unit with a different adapter cohort cannot bind to this shell.
#[test]
fn sealed_authority_requires_exact_adapter_identity() -> crate::support::TestResult {
    let different = crate::support::identity_hex([95; 32]);
    rejected_binding_override(AuthorityOverrides {
        adapter: Some(different.as_str()),
        ..AuthorityOverrides::default()
    })
}

// An Animus unit with different runtime services cannot bind to this runtime.
#[test]
fn sealed_authority_requires_exact_runtime_services_identity() -> crate::support::TestResult {
    let different = crate::support::identity_hex([96; 32]);
    rejected_binding_override(AuthorityOverrides {
        services: Some(different.as_str()),
        ..AuthorityOverrides::default()
    })
}

// The durable binding must cover the exact actor, role, location, and session.
#[test]
fn sealed_authority_requires_exact_durable_binding() -> crate::support::TestResult {
    let different = crate::support::identity_hex([97; 32]);
    rejected_binding_override(AuthorityOverrides {
        durable_binding: Some(different.as_str()),
        ..AuthorityOverrides::default()
    })
}

// A cancelled unit retains its receipt but is not a currently sealed authority.
#[test]
fn sealed_authority_rejects_nonsealed_state_with_a_receipt() -> crate::support::TestResult {
    let (session, actor, role, _protected, capabilities) = authority_inputs()?;
    let plan = authority_plan(&session, actor, role, &capabilities)?;
    let unit = sealed_unit(&plan)?;
    let cancelled = animus_session_core::runtime_authority_seal::transition_runtime_authority_unit(
        &unit,
        animus_session_core::runtime_authority_seal::RuntimeAuthorityTransition::Cancel,
    )
    .map_err(|_error| "sealed authority must cancel")?;
    assert_eq!(
        cancelled.state(),
        animus_session_core::runtime_authority_seal::RuntimeAuthorityUnitState::Cancelled
    );
    assert!(cancelled.seal_receipt_identity().is_some());
    assert_binding_rejected(&cancelled, &session, actor, role, capabilities);
    Ok(())
}

// Requested join, receive, and protected operations must all survive projection.
#[test]
fn authority_operation_projection_keeps_each_requested_operation() {
    let join = neural_stream_memory_ir_shell::choreography::authority_operation_identities(
        &neural_stream_memory_ir_shell::choreography::RuntimeCapabilityRequest {
            can_join: true,
            can_send: false,
            can_receive: false,
            protected_operations: Vec::new(),
        },
    )
    .unwrap();
    let receive = neural_stream_memory_ir_shell::choreography::authority_operation_identities(
        &neural_stream_memory_ir_shell::choreography::RuntimeCapabilityRequest {
            can_join: false,
            can_send: false,
            can_receive: true,
            protected_operations: Vec::new(),
        },
    )
    .unwrap();
    let protected =
        neural_stream_memory_ir_core::choreography::OperationIdentity::from_bytes([98; 32]);
    let protected_ids =
        neural_stream_memory_ir_shell::choreography::authority_operation_identities(
            &neural_stream_memory_ir_shell::choreography::RuntimeCapabilityRequest {
                can_join: false,
                can_send: false,
                can_receive: false,
                protected_operations: vec![protected],
            },
        )
        .unwrap();
    assert_eq!(
        join,
        vec![effect_identity(
            b"neural-stream.memory-choreography.join.v1"
        )]
    );
    assert_eq!(
        receive,
        vec![effect_identity(
            b"neural-stream.memory-choreography.receive.v1"
        )]
    );
    assert_eq!(
        protected_ids,
        vec![crate::support::identity_hex(protected.bytes())]
    );
}

// Duplicate operation identities are an authority mismatch, not a valid scope.
#[test]
fn authority_operation_projection_rejects_duplicates() {
    let operation =
        neural_stream_memory_ir_core::choreography::OperationIdentity::from_bytes([99; 32]);
    assert_eq!(
        neural_stream_memory_ir_shell::choreography::authority_operation_identities(
            &neural_stream_memory_ir_shell::choreography::RuntimeCapabilityRequest {
                can_join: false,
                can_send: false,
                can_receive: false,
                protected_operations: vec![operation, operation],
            }
        ),
        Err(
            neural_stream_memory_ir_shell::choreography::ChoreographyFailure::AuthoritySealMismatch
        )
    );
}

fn effect_identity(material: &[u8]) -> String {
    kamacite_core::compute_identity(kamacite_core::IdentityDomain::EffectOperation, material)
        .hex
        .as_str()
        .to_string()
}
