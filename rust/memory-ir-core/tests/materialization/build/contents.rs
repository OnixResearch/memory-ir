#[test]
fn empty_and_excessive_products_fail_at_each_exact_byte_ceiling(
) -> super::build_fixtures::TestResult {
    let request = super::build_fixtures::request()?;
    assert!(super::build_fixtures::accept(
        &request,
        super::build_fixtures::inspection(&request)?,
        super::build_fixtures::context(&request),
        super::build_fixtures::contents()
    )
    .is_ok());
    for index in 0..2 {
        for bytes in [
            0,
            u64::MAX,
            super::build_fixtures::contents().products[index]
                .bytes
                .checked_add(1)
                .ok_or("fixture ceiling overflow")?,
        ] {
            let mut contents = super::build_fixtures::contents();
            contents.products[index].bytes = bytes;
            assert_eq!(
                super::build_fixtures::accept(
                    &request,
                    super::build_fixtures::inspection(&request)?,
                    super::build_fixtures::context(&request),
                    contents
                ),
                Err(super::build_fixtures::Error::ResourceLimit)
            );
        }
    }
    Ok(())
}

#[test]
fn content_hash_store_and_role_cannot_substitute_an_advertised_product(
) -> super::build_fixtures::TestResult {
    let request = super::build_fixtures::request()?;
    for index in 0..2 {
        let original = super::build_fixtures::contents();
        assert!(super::build_fixtures::accept(
            &request,
            super::build_fixtures::inspection(&request)?,
            super::build_fixtures::context(&request),
            original
        )
        .is_ok());
        let mut changed_hash = original;
        changed_hash.products[index].content = super::build_fixtures::id(90);
        let mut changed_store = original;
        changed_store.products[index].store = super::build_fixtures::id(90);
        let mut changed_role = original;
        changed_role.products[index].role = if index == 0 {
            neural_stream_memory_ir_core::materialization::build::Role::Transcript
        } else {
            neural_stream_memory_ir_core::materialization::build::Role::Tensor
        };
        for changed in [changed_hash, changed_store, changed_role] {
            assert_eq!(
                super::build_fixtures::accept(
                    &request,
                    super::build_fixtures::inspection(&request)?,
                    super::build_fixtures::context(&request),
                    changed
                ),
                Err(super::build_fixtures::Error::ContentMismatch)
            );
        }
    }
    Ok(())
}

#[test]
fn content_read_scope_and_authority_must_match_the_inspection() -> super::build_fixtures::TestResult
{
    let request = super::build_fixtures::request()?;
    let original = super::build_fixtures::contents();
    assert_eq!(original.scope.training, request.binding());
    let mut rebound = original;
    rebound.scope.training = super::build_fixtures::id(90);
    let mut decision = original;
    decision.authority_decision = super::build_fixtures::id(90);
    for changed in [rebound, decision] {
        assert_eq!(
            super::build_fixtures::accept(
                &request,
                super::build_fixtures::inspection(&request)?,
                super::build_fixtures::context(&request),
                changed
            ),
            Err(super::build_fixtures::Error::ContextChanged)
        );
    }
    Ok(())
}

#[test]
fn read_admission_cannot_precede_permission_cross_expiry_or_claim_the_future(
) -> super::build_fixtures::TestResult {
    let request = super::build_fixtures::request()?;
    for admitted_at in [99, 101, 110, i64::MIN, i64::MAX] {
        let mut contents = super::build_fixtures::contents();
        contents.admitted_at = admitted_at;
        assert_eq!(
            super::build_fixtures::accept(
                &request,
                super::build_fixtures::inspection(&request)?,
                super::build_fixtures::context(&request),
                contents
            ),
            Err(super::build_fixtures::Error::ContextChanged)
        );
    }
    let mut later = super::build_fixtures::context(&request);
    later.authority.now = 109;
    let mut contents = super::build_fixtures::contents();
    contents.admitted_at = 109;
    assert!(super::build_fixtures::accept(
        &request,
        super::build_fixtures::inspection(&request)?,
        later,
        contents
    )
    .is_ok());
    Ok(())
}

#[test]
fn post_read_revocation_and_expiry_discard_otherwise_valid_products(
) -> super::build_fixtures::TestResult {
    let request = super::build_fixtures::request()?;
    let mut revoked = super::build_fixtures::context(&request);
    revoked.authority.allowed = false;
    assert_eq!(
        super::build_fixtures::accept(
            &request,
            super::build_fixtures::inspection(&request)?,
            revoked,
            super::build_fixtures::contents()
        ),
        Err(super::build_fixtures::Error::AuthorityDenied)
    );
    let mut expired = super::build_fixtures::context(&request);
    expired.authority.now = expired.authority.valid_until;
    assert_eq!(
        super::build_fixtures::accept(
            &request,
            super::build_fixtures::inspection(&request)?,
            expired,
            super::build_fixtures::contents()
        ),
        Err(super::build_fixtures::Error::AuthorityTime)
    );
    Ok(())
}

#[test]
fn post_read_witness_and_decision_drift_are_not_fresh_admission(
) -> super::build_fixtures::TestResult {
    let request = super::build_fixtures::request()?;
    let original = super::build_fixtures::context(&request);
    assert!(super::build_fixtures::accept(
        &request,
        super::build_fixtures::inspection(&request)?,
        original,
        super::build_fixtures::contents()
    )
    .is_ok());
    let mut witness = original;
    witness
        .witness
        .as_mut()
        .ok_or("fixture witness missing")?
        .receipt = super::build_fixtures::id(90);
    let mut decision = original;
    decision.authority.decision = super::build_fixtures::id(90);
    for changed in [witness, decision] {
        assert_eq!(
            super::build_fixtures::accept(
                &request,
                super::build_fixtures::inspection(&request)?,
                changed,
                super::build_fixtures::contents()
            ),
            Err(super::build_fixtures::Error::ContextChanged)
        );
    }
    // A post-read clock behind the inspection's. Both authorities are observed at
    // planning, so only the clock goes back.
    let mut inspected = original;
    inspected.authority.now = 102;
    let mut clock = original;
    clock.authority.now = 101;
    let mut contents = super::build_fixtures::contents();
    contents.admitted_at = 102;
    assert_eq!(
        super::build_fixtures::accept(
            &request,
            super::build_fixtures::inspect(
                &request,
                inspected,
                super::build_fixtures::observation()
            )
            .map_err(|error| format!("{error:?}"))?,
            clock,
            contents
        ),
        Err(super::build_fixtures::Error::ContextChanged)
    );
    Ok(())
}
