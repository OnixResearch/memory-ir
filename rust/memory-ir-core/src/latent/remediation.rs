/// Current deployment facts and a bounded source snapshot, obtained outside
/// the core.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoreContext {
    /// Current frozen reader model.
    pub reader: crate::patch::ModelIdentity,
    /// Current encoder weights.
    pub encoder: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current retriever weights.
    pub retriever: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current encoding and admission policy.
    pub policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Bounded snapshot of the store's sources, at most one observation per
    /// artifact. A missing observation is unsafe, not healthy: it retires the
    /// store.
    pub dependencies: alloc::vec::Vec<crate::materialization::DependencyObservation>,
}

/// Stable, ordered cause of a store's staleness.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum StoreCause {
    /// The current reader model differs from the bound one.
    ReaderDrift,
    /// The current encoder weights differ from the bound ones.
    EncoderDrift,
    /// The current retriever weights differ from the bound ones.
    RetrieverDrift,
    /// The current policy differs from the bound one.
    PolicyDrift,
    /// An encoded source is absent from the current snapshot.
    MissingSource(neural_stream_memory_ir_contracts_core::ArtifactId),
    /// An encoded source was retracted or failed current admission.
    SourceNotAdmitted(neural_stream_memory_ir_contracts_core::ArtifactId),
    /// An encoded source's current content differs from the content encoded.
    SourceContentDrift(neural_stream_memory_ir_contracts_core::ArtifactId),
}

/// Required effect order. Each step still requires current shell authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoreAction {
    /// Deny new reads of the store before any later effect.
    BlockNewRoutes,
    /// Observe the store's disablement; it is not read again.
    DisableStore,
    /// Encode the plan's sources into a new store with the same components.
    ReencodeSources,
    /// Evaluate the re-encoded store; no earlier evaluation carries over.
    ReevaluateStore,
}

/// A re-encode demand for a store whose sources changed. It is neither an
/// effect receipt nor permission to read any store.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReencodePlan {
    store: neural_stream_memory_ir_contracts_core::ContentIdentity,
    causes: alloc::vec::Vec<StoreCause>,
    sources: alloc::vec::Vec<super::EncodedSource>,
}

impl ReencodePlan {
    /// Return the store that must stop receiving new reads.
    #[must_use]
    pub const fn store(&self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.store
    }

    /// Return the canonical, deduplicated causes.
    #[must_use]
    pub fn causes(&self) -> &[StoreCause] {
        &self.causes
    }

    /// Return every encoded source the snapshot observed as admitted, at its
    /// current content and ordered by artifact. A re-encoded store answers
    /// this plan only if it binds exactly these sources.
    #[must_use]
    pub fn sources(&self) -> &[super::EncodedSource] {
        &self.sources
    }

    /// Check that an admitted store answers this plan: it re-encodes this
    /// plan's store, else [`super::ReencodeError::PredecessorMismatch`], and
    /// binds exactly [`Self::sources`], else
    /// [`super::ReencodeError::SourceMismatch`]. The shell runs this once, when
    /// it accepts a re-encoding as the answer to this plan; admitting that
    /// store again later needs only its predecessor, through
    /// [`super::admit_reencoded`].
    // r[impl parametric_memory.invalidation]
    pub fn accepts(&self, store: &super::LatentStore) -> Result<(), super::ReencodeError> {
        let bindings = store.bindings();
        if bindings.reencodes != Some(self.store) {
            return Err(super::ReencodeError::PredecessorMismatch);
        }
        if bindings.sources != self.sources {
            return Err(super::ReencodeError::SourceMismatch);
        }
        Ok(())
    }

    /// Return the required order; no step is reported as observed. The
    /// re-encoding is a new store, admitted against this plan's store with
    /// [`super::admit_reencoded`] and accepted as its answer with
    /// [`Self::accepts`]; the old manifest is never rewritten.
    #[must_use]
    pub const fn actions(&self) -> [StoreAction; 3] {
        [
            StoreAction::BlockNewRoutes,
            StoreAction::ReencodeSources,
            StoreAction::ReevaluateStore,
        ]
    }
}

/// A disable demand for a store that no re-encoding can repair. It is neither
/// an effect receipt nor permission to read any store.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RetirePlan {
    store: neural_stream_memory_ir_contracts_core::ContentIdentity,
    causes: alloc::vec::Vec<StoreCause>,
}

impl RetirePlan {
    /// Return the store that must stop receiving new reads.
    #[must_use]
    pub const fn store(&self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.store
    }

    /// Return the canonical, deduplicated causes.
    #[must_use]
    pub fn causes(&self) -> &[StoreCause] {
        &self.causes
    }

    /// Return the required order; no step is reported as observed. A
    /// replacement is a new store, admitted on its own.
    #[must_use]
    pub const fn actions(&self) -> [StoreAction; 2] {
        [StoreAction::BlockNewRoutes, StoreAction::DisableStore]
    }
}

/// Store remediation assessment. No variant authorizes a read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StoreRemediation {
    /// No drift in this supplied snapshot. Evaluation, status, and authority
    /// are still due.
    Unchanged,
    /// Observed sources changed or were retracted or invalidated, while the
    /// components and policy held and every source was observed: block new
    /// reads, re-encode the sources still admitted, and evaluate the new store.
    Reencode(ReencodePlan),
    /// The reader, encoder, retriever, or policy changed, an encoded source is
    /// missing from the snapshot, or no admitted source is left: block new
    /// reads and disable the store.
    Retire(RetirePlan),
}

/// Plan a store's remediation from explicit, bounded current facts.
///
/// An observed retraction, invalidation, or content change of an encoded source
/// asks for a re-encode plan naming exactly the encoded sources the snapshot
/// observed as admitted, at their current content. A changed reader, encoder,
/// retriever, or policy retires the store instead: re-encoding with the bound
/// components cannot produce a store the current deployment reads, so its
/// replacement is a new store. An encoded source missing from the snapshot
/// retires it too, as a missing source taints a parametric patch: a partial
/// snapshot cannot say what a re-encoding should contain. So does the loss of
/// every source, since nothing is left to encode.
///
/// An all-zero identity is absent, not drift. Before any plan, the facts are
/// refused in this order: an all-zero current identity with
/// [`super::Error::MissingIdentity`] naming its field; more than
/// [`super::MAX_SOURCES`] observations with
/// [`super::Error::InvalidObservationSet`]; an all-zero observed content with
/// `MissingIdentity`; a repeated artifact with `InvalidObservationSet`; and an
/// artifact the store does not encode with
/// [`super::Error::UnexpectedObservation`].
// r[impl parametric_memory.invalidation]
pub fn plan_store_remediation(
    store: &super::LatentStore,
    current: &StoreContext,
) -> Result<StoreRemediation, super::Error> {
    let observed = observations(store, current)?;
    let bindings = store.bindings();
    let mut causes = component_causes(bindings, current);
    let mut sources = alloc::vec::Vec::new();
    for source in &bindings.sources {
        let Some(observation) = observed.get(&source.artifact) else {
            causes.insert(StoreCause::MissingSource(source.artifact.clone()));
            continue;
        };
        if observation.content != source.content {
            causes.insert(StoreCause::SourceContentDrift(source.artifact.clone()));
        }
        if observation.status == crate::materialization::DependencyStatus::Admitted {
            sources.push(super::EncodedSource {
                artifact: source.artifact.clone(),
                content: observation.content,
            });
        } else {
            causes.insert(StoreCause::SourceNotAdmitted(source.artifact.clone()));
        }
    }
    if causes.is_empty() {
        return Ok(StoreRemediation::Unchanged);
    }
    if sources.is_empty() || !causes.iter().all(is_reencodable) {
        return Ok(StoreRemediation::Retire(RetirePlan {
            store: bindings.identity,
            causes: causes.into_iter().collect(),
        }));
    }
    // No source is missing, so the snapshot observed every encoded source.
    // Admission ordered them by artifact, and the kept sources keep that order.
    debug_assert_eq!(observed.len(), bindings.sources.len());
    debug_assert!(sources
        .windows(2)
        .all(|pair| pair[0].artifact < pair[1].artifact));
    Ok(StoreRemediation::Reencode(ReencodePlan {
        store: bindings.identity,
        causes: causes.into_iter().collect(),
        sources,
    }))
}

/// Whether re-encoding the observed admitted sources answers a cause. Only an
/// observed retraction, invalidation, or content change does. Re-encoding with
/// the bound components cannot answer a changed reader, encoder, retriever, or
/// policy, and a source missing from the snapshot leaves the contents of a
/// re-encoding unknown.
fn is_reencodable(cause: &StoreCause) -> bool {
    matches!(
        cause,
        StoreCause::SourceNotAdmitted(_) | StoreCause::SourceContentDrift(_)
    )
}

/// Validate the snapshot: identities, then its size, then every observed
/// content, then repeated artifacts, then artifacts outside the store.
fn observations<'a>(
    store: &super::LatentStore,
    current: &'a StoreContext,
) -> Result<
    alloc::collections::BTreeMap<
        &'a neural_stream_memory_ir_contracts_core::ArtifactId,
        &'a crate::materialization::DependencyObservation,
    >,
    super::Error,
> {
    let identities = [
        (current.reader.content_identity(), "current.reader"),
        (current.encoder, "current.encoder"),
        (current.retriever, "current.retriever"),
        (current.policy, "current.policy"),
    ];
    for (identity, field) in identities {
        super::admission::required(identity, field)?;
    }
    if current.dependencies.len() > super::MAX_SOURCES {
        return Err(super::Error::InvalidObservationSet);
    }
    for observation in &current.dependencies {
        super::admission::required(observation.content, "observation.content")?;
    }
    let mut observed = alloc::collections::BTreeMap::new();
    for observation in &current.dependencies {
        if observed
            .insert(&observation.artifact, observation)
            .is_some()
        {
            return Err(super::Error::InvalidObservationSet);
        }
    }
    let encoded: alloc::collections::BTreeSet<_> = store
        .bindings()
        .sources
        .iter()
        .map(|source| &source.artifact)
        .collect();
    if !observed.keys().all(|artifact| encoded.contains(artifact)) {
        return Err(super::Error::UnexpectedObservation);
    }
    debug_assert!(observed.len() <= encoded.len());
    Ok(observed)
}

fn component_causes(
    bindings: &super::StoreDraft,
    current: &StoreContext,
) -> alloc::collections::BTreeSet<StoreCause> {
    let comparisons = [
        (bindings.reader != current.reader, StoreCause::ReaderDrift),
        (
            bindings.encoder.weights != current.encoder,
            StoreCause::EncoderDrift,
        ),
        (
            bindings.retriever.weights != current.retriever,
            StoreCause::RetrieverDrift,
        ),
        (bindings.policy != current.policy, StoreCause::PolicyDrift),
    ];
    comparisons
        .into_iter()
        .filter_map(|(changed, cause)| changed.then_some(cause))
        .collect()
}
