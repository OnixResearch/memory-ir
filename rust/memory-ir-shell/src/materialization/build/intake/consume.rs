/// Authenticate before the read, hash the complete returned buffers, then
/// authenticate again. The initial `Checked` never supplies future authority.
/// No failed attempt retries or exposes buffers as accepted products.
// r[impl parametric_memory.boundary]
pub fn load(
    evidence: &mut impl crate::materialization::build::ExecutionEvidencePort,
    reader: &mut impl super::ProductReadPort,
    plan: &neural_stream_memory_ir_core::materialization::training::Plan,
    checked: &crate::materialization::build::Checked,
) -> super::LoadAttempt {
    let mut attempt = super::LoadAttempt {
        returned: None,
        accepted: None,
        failure: None,
    };
    match acquire(evidence, reader, plan, checked, &mut attempt.returned) {
        Ok(loaded) => attempt.accepted = Some(loaded),
        Err(error) => attempt.failure = Some(error),
    }
    debug_assert_ne!(attempt.accepted.is_some(), attempt.failure.is_some());
    attempt
}

fn acquire(
    evidence: &mut impl crate::materialization::build::ExecutionEvidencePort,
    reader: &mut impl super::ProductReadPort,
    plan: &neural_stream_memory_ir_core::materialization::training::Plan,
    checked: &crate::materialization::build::Checked,
    observed: &mut Option<super::Transfer>,
) -> Result<super::Loaded, super::LoadError> {
    let projection = crate::materialization::training::project(plan.request())
        .map_err(|_error| super::LoadError::Binding)?;
    if projection.binding != plan.binding() || projection.binding != checked.binding().training {
        return Err(super::LoadError::Binding);
    }
    let current = refresh(evidence, plan, checked)?;
    let permit = neural_stream_memory_ir_core::materialization::build::authorize_read(
        plan,
        checked.inspection(),
        current,
    )
    .map_err(super::LoadError::Domain)?;
    let returned = reader.read(&permit).map_err(super::LoadError::Read)?;
    let mut transfer = describe(&returned)?;
    *observed = Some(transfer);
    neural_stream_memory_ir_core::materialization::build::check_read_sizes(
        &permit,
        transfer.byte_counts,
    )
    .map_err(super::LoadError::Domain)?;
    if transfer.complete != [true, true] {
        return Err(super::LoadError::Incomplete);
    }
    let products = measure(&returned, transfer.byte_counts);
    transfer.measured = Some(products);
    *observed = Some(transfer);
    let contents = neural_stream_memory_ir_core::materialization::build::Contents {
        scope: returned.scope,
        authority_decision: returned.authority_decision,
        admitted_at: returned.admitted_at,
        products,
    };
    let current = refresh(evidence, plan, checked)?;
    let accepted = neural_stream_memory_ir_core::materialization::build::finish_read(
        plan, permit, current, contents,
    )
    .map_err(super::LoadError::Domain)?;
    debug_assert_eq!(accepted.products(), &products);
    debug_assert_eq!(accepted.inspection().scope(), checked.inspection().scope());
    Ok(super::Loaded {
        evidence: accepted,
        products: returned.products.map(|product| product.bytes),
    })
}

fn refresh(
    evidence: &mut impl crate::materialization::build::ExecutionEvidencePort,
    plan: &neural_stream_memory_ir_core::materialization::training::Plan,
    checked: &crate::materialization::build::Checked,
) -> Result<neural_stream_memory_ir_core::materialization::build::Context, super::LoadError> {
    let facts = evidence
        .authenticate(checked.binding())
        .map_err(super::LoadError::Evidence)?;
    neural_stream_memory_ir_core::materialization::build::inspect_record(
        plan,
        checked.inspection().scope(),
        checked.binding(),
        facts,
        checked.inspection().observation().clone(),
    )
    .map_err(super::LoadError::Domain)?;
    Ok(facts.context)
}

fn describe(returned: &super::Returned) -> Result<super::Transfer, super::LoadError> {
    let sizes = returned
        .products
        .each_ref()
        .map(|product| u64::try_from(product.bytes.len()));
    let [Ok(tensor), Ok(transcript)] = sizes else {
        return Err(super::LoadError::Domain(
            neural_stream_memory_ir_core::materialization::build::Error::ResourceLimit,
        ));
    };
    debug_assert_eq!(
        usize::try_from(tensor).ok(),
        Some(returned.products[0].bytes.len())
    );
    debug_assert_eq!(
        usize::try_from(transcript).ok(),
        Some(returned.products[1].bytes.len())
    );
    Ok(super::Transfer {
        scope: returned.scope,
        authority_decision: returned.authority_decision,
        admitted_at: returned.admitted_at,
        byte_counts: [tensor, transcript],
        complete: returned.products.each_ref().map(|product| product.complete),
        measured: None,
    })
}

fn measure(
    returned: &super::Returned,
    sizes: [u64; 2],
) -> [neural_stream_memory_ir_core::materialization::build::MeasuredProduct; 2] {
    let [tensor, transcript] = returned.products.each_ref();
    [(tensor, sizes[0]), (transcript, sizes[1])].map(|(product, bytes)| {
        neural_stream_memory_ir_core::materialization::build::MeasuredProduct {
            role: product.role,
            content: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                *blake3::hash(&product.bytes).as_bytes(),
            ),
            store: product.store,
            bytes,
        }
    })
}
