/// Checked observation and read context, not an executable host capability.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Inspection {
    pub(super) witness: super::Witness,
    pub(super) authority: super::Authority,
    pub(super) observation: super::Observation,
}

impl Inspection {
    /// Exact scope for one bounded content observation.
    #[must_use]
    pub const fn scope(&self) -> super::Scope {
        self.witness.scope
    }
    /// Native status and product references, not accepted product bytes.
    #[must_use]
    pub const fn observation(&self) -> &super::Observation {
        &self.observation
    }
    /// Exact resource ceilings from the request and execution witness.
    #[must_use]
    pub const fn limits(&self) -> super::super::training::Limits {
        self.witness.limits
    }
    /// Read authority to recheck atomically in the host.
    #[must_use]
    pub const fn authority(&self) -> super::Authority {
        self.authority
    }
}

/// Accepted opaque contents. There is deliberately no lifecycle status setter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Evidence {
    /// Complete inspected native observation, including cache/failure truth.
    pub(super) inspection: Inspection,
    /// Byte counts and digests observed by the shell.
    pub(super) products: [super::MeasuredProduct; 2],
}

impl Evidence {
    /// Inspect native provenance without authorizing model use.
    #[must_use]
    pub const fn inspection(&self) -> &Inspection {
        &self.inspection
    }
    /// Opaque bytes are not interpreted tensors or VerifiedClaims.
    #[must_use]
    pub const fn products(&self) -> &[super::MeasuredProduct; 2] {
        &self.products
    }
}

/// Admit a native observation only against independently authenticated facts.
// r[impl parametric_memory.reuse]
pub fn inspect(
    plan: &super::super::training::Plan,
    scope: super::Scope,
    context: super::Context,
    observation: super::Observation,
) -> Result<Inspection, super::Error> {
    let witness = super::check_context(plan, scope, context)?;
    check_native(scope, &observation)?;
    if witness.observation != observation.identity {
        return Err(super::Error::ObservationMismatch);
    }
    Ok(Inspection {
        witness,
        authority: context.authority,
        observation,
    })
}

fn check_native(scope: super::Scope, value: &super::Observation) -> Result<(), super::Error> {
    if value.invocation != scope.invocation || value.builder != scope.builder {
        return Err(super::Error::ObservationMismatch);
    }
    if value.worker != scope.worker || value.store != scope.store {
        return Err(super::Error::ObservationMismatch);
    }
    if !super::model::present(value.identity) || value.products.len() > 2 {
        return Err(super::Error::ObservationMismatch);
    }
    match (value.outcome, value.receipt) {
        (super::Outcome::Unknown, None) => {}
        (super::Outcome::Unknown, Some(_)) | (_, None) => {
            return Err(super::Error::ObservationMismatch)
        }
        (_, Some(receipt)) if !super::model::present(receipt) => {
            return Err(super::Error::ObservationMismatch)
        }
        (_, Some(_)) => {}
    }
    match value.cache {
        super::Cache::Local(source) | super::Cache::Substitution(source) => {
            if !super::model::present(source) {
                return Err(super::Error::ObservationMismatch);
            }
        }
        _ if value.cache == super::Cache::None => {}
        _ => return Err(super::Error::ObservationMismatch),
    }
    check_products(scope, value.outcome, &value.products)?;
    debug_assert_eq!(value.invocation, scope.invocation);
    debug_assert!(value.products.len() <= 2);
    Ok(())
}

/// Check advertised products for every outcome. Only a success must advertise
/// both roles; any outcome's products keep role order, the scope's store, and a
/// present artifact, so a failure record never retains an absent identity.
fn check_products(
    scope: super::Scope,
    outcome: super::Outcome,
    values: &[super::Product],
) -> Result<(), super::Error> {
    if outcome == super::Outcome::Success && values.len() != 2 {
        return Err(super::Error::ProductMismatch);
    }
    // Each product must take a strictly later role, so roles stay ordered and unique.
    let mut roles = [super::Role::Tensor, super::Role::Transcript].into_iter();
    for product in values {
        if !roles.any(|role| role == product.role)
            || product.store != scope.store
            || !super::model::present(product.artifact)
        {
            return Err(super::Error::ProductMismatch);
        }
    }
    debug_assert!(values.len() <= 2);
    debug_assert!(values.iter().all(|product| product.store == scope.store));
    Ok(())
}
