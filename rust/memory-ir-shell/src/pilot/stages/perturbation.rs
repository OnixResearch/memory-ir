//! Perturbations a control run injects into the integrated path.

/// Perturbation injected into one run; `None` is the positive path.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Control {
    /// Positive path.
    None,
    /// Envelope with an unsupported schema.
    MalformedEvidence,
    /// Evidence without persistence authority.
    UnauthorizedEvidence,
    /// Model source claiming the executor role.
    ForgedSourceRole,
    /// Model note offered as patch evidence.
    ModelSelfPromotion,
    /// Two claims with equal support.
    UnresolvedConflict,
    /// A resolution whose support was retracted before commit.
    ReopenedConflict,
    /// Commit against a stale repository parent.
    StaleParent,
    /// Query against the pre-commit snapshot.
    StaleQuery,
    /// Image planning under a stale policy identity.
    StalePolicy,
    /// Runtime coordination fenced to the pre-commit epoch.
    StaleCoordinator,
    /// Skill word with an undeclared network effect.
    PoisonedSkill,
    /// Adapter inference after its authority expired.
    UnauthorizedInference,
    /// Disablement offered only as a remediation plan.
    DisablementPlanOnly,
    /// Rollback without rollback authority.
    RollbackUnauthorized,
    /// Adapter rebuild without current trainer authority.
    RebuildUnauthorized,
    /// Query stage bound to a fabricated predecessor receipt.
    ForgedReceipt,
    /// Image stage bound to a carried query result.
    CarriedResult,
}
