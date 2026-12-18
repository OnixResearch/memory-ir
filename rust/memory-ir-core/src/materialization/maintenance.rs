/// Current source status supplied by the authoritative repository shell.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DependencyStatus {
    /// The exact source remains admitted.
    Admitted,
    /// The source was retracted.
    Retracted,
    /// The source failed current admission policy.
    Invalidated,
}

/// One observed repository dependency, not a model-generated assertion.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DependencyObservation {
    /// Exact repository artifact.
    pub artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Currently observed content.
    pub content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Currently observed admission status.
    pub status: DependencyStatus,
}

/// Complete current materialization context, obtained outside the core.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RemediationContext {
    /// Current immutable base-model identity.
    pub base_model: crate::patch::ModelIdentity,
    /// Current admitted evidence-set identity.
    pub evidence_set: crate::patch::CorpusIdentity,
    /// Current compiler contract.
    pub compiler: crate::patch::CompilerIdentity,
    /// Current materialization policy.
    pub policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact current coordinator context, if applicable.
    pub coordinator: Option<super::CoordinatorBinding>,
    /// Bounded dependency snapshot. Missing sources are unsafe, not healthy.
    pub dependencies: alloc::vec::Vec<DependencyObservation>,
}

/// Stable, ordered cause of derivative taint.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum RemediationCause {
    /// The base model changed.
    BaseModelDrift,
    /// The complete training corpus changed.
    EvidenceSetDrift,
    /// The compiler changed.
    CompilerDrift,
    /// The policy changed.
    PolicyDrift,
    /// The coordinator protocol or repository epoch changed.
    CoordinatorDrift,
    /// A retained source was absent from the current snapshot.
    MissingSource(neural_stream_memory_ir_contracts_core::ArtifactId),
    /// The current source bytes differ from the retained training source.
    SourceIdentityDrift(neural_stream_memory_ir_contracts_core::ArtifactId),
    /// The source was retracted or invalidated.
    SourceNotAdmitted(neural_stream_memory_ir_contracts_core::ArtifactId),
}

/// Required effect order. Each step still requires current shell authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RemediationAction {
    /// Deny new routing before subsequent effects.
    BlockNewRoutes,
    /// Observe adapter disablement before permitting rebuild.
    DisableAdapter,
    /// Re-evaluate retained evidence under the current policy.
    ReevaluateEvidence,
    /// Build a new derivative without rewriting the retained manifest. Never
    /// planned for a direct edit, which cannot be reproduced by running it again.
    Rebuild,
}

const REBUILD: [RemediationAction; 4] = [
    RemediationAction::BlockNewRoutes,
    RemediationAction::DisableAdapter,
    RemediationAction::ReevaluateEvidence,
    RemediationAction::Rebuild,
];

const RETIRE: [RemediationAction; 3] = [
    RemediationAction::BlockNewRoutes,
    RemediationAction::DisableAdapter,
    RemediationAction::ReevaluateEvidence,
];

/// A taint decision plus a strictly ordered effect plan, not an effect receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RemediationPlan {
    manifest: neural_stream_memory_ir_contracts_core::ContentIdentity,
    causes: alloc::vec::Vec<RemediationCause>,
    is_rebuildable: bool,
}

impl RemediationPlan {
    /// Return the immutable derivative that must stop receiving new requests.
    #[must_use]
    pub const fn manifest(&self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.manifest
    }

    /// Return canonical, deduplicated causes without destroying retained evidence.
    #[must_use]
    pub fn causes(&self) -> &[RemediationCause] {
        &self.causes
    }

    /// Return the required order; no step is reported as observed.
    ///
    /// A trained derivative ends with `Rebuild`. A direct edit ends with
    /// re-evaluation: its replacement is a new direct-edit manifest with its own
    /// transcript, admitted on its own.
    #[must_use]
    pub const fn actions(&self) -> &'static [RemediationAction] {
        if self.is_rebuildable {
            &REBUILD
        } else {
            &RETIRE
        }
    }
}

/// A re-evaluation demand for a derivative whose read-at-inference sources
/// changed content. It is neither an effect receipt nor permission to route.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReevaluationPlan {
    manifest: neural_stream_memory_ir_contracts_core::ContentIdentity,
    causes: alloc::vec::Vec<RemediationCause>,
    sources: alloc::vec::Vec<super::SourceDependency>,
}

impl ReevaluationPlan {
    /// Return the immutable derivative that must stop receiving new requests.
    #[must_use]
    pub const fn manifest(&self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.manifest
    }

    /// Return the content drift of each changed read-at-inference source.
    #[must_use]
    pub fn causes(&self) -> &[RemediationCause] {
        &self.causes
    }

    /// Return the required order: the weights need neither disabling nor a
    /// rebuild, and no step is reported as observed.
    #[must_use]
    pub const fn actions(&self) -> [RemediationAction; 2] {
        [
            RemediationAction::BlockNewRoutes,
            RemediationAction::ReevaluateEvidence,
        ]
    }

    /// Return every manifest source at its current content, ordered by artifact.
    /// A re-evaluation receipt must bind exactly these sources.
    #[must_use]
    pub fn sources(&self) -> &[super::SourceDependency] {
        &self.sources
    }
}

/// Remediation assessment. No variant authorizes adapter inference.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RemediationDecision {
    /// No drift in this supplied snapshot. Evaluation and authority are still due.
    Unchanged,
    /// Only read-at-inference sources changed content. Block new routes and
    /// re-evaluate on the current sources; nothing is rebuilt.
    ReevaluateOnly(ReevaluationPlan),
    /// Mark the derivative tainted and require ordered remediation.
    Tainted(RemediationPlan),
}

/// Plan remediation from explicit, bounded current facts.
///
/// Content drift that touches only read-at-inference sources asks for
/// re-evaluation. Every other cause, including a missing or unadmitted source of
/// either role, taints the derivative and plans disablement before rebuild.
/// An all-zero current identity is absent, not drift, so it is refused with
/// [`super::Error::MissingIdentity`] before any plan.
// r[impl parametric_memory.invalidation]
pub fn plan_remediation(
    manifest: &super::AdapterManifest,
    current: &RemediationContext,
) -> Result<RemediationDecision, super::Error> {
    validate_context(manifest, current)?;
    let bindings = manifest.bindings();
    let mut causes = context_causes(bindings, current);
    for source in &bindings.sources {
        let observed = current
            .dependencies
            .iter()
            .find(|item| item.artifact == source.artifact);
        match observed {
            None => {
                causes.insert(RemediationCause::MissingSource(source.artifact.clone()));
            }
            Some(observation) => {
                causes = source_causes(source, observation, causes);
            }
        }
    }
    if causes.is_empty() {
        return Ok(RemediationDecision::Unchanged);
    }
    debug_assert!(bindings.sources.len() <= super::MAX_SOURCES);
    debug_assert!(causes.len() <= super::MAX_SOURCES.saturating_mul(2).saturating_add(5));
    if causes.iter().all(|cause| is_reevaluable(bindings, cause)) {
        return Ok(RemediationDecision::ReevaluateOnly(ReevaluationPlan {
            manifest: bindings.identity,
            causes: causes.into_iter().collect(),
            sources: current_sources(bindings, current),
        }));
    }
    Ok(RemediationDecision::Tainted(RemediationPlan {
        manifest: bindings.identity,
        causes: causes.into_iter().collect(),
        is_rebuildable: matches!(bindings.derivation, super::Derivation::Trained(_)),
    }))
}

fn is_reevaluable(bindings: &super::ManifestDraft, cause: &RemediationCause) -> bool {
    let RemediationCause::SourceIdentityDrift(artifact) = cause else {
        return false;
    };
    bindings.sources.iter().any(|source| {
        source.artifact == *artifact && source.role == super::SourceRole::ReadAtInference
    })
}

fn current_sources(
    bindings: &super::ManifestDraft,
    current: &RemediationContext,
) -> alloc::vec::Vec<super::SourceDependency> {
    let mut sources: alloc::vec::Vec<super::SourceDependency> = bindings
        .sources
        .iter()
        .filter_map(|source| {
            current
                .dependencies
                .iter()
                .find(|observed| observed.artifact == source.artifact)
                .map(|observed| super::SourceDependency {
                    artifact: source.artifact.clone(),
                    content: observed.content,
                    role: source.role,
                })
        })
        .collect();
    sources.sort_by(|left, right| left.artifact.cmp(&right.artifact));
    // Only content drift reaches here, so every source was observed.
    debug_assert_eq!(sources.len(), bindings.sources.len());
    sources
}

fn validate_context(
    manifest: &super::AdapterManifest,
    current: &RemediationContext,
) -> Result<(), super::Error> {
    let identities = [
        (current.base_model.content_identity(), "current.base_model"),
        (
            current.evidence_set.content_identity(),
            "current.evidence_set",
        ),
        (current.compiler.content_identity(), "current.compiler"),
        (current.policy, "current.policy"),
    ];
    for (identity, field) in identities {
        super::admission::required(identity, field)?;
    }
    if let Some(coordinator) = current.coordinator {
        super::admission::required(
            coordinator.action_protocol,
            "current.coordinator.action_protocol",
        )?;
        super::admission::required(
            coordinator.repository_epoch,
            "current.coordinator.repository_epoch",
        )?;
    }
    if current.dependencies.len() > super::MAX_SOURCES {
        return Err(super::Error::InvalidObservationSet);
    }
    let mut seen = alloc::collections::BTreeSet::new();
    for observation in &current.dependencies {
        if !seen.insert(&observation.artifact) {
            return Err(super::Error::InvalidObservationSet);
        }
        if !manifest
            .bindings()
            .sources
            .iter()
            .any(|source| source.artifact == observation.artifact)
        {
            return Err(super::Error::UnexpectedObservation);
        }
        super::admission::required(observation.content, "observation.content")?;
    }
    debug_assert_eq!(seen.len(), current.dependencies.len());
    debug_assert!(seen.len() <= manifest.bindings().sources.len());
    Ok(())
}

pub fn context_causes(
    bindings: &super::ManifestDraft,
    current: &RemediationContext,
) -> alloc::collections::BTreeSet<RemediationCause> {
    let comparisons = [
        (
            bindings.base_model != current.base_model,
            RemediationCause::BaseModelDrift,
        ),
        (
            bindings.evidence_set != current.evidence_set,
            RemediationCause::EvidenceSetDrift,
        ),
        (
            bindings.compiler != current.compiler,
            RemediationCause::CompilerDrift,
        ),
        (
            bindings.policy != current.policy,
            RemediationCause::PolicyDrift,
        ),
        (
            bindings.coordinator != current.coordinator,
            RemediationCause::CoordinatorDrift,
        ),
    ];
    let changed_count = comparisons.iter().filter(|(changed, _)| *changed).count();
    let causes: alloc::collections::BTreeSet<RemediationCause> = comparisons
        .into_iter()
        .filter_map(|(changed, cause)| changed.then_some(cause))
        .collect();
    debug_assert_eq!(causes.len(), changed_count);
    debug_assert!(causes.len() <= 5);
    causes
}

pub fn source_causes(
    source: &super::SourceDependency,
    observed: &DependencyObservation,
    mut causes: alloc::collections::BTreeSet<RemediationCause>,
) -> alloc::collections::BTreeSet<RemediationCause> {
    if observed.content != source.content {
        causes.insert(RemediationCause::SourceIdentityDrift(
            source.artifact.clone(),
        ));
    }
    if observed.status != DependencyStatus::Admitted {
        causes.insert(RemediationCause::SourceNotAdmitted(source.artifact.clone()));
    }
    causes
}
