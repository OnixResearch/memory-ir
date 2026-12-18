//! Required conformance-control roster for the deployment gate.

/// One required operations conformance control.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Control {
    /// A service or request bound to a superseded policy.
    StalePolicy,
    /// Revocation facts older than policy permits.
    StaleRevocation,
    /// No revocation facts at all.
    UnknownRevocation,
    /// The external custodian reports the signing key lost.
    KeyLoss,
    /// A service joins with drifted identities.
    IdentityDrift,
    /// A canary improves throughput but fails a protected gate.
    CanaryRegression,
    /// A record carries credential material.
    SecretLog,
    /// An operator without the capability requests an action.
    UnauthorizedOperator,
    /// Writer fencing is not observed.
    FailedFencing,
    /// A restore does not complete.
    FailedRestore,
    /// A rollback switch is interrupted.
    RollbackInterruption,
}

/// Every control the deployment gate requires.
pub const CONTROLS: [Control; 11] = [
    Control::StalePolicy,
    Control::StaleRevocation,
    Control::UnknownRevocation,
    Control::KeyLoss,
    Control::IdentityDrift,
    Control::CanaryRegression,
    Control::SecretLog,
    Control::UnauthorizedOperator,
    Control::FailedFencing,
    Control::FailedRestore,
    Control::RollbackInterruption,
];

// r[impl memory_operations.tests]
/// Require every control to have been exercised and to have passed.
///
/// # Errors
///
/// Returns the first required control, in [`CONTROLS`] order, that is absent
/// from `passed`. A suite missing any control stays incomplete.
pub fn require_controls(passed: &[Control]) -> Result<(), Control> {
    let required = CONTROLS;
    debug_assert_eq!(required.len(), 11);
    match required.iter().find(|control| !passed.contains(control)) {
        Some(missing) => Err(*missing),
        None => Ok(()),
    }
}
