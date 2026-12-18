fn binding() -> neural_stream_memory_ir_core::materialization::build::RecordBinding {
    neural_stream_memory_ir_core::materialization::build::RecordBinding {
        training: super::build_fixtures::scope().training,
        invocation: super::build_fixtures::scope().invocation,
        observation: super::build_fixtures::observation().identity,
        request_record: super::build_fixtures::id(70),
        observation_record: super::build_fixtures::id(71),
    }
}

fn evidence(
    plan: &super::build_fixtures::Request,
) -> neural_stream_memory_ir_core::materialization::build::RecordEvidence {
    neural_stream_memory_ir_core::materialization::build::RecordEvidence {
        binding: binding(),
        product_kind:
            neural_stream_memory_ir_core::materialization::build::IdentityKind::OpaqueBytes,
        context: super::build_fixtures::context(plan),
    }
}

fn inspect(
    plan: &super::build_fixtures::Request,
    input: neural_stream_memory_ir_core::materialization::build::RecordBinding,
    evidence: neural_stream_memory_ir_core::materialization::build::RecordEvidence,
) -> Result<super::build_fixtures::Inspection, super::build_fixtures::Error> {
    neural_stream_memory_ir_core::materialization::build::inspect_record(
        plan,
        super::build_fixtures::scope(),
        input,
        evidence,
        super::build_fixtures::observation(),
    )
}

// r[verify parametric_memory.boundary]
#[test]
fn exact_authenticated_records_retain_the_existing_inspection() -> super::build_fixtures::TestResult
{
    let plan = super::build_fixtures::request()?;
    assert_eq!(
        inspect(&plan, binding(), evidence(&plan)),
        Ok(super::build_fixtures::inspection(&plan)?)
    );
    Ok(())
}

#[test]
fn every_record_field_must_match_independent_evidence() -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    for index in 0..5 {
        let mut value = binding();
        let fields = [
            &mut value.training,
            &mut value.invocation,
            &mut value.observation,
            &mut value.request_record,
            &mut value.observation_record,
        ];
        assert!(index < fields.len());
        *fields[index] = super::build_fixtures::id(72);
        assert_eq!(
            inspect(&plan, value, evidence(&plan)),
            Err(super::build_fixtures::Error::RecordMismatch)
        );
    }
    Ok(())
}

#[test]
fn matching_records_cannot_borrow_a_different_plan_invocation_or_observation(
) -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    for index in 0..3 {
        let mut value = binding();
        let fields = [
            &mut value.training,
            &mut value.invocation,
            &mut value.observation,
        ];
        assert!(index < fields.len());
        *fields[index] = super::build_fixtures::id(72);
        let mut facts = evidence(&plan);
        facts.binding = value;
        assert_eq!(
            inspect(&plan, value, facts),
            Err(super::build_fixtures::Error::RecordMismatch)
        );
    }
    Ok(())
}

#[test]
fn absent_record_identities_are_not_execution_evidence() -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    for index in 0..2 {
        let mut value = binding();
        let fields = [&mut value.request_record, &mut value.observation_record];
        assert!(index < fields.len());
        *fields[index] = super::build_fixtures::id(0);
        let mut facts = evidence(&plan);
        facts.binding = value;
        assert_eq!(
            inspect(&plan, value, facts),
            Err(super::build_fixtures::Error::RecordMismatch)
        );
    }
    Ok(())
}

#[test]
fn archive_attestation_and_unknown_identities_cannot_become_opaque_contents(
) -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    for kind in [
        neural_stream_memory_ir_core::materialization::build::IdentityKind::NativeArchive,
        neural_stream_memory_ir_core::materialization::build::IdentityKind::Attestation,
        neural_stream_memory_ir_core::materialization::build::IdentityKind::Unknown,
    ] {
        let mut facts = evidence(&plan);
        facts.product_kind = kind;
        assert_eq!(
            inspect(&plan, binding(), facts),
            Err(super::build_fixtures::Error::ProductIdentityKind)
        );
    }
    Ok(())
}
