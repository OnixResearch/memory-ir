//! Exact pre-generation lineage wire: existing immutable manifests retain readback.

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(rename = "SummaryLineageV1")]
#[serde(deny_unknown_fields)]
struct Wire {
    schema: String,
    epoch: [u8; 32],
    children: Vec<[u8; 32]>,
    leaves: Vec<super::LeafWire>,
    from: i64,
    until: i64,
    compiler_version: [u8; 32],
    compiler_config: [u8; 32],
    policy: [u8; 32],
    authority: [u8; 32],
    tests: Vec<[u8; 32]>,
    known_loss: String,
    uncertainty: String,
}

pub(super) fn decode(bytes: &[u8]) -> Result<super::ManifestWire, super::super::model::Error> {
    let old: Wire = crate::kamacite::codec::decode_untrusted(
        bytes,
        super::schema(),
        crate::kamacite::codec::limits(),
    )?;
    // Even if a decoder ignores an unknown field, it must not reinterpret a
    // generation-bearing manifest as the historical lineage-only wire.
    let historical = kamacite_core::encode_typed_preserves(
        &old,
        super::schema(),
        crate::kamacite::codec::limits(),
    )?;
    if historical.packed_bytes != bytes {
        return Err(super::super::model::Error::Binding);
    }
    if old.schema != super::SCHEMA {
        return Err(super::super::model::Error::Binding);
    }
    debug_assert_eq!(historical.packed_bytes, bytes);
    debug_assert_eq!(old.schema, super::SCHEMA);
    Ok(super::ManifestWire {
        schema: old.schema,
        epoch: old.epoch,
        children: old.children,
        leaves: old.leaves,
        from: old.from,
        until: old.until,
        compiler_version: old.compiler_version,
        compiler_config: old.compiler_config,
        policy: old.policy,
        authority: old.authority,
        tests: old.tests,
        known_loss: old.known_loss,
        uncertainty: old.uncertainty,
        generation: None,
    })
}

#[cfg(test)]
pub(super) fn encode_fixture(
    value: &super::ManifestWire,
) -> Result<Vec<u8>, kamacite_core::PreservesCodecError> {
    let wire = Wire {
        schema: value.schema.clone(),
        epoch: value.epoch,
        children: value.children.clone(),
        leaves: value.leaves.clone(),
        from: value.from,
        until: value.until,
        compiler_version: value.compiler_version,
        compiler_config: value.compiler_config,
        policy: value.policy,
        authority: value.authority,
        tests: value.tests.clone(),
        known_loss: value.known_loss.clone(),
        uncertainty: value.uncertainty.clone(),
    };
    let bytes = kamacite_core::encode_typed_preserves(
        &wire,
        super::schema(),
        crate::kamacite::codec::limits(),
    )?
    .packed_bytes;
    debug_assert!(!bytes.is_empty());
    debug_assert_eq!(value.generation, None);
    Ok(bytes)
}
