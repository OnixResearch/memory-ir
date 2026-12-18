// A promoted store whose bound evaluation passed is read under exact current
// facts and authority: the permit names the store, its frozen reader, and its
// row shape, from the current time until the authority expires, at both edges
// of the validity window.
// r[verify parametric_memory.routing]
#[test]
fn a_fresh_promoted_store_is_read_under_current_authority() -> super::support::TestResult {
    let case = super::support::route_case(super::support::store()?);
    for (observed_at, current_time) in [(10, 11), (11, 11), (10, 19)] {
        let mut changed = case.clone();
        changed.authority.observed_at = observed_at;
        changed.authority.current_time = current_time;
        let decision = super::support::route(&changed);
        let super::support::Decision::Read(permit) = decision else {
            return Err(format!("{decision:?}"));
        };
        assert_eq!(permit.store(), super::support::identity(1));
        assert_eq!(
            permit.reader(),
            neural_stream_memory_ir_core::patch::ModelIdentity::from_content(
                super::support::identity(15)
            )
        );
        assert_eq!(
            permit.shape(),
            neural_stream_memory_ir_core::latent::RowShape {
                rows: 16,
                embedding_dimension: 4096,
            }
        );
        assert_eq!(permit.decision(), super::support::identity(41));
        assert_eq!(
            (permit.not_before(), permit.valid_until()),
            (current_time, 20)
        );
    }
    Ok(())
}

// A stale store is never read: a changed reader, encoder, retriever, or
// policy, a changed, retracted, invalidated, or missing source, or malformed
// current facts deny it, and no permit reaches its rows. Its re-encoding,
// promoted with its own evaluation passed, is read under the same facts.
// r[verify parametric_memory.routing]
// r[verify parametric_memory.fallback]
#[test]
fn a_stale_store_is_not_routed() -> super::support::TestResult {
    let baseline = super::support::route_case(super::support::store()?);
    assert!(matches!(
        super::support::route(&baseline),
        super::support::Decision::Read(_)
    ));
    let changed_identity = super::support::identity(90);
    for index in 0..11 {
        let mut case = baseline.clone();
        let current = &mut case.request.current;
        match index {
            0 => {
                current.reader = neural_stream_memory_ir_core::patch::ModelIdentity::from_content(
                    changed_identity,
                )
            }
            1 => current.encoder = changed_identity,
            2 => current.retriever = changed_identity,
            3 => current.policy = changed_identity,
            4 => current.dependencies[1].content = changed_identity,
            5 => current.dependencies[0].status = super::support::Status::Retracted,
            6 => current.dependencies[1].status = super::support::Status::Invalidated,
            7 => {
                current.dependencies.remove(0);
            }
            8 => current.dependencies.clear(),
            9 => current.encoder = super::support::identity(0),
            _ => {
                let repeated = current.dependencies[0].clone();
                current.dependencies.push(repeated);
            }
        }
        assert_eq!(
            super::support::route(&case),
            super::support::Decision::Denied(super::support::Denial::Stale),
            "case {index}"
        );
    }
    let mut drifted = baseline.clone();
    drifted.request.current.dependencies[0].content = super::support::identity(9);
    assert_eq!(
        super::support::route(&drifted),
        super::support::Decision::Denied(super::support::Denial::Stale)
    );
    let plan = super::support::reencode(&drifted.store, &drifted.request.current)?;
    let reencoded = neural_stream_memory_ir_core::latent::admit_reencoded(
        &drifted.store,
        super::support::reencoded_draft(&drifted.store, &plan),
    )
    .map_err(|error| format!("{error:?}"))?;
    let mut fresh = super::support::route_case(reencoded);
    fresh.request.current = drifted.request.current;
    let decision = super::support::route(&fresh);
    let super::support::Decision::Read(permit) = decision else {
        return Err(format!("{decision:?}"));
    };
    assert_eq!(permit.store(), super::support::identity(20));
    Ok(())
}

// Rows are read only from a store observed promoted, with the evaluation report
// its manifest binds, and with that report passed.
// r[verify parametric_memory.routing]
#[test]
fn only_a_promoted_store_with_its_bound_evaluation_passed_is_read() -> super::support::TestResult {
    let baseline = super::support::route_case(super::support::store()?);
    let mut cases = Vec::new();
    for status in [
        neural_stream_memory_ir_core::latent::StoreStatus::Encoded,
        neural_stream_memory_ir_core::latent::StoreStatus::Verified,
        neural_stream_memory_ir_core::latent::StoreStatus::Disabled,
        neural_stream_memory_ir_core::latent::StoreStatus::Tainted,
    ] {
        let mut case = baseline.clone();
        case.evidence.status = status;
        cases.push(case);
    }
    for evaluation in [super::support::identity(90), super::support::identity(0)] {
        let mut case = baseline.clone();
        case.evidence.evaluation = evaluation;
        cases.push(case);
    }
    let mut case = baseline.clone();
    case.evidence.passed = false;
    cases.push(case);
    for case in cases {
        assert_eq!(
            super::support::route(&case),
            super::support::Decision::Denied(super::support::Denial::NotRoutable),
            "{:?}",
            case.evidence
        );
    }
    Ok(())
}

// Authority must be present, allow the read, and be valid now: observed no
// later than the current time, which must come before the exclusive expiry.
// r[verify parametric_memory.routing]
#[test]
fn authority_must_be_current_and_allow_the_read() -> super::support::TestResult {
    let baseline = super::support::route_case(super::support::store()?);
    let mut cases = Vec::new();
    let mut case = baseline.clone();
    case.authority.decision = super::support::identity(0);
    cases.push(case);
    let mut case = baseline.clone();
    case.authority.read_allowed = false;
    cases.push(case);
    for (observed_at, current_time) in [(12, 11), (10, 20), (10, 21)] {
        let mut case = baseline.clone();
        case.authority.observed_at = observed_at;
        case.authority.current_time = current_time;
        cases.push(case);
    }
    for case in cases {
        assert_eq!(
            super::support::route(&case),
            super::support::Decision::Denied(super::support::Denial::AuthorityDenied),
            "{:?}",
            case.authority
        );
    }
    Ok(())
}

// The request names this store with a present request identity, the
// authority covers that same request and store, and the evidence that store.
// r[verify parametric_memory.routing]
#[test]
fn the_request_authority_and_evidence_must_name_this_read() -> super::support::TestResult {
    let baseline = super::support::route_case(super::support::store()?);
    let mut cases = Vec::new();
    for (request, store) in [
        (super::support::identity(0), super::support::identity(1)),
        (super::support::identity(40), super::support::identity(0)),
        (super::support::identity(40), super::support::identity(90)),
    ] {
        let mut case = baseline.clone();
        case.request.request = request;
        case.authority.request = request;
        case.request.store = store;
        case.evidence.store = store;
        case.authority.store = store;
        cases.push((case, super::support::Denial::InvalidRequest));
    }
    let mut case = baseline.clone();
    case.authority.request = super::support::identity(90);
    cases.push((case, super::support::Denial::ObservationMismatch));
    let mut case = baseline.clone();
    case.authority.store = super::support::identity(90);
    cases.push((case, super::support::Denial::ObservationMismatch));
    let mut case = baseline.clone();
    case.evidence.store = super::support::identity(90);
    cases.push((case, super::support::Denial::ObservationMismatch));
    for (case, denial) in cases {
        assert_eq!(
            super::support::route(&case),
            super::support::Decision::Denied(denial),
            "{:?} {:?}",
            case.request,
            case.authority
        );
    }
    Ok(())
}

// Denials keep a fixed precedence: the request, then the observations' scope,
// then authority, then staleness, then the store's own evidence.
// r[verify parametric_memory.routing]
#[test]
fn route_denials_keep_a_fixed_precedence() -> super::support::TestResult {
    let baseline = super::support::route_case(super::support::store()?);
    let mut cases = Vec::new();
    let mut case = baseline.clone();
    case.request.request = super::support::identity(0);
    case.evidence.store = super::support::identity(90);
    cases.push((case, super::support::Denial::InvalidRequest));
    let mut case = baseline.clone();
    case.authority.request = super::support::identity(90);
    case.authority.read_allowed = false;
    cases.push((case, super::support::Denial::ObservationMismatch));
    let mut case = baseline.clone();
    case.authority.store = super::support::identity(90);
    case.authority.read_allowed = false;
    cases.push((case, super::support::Denial::ObservationMismatch));
    let mut case = baseline.clone();
    case.authority.read_allowed = false;
    case.request.current.policy = super::support::identity(90);
    cases.push((case, super::support::Denial::AuthorityDenied));
    let mut case = baseline.clone();
    case.request.current.policy = super::support::identity(90);
    case.evidence.passed = false;
    cases.push((case, super::support::Denial::Stale));
    for (case, denial) in cases {
        assert_eq!(
            super::support::route(&case),
            super::support::Decision::Denied(denial)
        );
    }
    Ok(())
}
