// r[verify parametric_memory.boundary]
#[test]
fn fresh_facts_define_the_effect_lower_time_bound() -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    let inspection = super::build_fixtures::inspection(&plan)?;
    let mut current = super::build_fixtures::context(&plan);
    current.authority.now = 103;
    let permit = neural_stream_memory_ir_core::materialization::build::authorize_read(
        &plan,
        &inspection,
        current,
    )
    .map_err(|error| format!("{error:?}"))?;
    assert_eq!(permit.inspection().authority().now, 103);
    let mut contents = super::build_fixtures::contents();
    contents.admitted_at = 102;
    current.authority.now = 105;
    assert_eq!(
        neural_stream_memory_ir_core::materialization::build::finish_read(
            &plan, permit, current, contents
        ),
        Err(neural_stream_memory_ir_core::materialization::build::Error::ContextChanged)
    );
    let permit = neural_stream_memory_ir_core::materialization::build::authorize_read(
        &plan,
        &inspection,
        current,
    )
    .map_err(|error| format!("{error:?}"))?;
    contents.admitted_at = 105;
    let accepted = neural_stream_memory_ir_core::materialization::build::finish_read(
        &plan, permit, current, contents,
    )
    .map_err(|error| format!("{error:?}"))?;
    assert_eq!(accepted.products(), &contents.products);
    Ok(())
}

#[test]
fn stale_changed_and_denied_facts_cannot_create_a_permit() -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    let inspection = super::build_fixtures::inspection(&plan)?;
    let base = super::build_fixtures::context(&plan);
    assert!(
        neural_stream_memory_ir_core::materialization::build::authorize_read(
            &plan,
            &inspection,
            base
        )
        .is_ok()
    );
    let mut cases = [base; 7];
    cases[0].authority.now = 99;
    cases[1].authority.now = 110;
    cases[2].authority.allowed = false;
    cases[3].authority.decision = super::build_fixtures::id(99);
    cases[4].authority.valid_until = 111;
    cases[5].witness = None;
    cases[6].witness.as_mut().ok_or("witness")?.receipt = super::build_fixtures::id(99);
    for facts in cases {
        assert!(
            neural_stream_memory_ir_core::materialization::build::authorize_read(
                &plan,
                &inspection,
                facts
            )
            .is_err()
        );
    }
    Ok(())
}

// A changed but otherwise valid execution witness is a changed context, not an unsuccessful build.
#[test]
fn a_changed_witness_returns_context_changed() -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    let inspection = super::build_fixtures::inspection(&plan)?;
    let mut current = super::build_fixtures::context(&plan);
    current
        .witness
        .as_mut()
        .ok_or("fixture witness missing")?
        .receipt = super::build_fixtures::id(99);
    assert_eq!(
        neural_stream_memory_ir_core::materialization::build::authorize_read(
            &plan,
            &inspection,
            current
        ),
        Err(super::build_fixtures::Error::ContextChanged)
    );
    Ok(())
}

#[test]
fn every_unsuccessful_outcome_denies_content_effects() -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    for outcome in [
        neural_stream_memory_ir_core::materialization::build::Outcome::Failed,
        neural_stream_memory_ir_core::materialization::build::Outcome::Cancelled,
        neural_stream_memory_ir_core::materialization::build::Outcome::TimedOut,
        neural_stream_memory_ir_core::materialization::build::Outcome::Unknown,
    ] {
        let mut observation = super::build_fixtures::observation();
        observation.outcome = outcome;
        if outcome == neural_stream_memory_ir_core::materialization::build::Outcome::Unknown {
            observation.receipt = None;
        }
        let facts = super::build_fixtures::context(&plan);
        let inspection = super::build_fixtures::inspect(&plan, facts, observation)
            .map_err(|error| format!("{error:?}"))?;
        assert_eq!(inspection.observation().outcome, outcome);
        assert_eq!(
            neural_stream_memory_ir_core::materialization::build::authorize_read(
                &plan,
                &inspection,
                facts
            ),
            Err(neural_stream_memory_ir_core::materialization::build::Error::NotSuccessful)
        );
    }
    Ok(())
}

#[test]
fn both_payload_size_boundaries_are_inclusive_and_nonzero() -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    let permit = neural_stream_memory_ir_core::materialization::build::authorize_read(
        &plan,
        &super::build_fixtures::inspection(&plan)?,
        super::build_fixtures::context(&plan),
    )
    .map_err(|error| format!("{error:?}"))?;
    let [tensor, transcript] = permit.ceilings();
    assert_eq!(
        neural_stream_memory_ir_core::materialization::build::check_read_sizes(
            &permit,
            [tensor, transcript]
        ),
        Ok(())
    );
    assert_eq!(
        neural_stream_memory_ir_core::materialization::build::check_read_sizes(&permit, [1, 1]),
        Ok(())
    );
    for sizes in [
        [0, 1],
        [1, 0],
        [tensor.checked_add(1).ok_or("fixture overflow")?, 1],
        [1, transcript.checked_add(1).ok_or("fixture overflow")?],
    ] {
        assert_eq!(
            neural_stream_memory_ir_core::materialization::build::check_read_sizes(&permit, sizes),
            Err(neural_stream_memory_ir_core::materialization::build::Error::ResourceLimit)
        );
    }
    Ok(())
}

// r[verify parametric_memory.receipt]
#[test]
fn revocation_after_acquisition_still_discards_the_products() -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    let mut current = super::build_fixtures::context(&plan);
    let permit = neural_stream_memory_ir_core::materialization::build::authorize_read(
        &plan,
        &super::build_fixtures::inspection(&plan)?,
        current,
    )
    .map_err(|error| format!("{error:?}"))?;
    assert!(permit.inspection().authority().allowed);
    current.authority.allowed = false;
    assert_eq!(
        neural_stream_memory_ir_core::materialization::build::finish_read(
            &plan,
            permit,
            current,
            super::build_fixtures::contents()
        ),
        Err(neural_stream_memory_ir_core::materialization::build::Error::AuthorityDenied)
    );
    Ok(())
}
