const BINDING: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

type TestResult<T> = Result<T, &'static str>;

fn hash(label: &str) -> String {
    blake3::hash(label.as_bytes()).to_hex().to_string()
}

pub(crate) fn expected_views(
    fixed: &str,
) -> Vec<animus_session_core::runtime_authority_seal::RuntimeAuthorityExpectedViewDraft<'_>> {
    animus_session_core::runtime_authority_seal::RuntimeAuthorityViewClass::ALL
        .into_iter()
        .map(|class| {
            animus_session_core::runtime_authority_seal::RuntimeAuthorityExpectedViewDraft {
                class,
                identity: if class
                    == animus_session_core::runtime_authority_seal::RuntimeAuthorityViewClass::DurableBinding
                {
                    BINDING
                } else {
                    fixed
                },
            }
        })
        .collect()
}

pub(crate) fn observed_views(
    fixed: &str,
) -> Vec<animus_session_core::runtime_authority_seal::RuntimeAuthorityObservedViewDraft<'_>> {
    animus_session_core::runtime_authority_seal::RuntimeAuthorityViewClass::ALL
        .into_iter()
        .map(|class| {
            animus_session_core::runtime_authority_seal::RuntimeAuthorityObservedViewDraft {
                class,
                identity: if class
                    == animus_session_core::runtime_authority_seal::RuntimeAuthorityViewClass::DurableBinding
                {
                    BINDING
                } else {
                    fixed
                },
                status: animus_session_core::runtime_authority_seal::RuntimeAuthorityObservationStatus::Current,
            }
        })
        .collect()
}

fn authority_plan(
    operations: &[String],
) -> TestResult<animus_session_core::runtime_authority_seal::RuntimeAuthoritySealPlan> {
    let fixed = hash("repository-authority-view");
    let resource = hash("repository-resource");
    let resources = [resource.as_str()];
    let operation_refs: Vec<&str> = operations.iter().map(String::as_str).collect();
    let expected = expected_views(fixed.as_str());
    let observed = observed_views(fixed.as_str());
    debug_assert!(!operations.is_empty());
    debug_assert_eq!(expected.len(), observed.len());
    animus_session_core::runtime_authority_seal::prepare_runtime_authority_seal(
        animus_session_core::runtime_authority_seal::RuntimeAuthorityUnitDraft {
            session_id: "session.memory-repository",
            dispatch_id: "dispatch.repository-commit",
            session_lineage_identity: fixed.as_str(),
            durable_binding_identity: BINDING,
            authority_profile_identity: fixed.as_str(),
            enforcement_observation_identity: fixed.as_str(),
            operation_set_identity: fixed.as_str(),
            adapter_cohort_identity: fixed.as_str(),
            resource_profile_identity: fixed.as_str(),
            resource_budget_identity: fixed.as_str(),
            runtime_services_identity: fixed.as_str(),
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

fn sealed(
    operations: &[String],
) -> TestResult<animus_session_core::runtime_authority_seal::RuntimeAuthorityUnit> {
    let plan = authority_plan(operations)?;
    animus_session_core::runtime_authority_seal::commit_runtime_authority_seal(
        &plan,
        plan.receipt().receipt_identity.as_str(),
    )
    .map_err(|_error| "authority seal must commit")
}

#[test]
fn exact_sealed_animus_scope_maps_to_current_core_facts() -> TestResult<()> {
    let identities = neural_stream_memory_ir_shell::commit::operation_identities()
        .map_err(|_error| "semantic operations must validate")?;
    let operations = vec![identities.commit.clone(), identities.publish.clone()];
    let unit = sealed(&operations)?;
    let observation = neural_stream_memory_ir_shell::commit::bind_animus_authority(
        neural_stream_memory_ir_shell::commit::AuthorityBindingRequest {
            unit: &unit,
            expected_binding: BINDING,
            required_operations: &operations,
            observed_at: 100,
            current_time: 150,
            valid_until: 200,
        },
    )
    .map_err(|_error| "exact current authority must bind")?;
    let decoded_identity = blake3::Hash::from_hex(unit.unit_identity())
        .map_err(|_error| "sealed unit identity must be hexadecimal")?;
    assert_eq!(
        observation.facts.decision_identity,
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
            *decoded_identity.as_bytes()
        )
    );
    assert!(observation.facts.can_commit);
    assert!(observation.facts.can_publish);
    assert!(!observation.facts.can_rollback);
    assert_eq!(observation.current_time, 150);
    assert_eq!(observation.binding_identity, BINDING);
    assert_eq!(observation.facts.decision_identity.digest_bytes().len(), 32);
    Ok(())
}

#[test]
fn extra_scope_wrong_binding_and_unsealed_units_fail_closed() -> TestResult<()> {
    let identities = neural_stream_memory_ir_shell::commit::operation_identities()
        .map_err(|_error| "semantic operations must validate")?;
    let required = vec![identities.commit.clone(), identities.publish.clone()];
    let excessive = vec![identities.commit, identities.publish, identities.rollback];
    let excessive_unit = sealed(&excessive)?;
    assert_eq!(
        neural_stream_memory_ir_shell::commit::bind_animus_authority(
            neural_stream_memory_ir_shell::commit::AuthorityBindingRequest {
                unit: &excessive_unit,
                expected_binding: BINDING,
                required_operations: &required,
                observed_at: 100,
                current_time: 150,
                valid_until: 200,
            },
        ),
        Err(neural_stream_memory_ir_shell::commit::ExecutionFailure::AuthoritySealMismatch)
    );
    let exact_unit = sealed(&required)?;
    assert_eq!(
        neural_stream_memory_ir_shell::commit::bind_animus_authority(
            neural_stream_memory_ir_shell::commit::AuthorityBindingRequest {
                unit: &exact_unit,
                expected_binding: "wrong-binding",
                required_operations: &required,
                observed_at: 100,
                current_time: 150,
                valid_until: 200,
            },
        ),
        Err(neural_stream_memory_ir_shell::commit::ExecutionFailure::AuthoritySealMismatch)
    );
    let preparing = authority_plan(&required)?;
    assert_eq!(
        neural_stream_memory_ir_shell::commit::bind_animus_authority(
            neural_stream_memory_ir_shell::commit::AuthorityBindingRequest {
                unit: preparing.unit(),
                expected_binding: BINDING,
                required_operations: &required,
                observed_at: 100,
                current_time: 150,
                valid_until: 200,
            },
        ),
        Err(neural_stream_memory_ir_shell::commit::ExecutionFailure::AuthoritySealMismatch)
    );
    Ok(())
}

// Rule: a sealed unit that has left the sealed state cannot bind authority.
#[test]
fn cancelled_sealed_unit_cannot_bind_authority() -> TestResult<()> {
    let identities = neural_stream_memory_ir_shell::commit::operation_identities()
        .map_err(|_error| "semantic operations must validate")?;
    let operations = vec![identities.commit, identities.publish];
    let sealed_unit = sealed(&operations)?;
    let receipt_identity = sealed_unit
        .seal_receipt_identity()
        .ok_or("sealed unit must carry its receipt identity")?;
    let cancelled = animus_session_core::runtime_authority_seal::transition_runtime_authority_unit(
        &sealed_unit,
        animus_session_core::runtime_authority_seal::RuntimeAuthorityTransition::Cancel,
    )
    .map_err(|_error| "sealed unit must be cancellable")?;
    assert_eq!(
        cancelled.state(),
        animus_session_core::runtime_authority_seal::RuntimeAuthorityUnitState::Cancelled
    );
    assert_eq!(cancelled.seal_receipt_identity(), Some(receipt_identity));
    assert_eq!(
        neural_stream_memory_ir_shell::commit::bind_animus_authority(
            neural_stream_memory_ir_shell::commit::AuthorityBindingRequest {
                unit: &cancelled,
                expected_binding: BINDING,
                required_operations: &operations,
                observed_at: 100,
                current_time: 150,
                valid_until: 200,
            },
        ),
        Err(neural_stream_memory_ir_shell::commit::ExecutionFailure::AuthoritySealMismatch)
    );
    Ok(())
}

// Rule: exact authority scope is independent of the caller's operation order.
#[test]
fn authority_scope_binding_ignores_operation_order() -> TestResult<()> {
    let identities = neural_stream_memory_ir_shell::commit::operation_identities()
        .map_err(|_error| "semantic operations must validate")?;
    let operations = vec![identities.commit, identities.publish];
    let unit = sealed(&operations)?;
    let required_operations = unit
        .operation_identities()
        .iter()
        .rev()
        .cloned()
        .collect::<Vec<_>>();
    let observation = neural_stream_memory_ir_shell::commit::bind_animus_authority(
        neural_stream_memory_ir_shell::commit::AuthorityBindingRequest {
            unit: &unit,
            expected_binding: BINDING,
            required_operations: &required_operations,
            observed_at: 100,
            current_time: 150,
            valid_until: 200,
        },
    )
    .map_err(|_error| "reordered exact authority scope must bind")?;
    assert_eq!(
        [observation.facts.can_commit, observation.facts.can_publish],
        [true, true]
    );
    Ok(())
}
