#[test]
fn checkpoints_and_eof_allowances_do_not_expand_payload_acceptance(
) -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    let inspection = super::build_fixtures::inspection(&plan)?;
    let permit = neural_stream_memory_ir_core::materialization::build::authorize_read(
        &plan,
        &inspection,
        super::build_fixtures::context(&plan),
    )
    .map_err(|error| format!("{error:?}"))?;
    assert_eq!(permit.ceilings(), [128, 512]);
    assert_eq!(permit.probe_ceilings(), [129, 513]);
    assert_eq!(
        neural_stream_memory_ir_core::materialization::build::check_read_sizes(
            &permit,
            permit.ceilings()
        ),
        Ok(())
    );
    assert!(
        neural_stream_memory_ir_core::materialization::build::check_read_sizes(
            &permit,
            permit.probe_ceilings()
        )
        .is_err()
    );
    assert_eq!(
        neural_stream_memory_ir_core::materialization::build::check_read_time(&permit, 100),
        Ok(())
    );
    assert_eq!(
        neural_stream_memory_ir_core::materialization::build::check_read_time(&permit, 109),
        Ok(())
    );
    assert!(
        neural_stream_memory_ir_core::materialization::build::check_read_time(&permit, 99).is_err()
    );
    assert!(
        neural_stream_memory_ir_core::materialization::build::check_read_time(&permit, 110)
            .is_err()
    );
    Ok(())
}

// Read checkpoints distinguish a pre-grant clock from the exclusive expiry instant.
#[test]
fn read_time_rejections_preserve_their_distinct_reasons() -> super::build_fixtures::TestResult {
    use neural_stream_memory_ir_core::materialization::build::ReadTimeError;

    let plan = super::build_fixtures::request()?;
    let permit = neural_stream_memory_ir_core::materialization::build::authorize_read(
        &plan,
        &super::build_fixtures::inspection(&plan)?,
        super::build_fixtures::context(&plan),
    )
    .map_err(|error| format!("{error:?}"))?;
    assert_eq!(
        neural_stream_memory_ir_core::materialization::build::check_read_time(&permit, 99),
        Err(ReadTimeError::BeforeGrant)
    );
    assert_eq!(
        neural_stream_memory_ir_core::materialization::build::check_read_time(&permit, 110),
        Err(ReadTimeError::Expired)
    );
    Ok(())
}

#[test]
fn unrepresentable_eof_allowances_reject_before_effect_admission(
) -> super::build_fixtures::TestResult {
    for tensor in [true, false] {
        let mut draft = super::training_fixtures::draft()?;
        if tensor {
            draft.limits.tensor_bytes = u64::MAX;
        } else {
            draft.limits.log_bytes = u64::MAX;
        }
        let policy = neural_stream_memory_ir_core::materialization::training::Policy {
            identity: draft.inputs.policy,
            limits: draft.limits,
        };
        let request = neural_stream_memory_ir_core::materialization::training::admit(draft, policy)
            .map_err(|error| format!("{error:?}"))?;
        let binding = super::build_fixtures::scope().training;
        let facts = super::training_fixtures::facts(&request, binding);
        let plan =
            neural_stream_memory_ir_core::materialization::training::plan(request, binding, facts)
                .map_err(|error| format!("{error:?}"))?;
        let inspection = super::build_fixtures::inspection(&plan)?;
        assert_eq!(inspection.scope().training, plan.binding());
        assert_eq!(
            neural_stream_memory_ir_core::materialization::build::authorize_read(
                &plan,
                &inspection,
                super::build_fixtures::context(&plan)
            ),
            Err(neural_stream_memory_ir_core::materialization::build::Error::ResourceLimit),
        );
    }
    Ok(())
}

// A read permit's fresh facts may not predate the inspection they recheck.
#[test]
fn a_read_permit_rejects_a_context_clock_that_went_backwards() -> super::build_fixtures::TestResult
{
    let plan = super::build_fixtures::request()?;
    let inspection = super::build_fixtures::inspection(&plan)?;
    let mut later_context = super::build_fixtures::context(&plan);
    later_context.authority.now = 105;
    let later_inspection =
        super::build_fixtures::inspect(&plan, later_context, super::build_fixtures::observation())
            .map_err(|error| format!("{error:?}"))?;
    let mut earlier = super::build_fixtures::context(&plan);
    earlier.authority.now = 104;
    assert_eq!(
        neural_stream_memory_ir_core::materialization::build::authorize_read(
            &plan,
            &later_inspection,
            earlier
        ),
        Err(super::build_fixtures::Error::ContextChanged)
    );
    let equal = neural_stream_memory_ir_core::materialization::build::authorize_read(
        &plan,
        &inspection,
        super::build_fixtures::context(&plan),
    );
    assert!(equal.is_ok());
    Ok(())
}
