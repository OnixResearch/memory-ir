pub(super) fn required(
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<(), super::Error> {
    if identity.digest_bytes() == [0; 32] {
        return Err(super::Error::MissingIdentity);
    }
    Ok(())
}

pub(super) fn references(
    values: &[neural_stream_memory_ir_contracts_core::ContentIdentity],
) -> Result<(), super::Error> {
    if values.is_empty() || values.len() > super::MAX_REFERENCES {
        return Err(super::Error::InvalidCount);
    }
    for value in values {
        required(*value)?;
    }
    if values.windows(2).any(|pair| pair[0] >= pair[1]) {
        return Err(super::Error::InvalidReferences);
    }
    debug_assert!(!values.is_empty());
    debug_assert!(values.len() <= super::MAX_REFERENCES);
    Ok(())
}

pub(super) fn compiler(value: super::Compiler) -> Result<(), super::Error> {
    required(value.identity.content_identity())?;
    for identity in value.components {
        required(identity)?;
    }
    Ok(())
}

pub(super) fn snapshot(value: super::Snapshot) -> Result<(), super::Error> {
    for identity in [
        value.identity.content_identity(),
        value.compiler.content_identity(),
        value.repository_epoch,
        value.inventory,
    ] {
        required(identity)?;
    }
    for root in super::TrustRoot::ALL {
        required(value.roots.identity(root))?;
    }
    Ok(())
}

pub(super) fn context(value: &super::Context) -> Result<(), super::Error> {
    compiler(value.parent)?;
    snapshot(value.snapshot)?;
    references(&value.sources)?;
    references(&value.evaluations)?;
    required(value.rollback_test)?;
    if value.snapshot.compiler != value.parent.identity {
        return Err(super::Error::InvalidContext);
    }
    if value.lineage.is_empty() || value.lineage.len() > super::MAX_ANCESTORS {
        return Err(super::Error::InvalidCount);
    }
    if value.lineage.last() != Some(&value.parent.identity) {
        return Err(super::Error::LineageMismatch);
    }
    let mut ancestors = alloc::collections::BTreeSet::new();
    for ancestor in &value.lineage {
        required(ancestor.content_identity())?;
        if !ancestors.insert(*ancestor) {
            return Err(super::Error::LineageMismatch);
        }
    }
    debug_assert_eq!(ancestors.len(), value.lineage.len());
    debug_assert!(!ancestors.is_empty());
    Ok(())
}
