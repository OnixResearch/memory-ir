/// Translate one native identity. The all-zero digest is the absent identity,
/// which names nothing, so it is refused wherever it appears.
pub(super) fn identity(
    value: &mantle_build_contract::Identity,
) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, super::Error> {
    let hex = value
        .as_str()
        .strip_prefix(mantle_build_contract::BLAKE3_PREFIX)
        .ok_or(super::Error::Wire)?;
    let hash = blake3::Hash::from_hex(hex).map_err(|_error| super::Error::Wire)?;
    if *hash.as_bytes() == [0; 32] {
        return Err(super::Error::Wire);
    }
    Ok(neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(*hash.as_bytes()))
}

pub(super) fn role(
    label: &mantle_build_contract::Label,
) -> Result<neural_stream_memory_ir_core::materialization::build::Role, super::Error> {
    match label.as_str() {
        "tensor" => Ok(neural_stream_memory_ir_core::materialization::build::Role::Tensor),
        "transcript" => Ok(neural_stream_memory_ir_core::materialization::build::Role::Transcript),
        _ => Err(super::Error::ProductLabel),
    }
}

pub(super) fn observation(
    value: &mantle_build_contract::BuildObservation,
) -> Result<neural_stream_memory_ir_core::materialization::build::Observation, super::Error> {
    let products = value
        .products
        .iter()
        .map(|product| {
            Ok(
                neural_stream_memory_ir_core::materialization::build::Product {
                    role: role(&product.name)?,
                    artifact: identity(&product.artifact_identity)?,
                    store: identity(&product.store_identity)?,
                },
            )
        })
        .collect::<Result<Vec<_>, super::Error>>()?;
    let result = neural_stream_memory_ir_core::materialization::build::Observation {
        identity: identity(&value.identity)?,
        invocation: identity(&value.request_identity)?,
        builder: identity(&value.builder_identity)?,
        worker: identity(&value.worker_identity)?,
        store: identity(&value.store_identity)?,
        outcome: outcome(value.outcome),
        cache: cache(&value.cache)?,
        receipt: value.receipt_identity.as_ref().map(identity).transpose()?,
        products,
    };
    debug_assert_eq!(result.products.len(), value.products.len());
    debug_assert_eq!(result.identity, identity(&value.identity)?);
    Ok(result)
}

const fn outcome(
    value: mantle_build_contract::BuildOutcome,
) -> neural_stream_memory_ir_core::materialization::build::Outcome {
    match value {
        mantle_build_contract::BuildOutcome::Success => {
            neural_stream_memory_ir_core::materialization::build::Outcome::Success
        }
        mantle_build_contract::BuildOutcome::Failed => {
            neural_stream_memory_ir_core::materialization::build::Outcome::Failed
        }
        mantle_build_contract::BuildOutcome::Cancelled => {
            neural_stream_memory_ir_core::materialization::build::Outcome::Cancelled
        }
        mantle_build_contract::BuildOutcome::TimedOut => {
            neural_stream_memory_ir_core::materialization::build::Outcome::TimedOut
        }
        mantle_build_contract::BuildOutcome::Unknown => {
            neural_stream_memory_ir_core::materialization::build::Outcome::Unknown
        }
    }
}

fn cache(
    value: &mantle_build_contract::CacheObservation,
) -> Result<neural_stream_memory_ir_core::materialization::build::Cache, super::Error> {
    match (value.kind, &value.source_identity) {
        (mantle_build_contract::CacheKind::None, None) => {
            Ok(neural_stream_memory_ir_core::materialization::build::Cache::None)
        }
        (mantle_build_contract::CacheKind::Local, Some(source)) => Ok(
            neural_stream_memory_ir_core::materialization::build::Cache::Local(identity(source)?),
        ),
        (mantle_build_contract::CacheKind::Substitution, Some(source)) => Ok(
            neural_stream_memory_ir_core::materialization::build::Cache::Substitution(identity(
                source,
            )?),
        ),
        _ => Err(super::Error::Owner(
            mantle_build_contract::ContractError::CacheContradiction,
        )),
    }
}
