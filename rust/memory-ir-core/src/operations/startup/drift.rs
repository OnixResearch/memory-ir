//! Exact identity checks when a running service asks to join traffic.

/// One identity component a service binds.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Component {
    /// Built binary.
    Binary,
    /// Reviewed configuration.
    Configuration,
    /// Reviewed policy.
    Policy,
    /// Payload schema.
    Schema,
    /// Wire protocol.
    Protocol,
    /// Bound repository.
    Repository,
    /// Model or evaluator weights.
    Model,
    /// Adapter contract.
    Adapter,
}

/// Every component, in the order traffic admission compares them.
pub const COMPONENTS: [Component; 8] = [
    Component::Binary,
    Component::Configuration,
    Component::Policy,
    Component::Schema,
    Component::Protocol,
    Component::Repository,
    Component::Model,
    Component::Adapter,
];

impl super::topology::Identities {
    /// Return the identity bound for one component.
    #[must_use]
    pub const fn component(
        &self,
        component: Component,
    ) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        if matches!(component, Component::Binary) {
            self.binary
        } else if matches!(component, Component::Configuration) {
            self.configuration
        } else if matches!(component, Component::Policy) {
            self.policy
        } else if matches!(component, Component::Schema) {
            self.schema
        } else if matches!(component, Component::Protocol) {
            self.protocol
        } else if matches!(component, Component::Repository) {
            self.repository
        } else if matches!(component, Component::Model) {
            self.model
        } else {
            self.adapter
        }
    }
}

/// Identities a running service reports when it asks to join traffic.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Join {
    /// Joining service.
    pub service: super::topology::Service,
    /// Identities the running instance observed about itself.
    pub observed: super::topology::Identities,
    /// Host the instance runs on.
    pub host: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Traffic-admission rejection after identity drift.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mismatch {
    /// The service is not in the admitted deployment.
    UnknownService(super::topology::Service),
    /// One identity component differs from the admitted binding.
    Changed(Component),
    /// The instance runs outside its reviewed host placement.
    Misplaced,
}

// r[impl memory_operations.identity]
/// Admit a joining service only when every bound identity is exact.
///
/// Any drift is incompatible: the deployment has no ambient compatibility
/// window, so an older payload schema or a stale policy fails closed.
///
/// # Errors
///
/// Returns the unknown service, the first changed component in
/// [`COMPONENTS`] order, or a misplaced host.
pub fn admit_traffic(
    deployment: &super::topology::Deployment,
    join: &Join,
) -> Result<super::topology::Service, Mismatch> {
    let admitted = deployment
        .binding(join.service)
        .ok_or(Mismatch::UnknownService(join.service))?;
    let components = COMPONENTS;
    debug_assert_eq!(components.len(), 8);
    let changed = components.iter().find(|component| {
        admitted.identities.component(**component) != join.observed.component(**component)
    });
    if let Some(component) = changed {
        return Err(Mismatch::Changed(*component));
    }
    if admitted.host != join.host {
        return Err(Mismatch::Misplaced);
    }
    Ok(join.service)
}
