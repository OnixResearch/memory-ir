pub type Plan = animus_session_core::runtime_authority_seal::RuntimeAuthoritySealPlan;
pub type Unit = animus_session_core::runtime_authority_seal::RuntimeAuthorityUnit;

type Class = animus_session_core::runtime_authority_seal::RuntimeAuthorityViewClass;
type View = (Class, String);

fn views(command: super::fixtures::Command, binding: &str) -> Vec<View> {
    let mut values = Vec::with_capacity(Class::ALL.len());
    for class in Class::ALL {
        let identity = match class {
            Class::AdapterCohort => hex(command.scope.request.cohort),
            Class::ResourceProfile => hex(command.scope.request.resources),
            Class::ResourceBudget => hex(command.scope.request.budget),
            Class::SessionLineage
            | Class::DurableBinding
            | Class::AuthorityProfile
            | Class::EnforcementObservation
            | Class::OperationSet
            | Class::RuntimeServices => binding.to_string(),
        };
        values.push((class, identity));
    }
    assert_eq!(values.len(), Class::ALL.len());
    assert!(values.iter().all(|(_, identity)| identity.len() == 64));
    values
}

fn expected(
    values: &[View],
) -> Vec<animus_session_core::runtime_authority_seal::RuntimeAuthorityExpectedViewDraft<'_>> {
    values
        .iter()
        .map(|(class, identity)| {
            animus_session_core::runtime_authority_seal::RuntimeAuthorityExpectedViewDraft {
                class: *class,
                identity,
            }
        })
        .collect()
}

fn observed(
    values: &[View],
) -> Vec<animus_session_core::runtime_authority_seal::RuntimeAuthorityObservedViewDraft<'_>> {
    values.iter().map(|(class, identity)| {
        animus_session_core::runtime_authority_seal::RuntimeAuthorityObservedViewDraft {
            class: *class, identity,
            status: animus_session_core::runtime_authority_seal::RuntimeAuthorityObservationStatus::Current,
        }
    }).collect()
}

const fn receipt()
-> animus_session_core::runtime_authority_seal::RuntimeAuthorityReceiptDraft<'static> {
    animus_session_core::runtime_authority_seal::RuntimeAuthorityReceiptDraft {
        sensitive: animus_session_core::runtime_authority_seal::RuntimeAuthoritySensitiveDraft {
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
    }
}

pub fn prepare(
    command: super::fixtures::Command,
    operations: &[String],
) -> super::fixtures::TestResult<Plan> {
    prepare_with_mismatch(command, operations, None)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MismatchedField {
    DurableBinding,
    Session,
    Dispatch,
    Resource,
    AdapterCohort,
    ResourceProfile,
    ResourceBudget,
}

pub fn prepare_with_mismatch(
    command: super::fixtures::Command,
    operations: &[String],
    mismatch: Option<MismatchedField>,
) -> super::fixtures::TestResult<Plan> {
    let binding = neural_stream_memory_ir_shell::materialization::binding_identity(command);
    let other = hex(super::fixtures::id(99));
    let session = if mismatch == Some(MismatchedField::Session) {
        other.clone()
    } else {
        hex(command.scope.request.identity)
    };
    let cohort = hex(command.scope.request.cohort);
    let resource_profile = hex(command.scope.request.resources);
    let budget = hex(command.scope.request.budget);
    let resource = hex(command.scope.manifest);
    let resource = if mismatch == Some(MismatchedField::Resource) {
        other.as_str()
    } else {
        resource.as_str()
    };
    let resources = [resource];
    let operation_refs: Vec<&str> = operations.iter().map(String::as_str).collect();
    let mut values = views(command, &binding);
    let changed_view = match mismatch {
        Some(MismatchedField::DurableBinding) => Some(Class::DurableBinding),
        Some(MismatchedField::AdapterCohort) => Some(Class::AdapterCohort),
        Some(MismatchedField::ResourceProfile) => Some(Class::ResourceProfile),
        Some(MismatchedField::ResourceBudget) => Some(Class::ResourceBudget),
        _ => None,
    };
    if let Some(changed_class) = changed_view {
        for (class, identity) in &mut values {
            if *class == changed_class {
                *identity = other.clone();
            }
        }
    }
    let expected = expected(&values);
    let observed = observed(&values);
    let dispatch = if mismatch == Some(MismatchedField::Dispatch) {
        other.as_str()
    } else {
        binding.as_str()
    };
    let durable_binding = if mismatch == Some(MismatchedField::DurableBinding) {
        other.as_str()
    } else {
        binding.as_str()
    };
    let adapter_cohort = if mismatch == Some(MismatchedField::AdapterCohort) {
        other.as_str()
    } else {
        cohort.as_str()
    };
    let resource_profile = if mismatch == Some(MismatchedField::ResourceProfile) {
        other.as_str()
    } else {
        resource_profile.as_str()
    };
    let resource_budget = if mismatch == Some(MismatchedField::ResourceBudget) {
        other.as_str()
    } else {
        budget.as_str()
    };
    assert!(!operations.is_empty());
    assert_eq!(expected.len(), observed.len());
    animus_session_core::runtime_authority_seal::prepare_runtime_authority_seal(
        animus_session_core::runtime_authority_seal::RuntimeAuthorityUnitDraft {
            session_id: &session,
            dispatch_id: dispatch,
            session_lineage_identity: &binding,
            durable_binding_identity: durable_binding,
            authority_profile_identity: &binding,
            enforcement_observation_identity: &binding,
            operation_set_identity: &binding,
            adapter_cohort_identity: adapter_cohort,
            resource_profile_identity: resource_profile,
            resource_budget_identity: resource_budget,
            runtime_services_identity: &binding,
            operation_identities: &operation_refs,
            resource_identities: &resources,
            expected_views: &expected,
            observed_views: &observed,
        },
        receipt(),
    )
    .map_err(|error| format!("{error:?}"))
}

pub fn commit(plan: &Plan) -> super::fixtures::TestResult<Unit> {
    animus_session_core::runtime_authority_seal::commit_runtime_authority_seal(
        plan,
        &plan.receipt().receipt_identity,
    )
    .map_err(|error| format!("{error:?}"))
}

pub fn bind(
    unit: &Unit,
    command: super::fixtures::Command,
) -> Result<super::fixtures::Facts, neural_stream_memory_ir_shell::materialization::BindingFailure>
{
    neural_stream_memory_ir_shell::materialization::bind_animus_authority(
        neural_stream_memory_ir_shell::materialization::BindingRequest {
            unit,
            command,
            current: neural_stream_memory_ir_shell::materialization::CurrentFacts {
                snapshot: command.scope.request.snapshot,
                allowed: true,
                observed_at: 100,
                current_time: 100,
                valid_until: 110,
            },
        },
    )
}

fn hex(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> String {
    blake3::Hash::from_bytes(identity.digest_bytes())
        .to_hex()
        .to_string()
}
