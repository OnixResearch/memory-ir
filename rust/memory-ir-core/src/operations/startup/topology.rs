//! Frozen service topology, host placement, trust map, network paths, and
//! protected-effect ceilings.

/// One service selected by the deployment composition root.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Service {
    /// Evidence ingress and quarantine.
    Ingress,
    /// The single repository writer.
    Writer,
    /// Read-only repository replica.
    Replica,
    /// Snapshot-bound query service.
    Query,
    /// Task-image linking service.
    TaskImage,
    /// Model proposer.
    Proposer,
    /// Runtime memory coordinator.
    Coordinator,
    /// Parametric adapter trainer.
    Trainer,
    /// Tensor store.
    TensorStore,
    /// Matched-arm evaluator.
    Evaluator,
    /// Independent judge.
    Judge,
    /// External-custody signer front end.
    Signer,
    /// Release promoter.
    Promoter,
    /// Receipt and evidence exporter.
    Exporter,
    /// Backup and restore service.
    Backup,
    /// Operator control plane.
    Operator,
}

/// Every service the composition root must select, in canonical order.
pub const SERVICES: [Service; 16] = [
    Service::Ingress,
    Service::Writer,
    Service::Replica,
    Service::Query,
    Service::TaskImage,
    Service::Proposer,
    Service::Coordinator,
    Service::Trainer,
    Service::TensorStore,
    Service::Evaluator,
    Service::Judge,
    Service::Signer,
    Service::Promoter,
    Service::Exporter,
    Service::Backup,
    Service::Operator,
];

/// Effect class a service may hold under the frozen trust map.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Effect {
    /// Read repository or evidence state.
    Read,
    /// Commit repository state.
    Write,
    /// Quarantine inbound evidence.
    Quarantine,
    /// Train a parametric adapter.
    Train,
    /// Evaluate or judge a candidate.
    Evaluate,
    /// Request an externally custodied signature.
    Sign,
    /// Promote a signed release.
    Promote,
    /// Export receipts or bounded evidence.
    Export,
    /// Stage or publish a restore.
    Restore,
    /// Submit operator incident actions.
    Operate,
}

/// Exact identities one service binds. Every field is a BLAKE3 identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Identities {
    /// Built binary.
    pub binary: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reviewed configuration.
    pub configuration: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reviewed memory or authority policy.
    pub policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Payload schema.
    pub schema: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Wire protocol.
    pub protocol: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Repository the service reads or writes.
    pub repository: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Model or evaluator weights, or a declared no-model identity.
    pub model: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Adapter contract.
    pub adapter: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// One service bound to exact identities and one reviewed host placement.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Binding {
    /// Selected service.
    pub service: Service,
    /// Exact identities.
    pub identities: Identities,
    /// Reviewed host placement identity.
    pub host: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// One admitted directed network path.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Link {
    /// Calling service.
    pub source: Service,
    /// Called service.
    pub target: Service,
}

/// One trust-map entry granting an effect class to a service.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Trust {
    /// Trusted service.
    pub service: Service,
    /// Granted effect class.
    pub effect: Effect,
}

/// Frozen protected-effect ceilings for one deployment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Ceilings {
    /// Maximum admitted protected effects.
    pub protected_effect_count: u32,
    /// Maximum signing requests sent to external custody.
    pub signing_request_count: u32,
    /// Maximum bytes exported by observability and evidence export.
    pub export_bytes: u64,
}

/// One complete deployment profile.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Profile {
    /// Exactly one binding for every service.
    pub bindings: alloc::vec::Vec<Binding>,
    /// Admitted network paths.
    pub links: alloc::vec::Vec<Link>,
    /// Trust map.
    pub trust: alloc::vec::Vec<Trust>,
    /// Effect ceilings.
    pub ceilings: Ceilings,
    /// Authority epoch the profile was reviewed under.
    pub authority_epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// The reviewed profile and the selection a shell declares at startup.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Selection {
    /// Reviewed frozen profile.
    pub frozen: Profile,
    /// Declared selection; ambient discovery declares nothing.
    pub declared: Profile,
}

/// Startup rejection. Every variant fails before any repository operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompositionError {
    /// No single admitted repository writer was declared.
    MissingWriter,
    /// The reviewed profile itself is incomplete, unbound, or over-trusted.
    ProfileInvalid,
    /// No binding was declared for a service.
    MissingService(Service),
    /// A service was declared more than once.
    DuplicateService(Service),
    /// A declared binding differs from the reviewed binding.
    UnadmittedBinding(Service),
    /// A declared network path is not in the reviewed profile.
    UnadmittedLink(Link),
    /// A declared trust entry is not in the reviewed profile.
    UnadmittedTrust(Trust),
    /// Declared ceilings differ from the reviewed ceilings.
    CeilingsMismatch,
    /// The declared authority epoch is not the reviewed epoch.
    AuthorityEpochMismatch,
}

/// An admitted deployment. Only [`compose`] constructs it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Deployment {
    profile: Profile,
}

impl Deployment {
    /// Return the admitted binding of one service.
    #[must_use]
    pub fn binding(&self, service: Service) -> Option<&Binding> {
        self.profile
            .bindings
            .iter()
            .find(|row| row.service == service)
    }

    /// Return the admitted bindings in canonical service order.
    #[must_use]
    pub fn bindings(&self) -> &[Binding] {
        &self.profile.bindings
    }

    /// Return the admitted network paths, ordered by calling then called
    /// service.
    #[must_use]
    pub fn links(&self) -> &[Link] {
        &self.profile.links
    }

    /// Return the admitted trust map, ordered by service then effect.
    #[must_use]
    pub fn trust(&self) -> &[Trust] {
        &self.profile.trust
    }

    /// Return whether the trust map grants one effect to one service.
    #[must_use]
    pub fn allows(&self, trust: Trust) -> bool {
        self.profile.trust.contains(&trust)
    }

    /// Return the frozen effect ceilings.
    #[must_use]
    pub const fn ceilings(&self) -> Ceilings {
        self.profile.ceilings
    }

    /// Return the admitted authority epoch.
    #[must_use]
    pub const fn authority_epoch(&self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.profile.authority_epoch
    }
}

// r[impl memory_operations.composition]
/// Admit a declared deployment against the reviewed profile.
///
/// # Errors
///
/// Returns the missing writer first, then an invalid reviewed profile, then
/// the first missing, duplicate, or unadmitted binding, path, trust entry,
/// ceiling, or authority epoch.
pub fn compose(selection: &Selection) -> Result<Deployment, CompositionError> {
    let frozen = &selection.frozen;
    let declared = &selection.declared;
    if !super::assembly::has_writer(frozen) || !super::assembly::has_writer(declared) {
        return Err(CompositionError::MissingWriter);
    }
    if !super::assembly::is_reviewable(frozen) {
        return Err(CompositionError::ProfileInvalid);
    }
    super::assembly::check_bindings(selection)?;
    if let Some(link) = declared
        .links
        .iter()
        .find(|row| !frozen.links.contains(row))
    {
        return Err(CompositionError::UnadmittedLink(*link));
    }
    if let Some(trust) = declared
        .trust
        .iter()
        .find(|row| !frozen.trust.contains(row))
    {
        return Err(CompositionError::UnadmittedTrust(*trust));
    }
    if declared.ceilings != frozen.ceilings {
        return Err(CompositionError::CeilingsMismatch);
    }
    if declared.authority_epoch != frozen.authority_epoch {
        return Err(CompositionError::AuthorityEpochMismatch);
    }
    let mut profile = frozen.clone();
    // The admitted topology is canonical, whatever the reviewed profile's own
    // order: bindings in service order (the derived `Service` order is
    // `SERVICES` order), links and trust by their services and effect.
    profile.bindings.sort_by_key(|row| row.service);
    profile.links.retain(|row| declared.links.contains(row));
    profile.trust.retain(|row| declared.trust.contains(row));
    profile.links.sort_by_key(|row| (row.source, row.target));
    profile.trust.sort_by_key(|row| (row.service, row.effect));
    debug_assert_eq!(profile.bindings.len(), SERVICES.len());
    debug_assert!(profile
        .trust
        .iter()
        .all(|row| super::assembly::is_permitted(*row)));
    Ok(Deployment { profile })
}
