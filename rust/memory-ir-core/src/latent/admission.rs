/// Admit a complete store manifest without reading sources, weights, or rows.
///
/// Every identity is required and an absent one is refused by its own field
/// name; the encoder, retriever, and reader may share weights. The store
/// encodes one to [`super::MAX_SOURCES`] sources, each artifact once at
/// nonzero content, and builds one to [`super::MAX_ROWS`] rows per query, each
/// one to [`super::MAX_EMBEDDING_DIMENSION`] wide. Identities are checked
/// first, then the source count, source contents, and repeated artifacts, then
/// the shape. A draft that names a store it re-encodes is then refused with
/// [`super::Error::UnverifiedReencoding`]: it is admitted only against the
/// store it re-encodes, through [`admit_reencoded`]. The admitted sources are
/// ordered by artifact. Admission assigns no lifecycle status and does not
/// show that the store was evaluated.
// r[impl parametric_memory.manifest]
// r[impl parametric_memory.invalidation]
pub fn admit_store(draft: super::StoreDraft) -> Result<super::LatentStore, super::Error> {
    validate_draft(&draft)?;
    if draft.reencodes.is_some() {
        return Err(super::Error::UnverifiedReencoding);
    }
    Ok(seal(draft))
}

/// Admit a draft as a re-encoding of `previous`, from the two manifests alone.
///
/// The draft must pass the structural checks of [`admit_store`], keeping their
/// errors, and name `previous` as the store it re-encodes
/// ([`super::ReencodeError::PredecessorMismatch`]). It must then have its own
/// identity and bind only sources `previous` encoded. When it changed the
/// content of one of them, it binds a new repository epoch, since one
/// immutable epoch cannot hold both contents; a re-encoding that only drops
/// sources may keep the epoch of `previous`. It keeps the encoder, retriever,
/// reader, row shape, and policy of `previous`, since changing any of them
/// makes a new store rather than a re-encoding, and binds a new evaluation
/// report, since the re-encoded store must be evaluated again.
///
/// None of these facts changes, so a re-encoded store is admitted again from
/// its own manifest whatever later happens to the sources of `previous`. That
/// it answers a given re-encode plan is checked once, with
/// [`super::ReencodePlan::accepts`]. Admission grants no read: the new store
/// needs its own promotion and authority.
// r[impl parametric_memory.invalidation]
pub fn admit_reencoded(
    previous: &super::LatentStore,
    draft: super::StoreDraft,
) -> Result<super::LatentStore, super::Error> {
    validate_draft(&draft)?;
    let store = seal(draft);
    validate_reencoding(previous.bindings(), store.bindings()).map_err(super::Error::Reencode)?;
    Ok(store)
}

/// Check every structural binding of a draft: identities, then the sources,
/// then the shape.
fn validate_draft(draft: &super::StoreDraft) -> Result<(), super::Error> {
    validate_identities(draft)?;
    validate_sources(&draft.sources)?;
    validate_shape(draft.shape)
}

/// Seal a validated draft, with its sources ordered by artifact.
fn seal(mut draft: super::StoreDraft) -> super::LatentStore {
    draft
        .sources
        .sort_by(|left, right| left.artifact.cmp(&right.artifact));
    debug_assert!(draft.sources.len() <= super::MAX_SOURCES);
    debug_assert!(draft
        .sources
        .windows(2)
        .all(|pair| pair[0].artifact < pair[1].artifact));
    super::LatentStore(draft)
}

/// Compare an admitted re-encoding with the store it names, in the documented
/// order. Admission ordered both source lists by artifact, each artifact once.
fn validate_reencoding(
    previous: &super::StoreDraft,
    store: &super::StoreDraft,
) -> Result<(), super::ReencodeError> {
    if store.reencodes != Some(previous.identity) {
        return Err(super::ReencodeError::PredecessorMismatch);
    }
    if store.identity == previous.identity {
        return Err(super::ReencodeError::IdentityReused);
    }
    let mut is_content_changed = false;
    for source in &store.sources {
        let Ok(index) = previous
            .sources
            .binary_search_by(|prior| prior.artifact.cmp(&source.artifact))
        else {
            return Err(super::ReencodeError::AddedSource);
        };
        is_content_changed |= previous.sources[index].content != source.content;
    }
    if is_content_changed && store.repository_epoch == previous.repository_epoch {
        return Err(super::ReencodeError::EpochReused);
    }
    if store.encoder != previous.encoder
        || store.retriever != previous.retriever
        || store.reader != previous.reader
        || store.shape != previous.shape
        || store.policy != previous.policy
    {
        return Err(super::ReencodeError::ComponentMismatch);
    }
    if store.evaluation_report == previous.evaluation_report {
        return Err(super::ReencodeError::EvaluationReused);
    }
    Ok(())
}

fn validate_identities(draft: &super::StoreDraft) -> Result<(), super::Error> {
    let encoder = draft.encoder.training;
    let retriever = draft.retriever.training;
    let identities = [
        (draft.identity, "identity"),
        (draft.repository_epoch, "repository_epoch"),
        (draft.encoder.weights, "encoder.weights"),
        (encoder.semantic_inputs, "encoder.training.semantic_inputs"),
        (encoder.code, "encoder.training.code"),
        (encoder.optimizer, "encoder.training.optimizer"),
        (encoder.seed_policy, "encoder.training.seed_policy"),
        (draft.retriever.weights, "retriever.weights"),
        (
            retriever.semantic_inputs,
            "retriever.training.semantic_inputs",
        ),
        (retriever.code, "retriever.training.code"),
        (retriever.optimizer, "retriever.training.optimizer"),
        (retriever.seed_policy, "retriever.training.seed_policy"),
        (draft.reader.content_identity(), "reader"),
        (draft.policy, "policy"),
        (draft.evaluation_report, "evaluation_report"),
    ];
    for (identity, field) in identities {
        required(identity, field)?;
    }
    if let Some(previous) = draft.reencodes {
        required(previous, "reencodes")?;
    }
    Ok(())
}

/// Bound the collection, then refuse an absent content, then a repeated
/// artifact, so a malformed list reports the same error in any order.
fn validate_sources(sources: &[super::EncodedSource]) -> Result<(), super::Error> {
    if sources.is_empty() || sources.len() > super::MAX_SOURCES {
        return Err(super::Error::InvalidSourceCount);
    }
    for source in sources {
        required(source.content, "source.content")?;
    }
    let artifacts: alloc::collections::BTreeSet<_> =
        sources.iter().map(|source| &source.artifact).collect();
    if artifacts.len() != sources.len() {
        return Err(super::Error::DuplicateSource);
    }
    Ok(())
}

fn validate_shape(shape: super::RowShape) -> Result<(), super::Error> {
    if shape.rows == 0
        || shape.rows > super::MAX_ROWS
        || shape.embedding_dimension == 0
        || shape.embedding_dimension > super::MAX_EMBEDDING_DIMENSION
    {
        return Err(super::Error::InvalidShape);
    }
    Ok(())
}

pub(super) fn required(
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    field: &'static str,
) -> Result<(), super::Error> {
    if identity.digest_bytes() == [0; 32] {
        return Err(super::Error::MissingIdentity(field));
    }
    Ok(())
}
