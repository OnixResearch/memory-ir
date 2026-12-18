#[test]
fn the_same_decision_cannot_change_its_validity_window() -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    for expiry in [109, 111] {
        let mut current = super::build_fixtures::context(&plan);
        current.authority.valid_until = expiry;
        assert_eq!(
            super::build_fixtures::accept(
                &plan,
                super::build_fixtures::inspection(&plan)?,
                current,
                super::build_fixtures::contents()
            ),
            Err(super::build_fixtures::Error::ContextChanged)
        );
    }
    Ok(())
}

// The plan's readiness bounds a read authority as it bounds execution
// admission: an authority observed before planning is refused for any decision,
// and one that presents the readiness decision keeps the planning expiry, so an
// earlier or a later expiry is refused anywhere in the read window. Observed at
// planning, the readiness decision with its own expiry and another decision
// with any expiry pass.
#[test]
fn the_planning_decision_keeps_its_planning_expiry() -> super::build_fixtures::TestResult {
    let plan = super::build_fixtures::request()?;
    let readiness = plan.readiness();
    assert_eq!((readiness.current_time, readiness.valid_until), (100, 101));
    let mut current = super::build_fixtures::context(&plan);
    assert_ne!(current.authority.decision, readiness.authority_decision);
    assert_eq!(current.authority.observed_at, 100);
    assert_eq!(
        super::build_fixtures::inspect(&plan, current, super::build_fixtures::observation())
            .map(|inspection| inspection.authority()),
        Ok(current.authority)
    );
    current.authority.observed_at = 99;
    assert_eq!(
        super::build_fixtures::inspect(&plan, current, super::build_fixtures::observation()),
        Err(super::build_fixtures::Error::AuthorityTime)
    );
    current.authority.observed_at = 100;
    current.authority.decision = readiness.authority_decision;
    for now in [100, 105] {
        current.authority.now = now;
        assert_eq!(
            super::build_fixtures::inspect(&plan, current, super::build_fixtures::observation()),
            Err(super::build_fixtures::Error::AuthorityTime),
            "now {now}"
        );
    }
    current.authority.now = 100;
    current.authority.valid_until = readiness.valid_until;
    assert_eq!(
        super::build_fixtures::inspect(&plan, current, super::build_fixtures::observation())
            .map(|inspection| inspection.authority()),
        Ok(current.authority)
    );
    current.authority.observed_at = 99;
    assert_eq!(
        super::build_fixtures::inspect(&plan, current, super::build_fixtures::observation()),
        Err(super::build_fixtures::Error::AuthorityTime)
    );
    // A longer planning grant leaves room for an earlier expiry at the same time.
    let longer = super::build_fixtures::request_with(|facts| facts.valid_until = 120)?;
    let mut current = super::build_fixtures::context(&longer);
    current.authority.decision = longer.readiness().authority_decision;
    for expiry in [101, 119, 121, i64::MAX] {
        current.authority.valid_until = expiry;
        assert_eq!(
            super::build_fixtures::inspect(&longer, current, super::build_fixtures::observation()),
            Err(super::build_fixtures::Error::AuthorityTime),
            "expiry {expiry}"
        );
    }
    current.authority.valid_until = 120;
    assert_eq!(
        super::build_fixtures::inspect(&longer, current, super::build_fixtures::observation())
            .map(|inspection| inspection.authority()),
        Ok(current.authority)
    );
    // Planning, not the earlier readiness observation, is the lower bound.
    let earlier = super::build_fixtures::request_with(|facts| facts.observed_at = 90)?;
    let mut current = super::build_fixtures::context(&earlier);
    current.authority.observed_at = 95;
    assert_eq!(
        super::build_fixtures::inspect(&earlier, current, super::build_fixtures::observation()),
        Err(super::build_fixtures::Error::AuthorityTime)
    );
    current.authority.observed_at = 100;
    assert_eq!(
        super::build_fixtures::inspect(&earlier, current, super::build_fixtures::observation())
            .map(|inspection| inspection.authority()),
        Ok(current.authority)
    );
    Ok(())
}
