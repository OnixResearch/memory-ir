// r[verify parametric_memory.boundary]
#[test]
fn complete_buffers_are_hashed_between_two_fresh_lookups() -> super::native_fixture::TestResult {
    let mut case = super::read_fixture::case()?;
    let attempt = case.load();
    assert_eq!(attempt.failure, None);
    assert_eq!(*case.trace.borrow(), ["evidence", "read", "evidence"]);
    assert_eq!(case.reader.admitted.ok_or("permission")?.now, 103);
    let loaded = attempt.accepted.ok_or("accepted")?;
    assert_eq!(loaded.products()[0], b"opaque tensor bytes");
    for (product, bytes) in loaded.evidence().products().iter().zip(loaded.products()) {
        assert_eq!(product.content, super::native_fixture::digest(bytes));
        assert_eq!(
            product.bytes,
            u64::try_from(bytes.len()).map_err(|error| error.to_string())?
        );
    }
    assert_eq!(attempt.returned.ok_or("return")?.complete, [true, true]);
    Ok(())
}

#[test]
fn changed_and_truncated_buffers_never_become_accepted_contents()
-> super::native_fixture::TestResult {
    for index in 0..2 {
        for truncate in [false, true] {
            let mut case = super::read_fixture::case()?;
            let bytes = &mut case.returned_mut()?.products[index].bytes;
            if truncate {
                bytes.pop();
            } else {
                bytes[0] ^= 1;
            }
            let attempt = case.load();
            assert_eq!(
                attempt.failure,
                Some(neural_stream_memory_ir_shell::materialization::build::LoadError::Domain(neural_stream_memory_ir_core::materialization::build::Error::ContentMismatch))
            );
            assert!(attempt.returned.ok_or("returned")?.measured.is_some());
            assert!(attempt.accepted.is_none());
            assert_eq!(*case.trace.borrow(), ["evidence", "read", "evidence"]);
        }
    }
    Ok(())
}

#[test]
fn prefixes_empty_and_excessive_payloads_reject_before_hashing() -> super::native_fixture::TestResult
{
    for index in 0..2 {
        for mode in 0..3 {
            let mut case = super::read_fixture::case()?;
            let limits = case.native.plan.request().bindings().limits;
            let limit_bytes = [limits.tensor_bytes, limits.log_bytes][index];
            let product = &mut case.returned_mut()?.products[index];
            let expected = match mode {
                0 => {
                    product.complete = false;
                    neural_stream_memory_ir_shell::materialization::build::LoadError::Incomplete
                }
                1 => {
                    product.bytes.clear();
                    neural_stream_memory_ir_shell::materialization::build::LoadError::Domain(
                        neural_stream_memory_ir_core::materialization::build::Error::ResourceLimit,
                    )
                }
                _ => {
                    product.bytes =
                        vec![
                            0;
                            usize::try_from(limit_bytes.checked_add(1).ok_or("fixture overflow")?)
                                .map_err(|error| error.to_string())?
                        ];
                    neural_stream_memory_ir_shell::materialization::build::LoadError::Domain(
                        neural_stream_memory_ir_core::materialization::build::Error::ResourceLimit,
                    )
                }
            };
            let attempt = case.load();
            assert_eq!(attempt.failure, Some(expected));
            assert!(attempt.accepted.is_none());
            assert!(attempt.returned.ok_or("returned")?.measured.is_none());
            assert_eq!(*case.trace.borrow(), ["evidence", "read"]);
        }
    }
    Ok(())
}

#[test]
fn missing_revoked_expired_and_rebound_evidence_prevents_reads() -> super::native_fixture::TestResult
{
    for variant in 0..7 {
        let mut case = super::read_fixture::case()?;
        let mut facts = case.before;
        match variant {
            0 => facts.context.witness = None,
            1 => facts.context.authority.allowed = false,
            2 => facts.context.authority.now = 110,
            3 => facts.binding.request_record = super::native_fixture::digest(b"other record"),
            4 => facts.product_kind =
                neural_stream_memory_ir_core::materialization::build::IdentityKind::NativeArchive,
            5 => facts.context.authority.decision = super::native_fixture::digest(b"new grant"),
            _ => facts.context.authority.valid_until = 111,
        }
        case.facts(facts, case.after);
        let attempt = case.load();
        assert!(attempt.failure.is_some());
        assert!(attempt.returned.is_none());
        assert!(attempt.accepted.is_none());
        assert_eq!(*case.trace.borrow(), ["evidence"]);
    }
    Ok(())
}

// r[verify parametric_memory.receipt]
#[test]
fn post_acquisition_authority_and_record_changes_keep_only_observed_metadata()
-> super::native_fixture::TestResult {
    for variant in 0..8 {
        let mut case = super::read_fixture::case()?;
        let mut facts = case.after;
        match variant {
            0 => facts.context.authority.allowed = false,
            1 => facts.context.authority.now = 110,
            2 => facts.context.authority.decision = super::native_fixture::digest(b"new decision"),
            3 => facts.context.authority.valid_until = 111,
            4 => facts.context.authority.now = 102,
            5 => {
                facts.binding.observation_record = super::native_fixture::digest(b"different bytes")
            }
            6 => {
                facts.product_kind =
                    neural_stream_memory_ir_core::materialization::build::IdentityKind::Attestation
            }
            _ => {
                facts.context.witness.as_mut().ok_or("witness")?.receipt =
                    super::native_fixture::digest(b"other execution")
            }
        }
        case.facts(case.before, facts);
        let attempt = case.load();
        assert!(attempt.failure.is_some());
        assert!(attempt.accepted.is_none());
        assert!(attempt.returned.ok_or("returned")?.measured.is_some());
        assert_eq!(*case.trace.borrow(), ["evidence", "read", "evidence"]);
    }
    Ok(())
}

#[test]
fn returned_scope_permission_role_store_and_time_do_not_override_the_grant()
-> super::native_fixture::TestResult {
    for variant in 0..8 {
        let mut case = super::read_fixture::case()?;
        let returned = case.returned_mut()?;
        match variant {
            0 => returned.scope.worker = super::native_fixture::digest(b"other worker"),
            1 => returned.authority_decision = super::native_fixture::digest(b"other grant"),
            2 => {
                returned.products[0].role =
                    neural_stream_memory_ir_core::materialization::build::Role::Transcript
            }
            3 => returned.products[1].store = super::native_fixture::digest(b"other store"),
            4 => returned.admitted_at = 102,
            5 => returned.admitted_at = 110,
            6 => returned.admitted_at = 106,
            _ => returned.products.swap(0, 1),
        }
        let attempt = case.load();
        assert!(attempt.failure.is_some());
        assert!(attempt.accepted.is_none());
        assert!(attempt.returned.is_some());
        assert_eq!(*case.trace.borrow(), ["evidence", "read", "evidence"]);
    }
    Ok(())
}

#[test]
fn service_failures_and_unknown_read_effects_never_retry() -> super::native_fixture::TestResult {
    for failure in [
        super::native_fixture::PortFailure::MissingCapability,
        super::native_fixture::PortFailure::Unavailable,
        super::native_fixture::PortFailure::Timeout,
        super::native_fixture::PortFailure::Cancelled,
        super::native_fixture::PortFailure::AuthorityRevoked,
    ] {
        for position in 0_usize..3 {
            let mut case = super::read_fixture::case()?;
            match position {
                0 => case.evidence.responses[0] = Err(failure),
                1 => case.reader.response = Some(Err(failure)),
                _ => case.evidence.responses[1] = Err(failure),
            }
            let attempt = case.load();
            let expected = if position == 1 {
                neural_stream_memory_ir_shell::materialization::build::LoadError::Read(failure)
            } else {
                neural_stream_memory_ir_shell::materialization::build::LoadError::Evidence(failure)
            };
            assert_eq!(attempt.failure, Some(expected));
            assert_eq!(attempt.returned.is_some(), position == 2);
            assert!(attempt.accepted.is_none());
            assert_eq!(
                case.trace.borrow().len(),
                position.checked_add(1).ok_or("fixture overflow")?
            );
        }
    }
    Ok(())
}
