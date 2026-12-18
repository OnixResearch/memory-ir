/// Adapter role selected by the visible pilot composition root.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Role {
    /// Versioned memory repository adapter.
    Repository,
    /// Snapshot-bound query adapter.
    Query,
    /// Runtime policy or model adapter.
    Model,
    /// Matched-arm evaluator adapter.
    Evaluator,
    /// Authority-fact observation adapter.
    Authority,
    /// Typed skill or tool execution adapter.
    Tool,
    /// Parametric adapter trainer.
    Trainer,
    /// Pointer or epoch publication adapter.
    Publication,
    /// Receipt projection adapter.
    Receipt,
}

/// Every role the composition root must select, in canonical order.
pub const ROLES: [Role; 9] = [
    Role::Repository,
    Role::Query,
    Role::Model,
    Role::Evaluator,
    Role::Authority,
    Role::Tool,
    Role::Trainer,
    Role::Publication,
    Role::Receipt,
];

/// One exact adapter identity bound to one role.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Binding {
    /// Selected role.
    pub role: Role,
    /// BLAKE3 identity of the admitted adapter contract.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Frozen protected-effect ceilings for one pilot run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Ceilings {
    /// Maximum admitted protected effects.
    pub protected_effect_count: u32,
    /// Maximum admitted tool calls.
    pub tool_call_count: u32,
    /// Maximum resource bytes charged across admitted effects.
    pub resource_bytes: u64,
}

/// The preregistered adapter cohort and ceilings.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FrozenCohort {
    /// Exactly one admitted binding for every role.
    pub bindings: alloc::vec::Vec<Binding>,
    /// Frozen effect ceilings.
    pub ceilings: Ceilings,
    /// Frozen authority epoch.
    pub authority_epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// The adapter selection a shell declares at startup.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Declaration {
    /// Declared role bindings; ambient discovery declares nothing.
    pub bindings: alloc::vec::Vec<Binding>,
    /// Declared effect ceilings.
    pub ceilings: Ceilings,
    /// Observed current authority epoch.
    pub authority_epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Startup composition rejection. Every variant fails before memory I/O.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompositionError {
    /// The frozen cohort itself is incomplete or ambiguous.
    CohortInvalid,
    /// No adapter identity was declared for a role.
    MissingRole(Role),
    /// A role was declared more than once.
    DuplicateRole(Role),
    /// A declared identity differs from the admitted identity.
    UnadmittedIdentity(Role),
    /// Declared ceilings differ from the frozen ceilings.
    CeilingsMismatch,
    /// The declared authority epoch is not the frozen epoch.
    AuthorityEpochMismatch,
}

/// An admitted composition. Only [`compose`] constructs it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Composition {
    bindings: alloc::vec::Vec<Binding>,
    ceilings: Ceilings,
    authority_epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

impl Composition {
    /// Return the admitted identity for one role.
    #[must_use]
    pub fn identity(
        &self,
        role: Role,
    ) -> Option<neural_stream_memory_ir_contracts_core::ContentIdentity> {
        find(&self.bindings, role).map(|binding| binding.identity)
    }

    /// Return the admitted bindings in canonical role order.
    #[must_use]
    pub fn bindings(&self) -> &[Binding] {
        &self.bindings
    }

    /// Return the frozen effect ceilings.
    #[must_use]
    pub const fn ceilings(&self) -> Ceilings {
        self.ceilings
    }

    /// Return the admitted authority epoch.
    #[must_use]
    pub const fn authority_epoch(&self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.authority_epoch
    }
}

// r[impl memory_pilot.composition]
/// Admit a declared adapter selection against the frozen cohort.
///
/// # Errors
///
/// Returns the first missing, duplicate, unadmitted, ceiling, or authority
/// mismatch in canonical role order.
pub fn compose(
    frozen: &FrozenCohort,
    declared: &Declaration,
) -> Result<Composition, CompositionError> {
    if !is_complete(&frozen.bindings) || super::is_unbound(frozen.authority_epoch) {
        return Err(CompositionError::CohortInvalid);
    }
    let mut bindings = alloc::vec::Vec::with_capacity(ROLES.len());
    for role in ROLES {
        let admitted = find(&frozen.bindings, role).ok_or(CompositionError::CohortInvalid)?;
        let mut offered = declared
            .bindings
            .iter()
            .filter(|binding| binding.role == role);
        let first = offered.next().ok_or(CompositionError::MissingRole(role))?;
        if offered.next().is_some() {
            return Err(CompositionError::DuplicateRole(role));
        }
        if first.identity != admitted.identity {
            return Err(CompositionError::UnadmittedIdentity(role));
        }
        bindings.push(*admitted);
    }
    if declared.ceilings != frozen.ceilings {
        return Err(CompositionError::CeilingsMismatch);
    }
    if declared.authority_epoch != frozen.authority_epoch {
        return Err(CompositionError::AuthorityEpochMismatch);
    }
    debug_assert_eq!(bindings.len(), ROLES.len());
    debug_assert!(is_complete(&bindings));
    Ok(Composition {
        bindings,
        ceilings: frozen.ceilings,
        authority_epoch: frozen.authority_epoch,
    })
}

pub(super) fn find(bindings: &[Binding], role: Role) -> Option<&Binding> {
    bindings.iter().find(|binding| binding.role == role)
}

pub(super) fn is_complete(bindings: &[Binding]) -> bool {
    bindings.len() == ROLES.len()
        && ROLES.iter().all(|role| {
            bindings
                .iter()
                .filter(|binding| binding.role == *role && !super::is_unbound(binding.identity))
                .count()
                == 1
        })
}
