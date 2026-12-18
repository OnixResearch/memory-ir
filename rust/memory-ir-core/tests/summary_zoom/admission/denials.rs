fn check_cases(
    cases: [(
        Vec<neural_stream_memory_ir_core::summary_zoom::admission::Item>,
        neural_stream_memory_ir_core::summary_zoom::admission::Reason,
    ); 4],
) -> Result<(), &'static str> {
    let input = super::request()?;
    for (mut altered, expected) in cases {
        assert_eq!(
            neural_stream_memory_ir_core::summary_zoom::admission::decide(&input, &altered)
                .visibility,
            neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Unavailable
        );
        assert_eq!(
            neural_stream_memory_ir_core::summary_zoom::admission::decide(&input, &altered)
                .exclusions[0]
                .reason,
            expected
        );
        altered[0].current.authorized = false;
        altered[0].recorded.policy = super::super::support::id(73);
        assert_eq!(
            neural_stream_memory_ir_core::summary_zoom::admission::decide(&input, &altered)
                .exclusions[0]
                .reason,
            neural_stream_memory_ir_core::summary_zoom::admission::Reason::Authority
        );
    }
    Ok(())
}

#[test]
fn unknown_use_unresolved_conflict_status_and_dependency_deny() -> Result<(), &'static str> {
    let baseline = neural_stream_memory_ir_core::summary_zoom::admission::decide(
        &super::request()?,
        &super::items()?,
    );
    assert_eq!(
        baseline.visibility,
        neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Available
    );
    assert!(baseline.exclusions.is_empty());
    check_cases([
        (
            {
                let mut v = super::items()?;
                v[1].recorded.derive_use =
                    neural_stream_memory_ir_core::summary_zoom::admission::Permission::Unknown;
                v
            },
            neural_stream_memory_ir_core::summary_zoom::admission::Reason::UseOrPurpose,
        ),
        (
            {
                let mut v = super::items()?;
                v[1].current.conflict =
                    neural_stream_memory_ir_core::summary_zoom::admission::Conflict::Unresolved {
                        conflict: super::super::support::id(99),
                    };
                v
            },
            neural_stream_memory_ir_core::summary_zoom::admission::Reason::Conflict,
        ),
        (
            {
                let mut v = super::items()?;
                v[1].recorded.status =
                    neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted;
                v
            },
            neural_stream_memory_ir_core::summary_zoom::admission::Reason::Status,
        ),
        (
            {
                let mut v = super::items()?;
                v[1].current.dependencies_valid = false;
                v
            },
            neural_stream_memory_ir_core::summary_zoom::admission::Reason::Dependency,
        ),
    ])
}

#[test]
fn recorded_time_revoked_authority_and_policy_mismatch_deny() -> Result<(), &'static str> {
    let baseline = neural_stream_memory_ir_core::summary_zoom::admission::decide(
        &super::request()?,
        &super::items()?,
    );
    assert_eq!(
        baseline.visibility,
        neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Available
    );
    assert!(baseline.exclusions.is_empty());
    check_cases([
        (
            {
                let mut v = super::items()?;
                v[1].recorded.recorded_at = 111;
                v
            },
            neural_stream_memory_ir_core::summary_zoom::admission::Reason::Time,
        ),
        (
            {
                let mut v = super::items()?;
                v[1].record_time = 120;
                v
            },
            neural_stream_memory_ir_core::summary_zoom::admission::Reason::Time,
        ),
        (
            {
                let mut v = super::items()?;
                v[1].current.authority_until = 120;
                v
            },
            neural_stream_memory_ir_core::summary_zoom::admission::Reason::Authority,
        ),
        (
            {
                let mut v = super::items()?;
                v[0].recorded.policy = super::super::support::id(41);
                v
            },
            neural_stream_memory_ir_core::summary_zoom::admission::Reason::Policy,
        ),
    ])
}

#[test]
fn historical_scope_and_explicit_resolution_are_separate() -> Result<(), &'static str> {
    let input = super::request()?;
    let mut historical = super::items()?;
    historical[1].recorded.scopes.clear();
    historical[1].current.scopes = vec![super::super::support::scope()?];
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::admission::decide(&input, &historical)
            .exclusions[0]
            .reason,
        neural_stream_memory_ir_core::summary_zoom::admission::Reason::Scope
    );
    historical[1].recorded.scopes = vec![super::super::support::scope()?];
    historical[1].recorded.derive_use =
        neural_stream_memory_ir_core::summary_zoom::admission::Permission::Unknown;
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::admission::decide(&input, &historical)
            .exclusions[0]
            .reason,
        neural_stream_memory_ir_core::summary_zoom::admission::Reason::UseOrPurpose
    );
    let mut resolved = super::items()?;
    resolved[1].current.conflict =
        neural_stream_memory_ir_core::summary_zoom::admission::Conflict::Resolved {
            conflict: super::super::support::id(94),
            resolution: super::super::support::id(95),
        };
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::admission::decide(&input, &resolved).visibility,
        neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Available
    );
    resolved[1].current.conflict =
        neural_stream_memory_ir_core::summary_zoom::admission::Conflict::Resolved {
            conflict: super::super::support::id(94),
            resolution: super::super::support::id(0),
        };
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::admission::decide(&input, &resolved).exclusions
            [0]
        .reason,
        neural_stream_memory_ir_core::summary_zoom::admission::Reason::Conflict
    );
    Ok(())
}
