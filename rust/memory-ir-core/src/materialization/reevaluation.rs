/// Observed re-evaluation of a derivative whose read-at-inference sources changed.
///
/// Every field is an external fact. Binding them here proves neither that the
/// evaluation ran nor that its report says what `relation` states.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReevaluationReceipt {
    /// Exact evaluation report; its identity does not imply that it passed.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Manifest of the re-evaluated derivative.
    pub manifest: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact sources that both compared arms read, one per manifest source.
    pub sources: alloc::vec::Vec<super::SourceDependency>,
    /// Arm the derivative was compared with, on the same sources and rows.
    pub baseline: super::FallbackKind,
    /// Exact baseline implementation and configuration.
    pub baseline_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Observed quality of the derivative relative to that baseline.
    pub relation: BaselineRelation,
}

/// Observed quality of a derivative against its baseline on the same rows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BaselineRelation {
    /// No declared metric regressed against the baseline.
    AtLeastAsGood,
    /// At least one declared metric regressed against the baseline.
    Worse,
}

/// Why a receipt does not lift a re-evaluation block.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReevaluationRefusal {
    /// A required receipt identity is the all-zero absent sentinel.
    MissingIdentity(&'static str),
    /// The receipt covers another manifest.
    ManifestMismatch,
    /// The receipt did not read exactly the plan's current sources.
    SourceMismatch,
    /// The derivative was not compared with explicit memory.
    BaselineMismatch,
    /// The derivative did worse than explicit memory.
    Regression,
}

/// Lift a `ReevaluateOnly` block for a receipt bound to the plan's current sources.
///
/// The receipt must cover this manifest, read exactly the plan's sources at their
/// current content, and show no regression against explicit memory on those same
/// sources. Acceptance grants no routing: lifecycle evidence and authority are
/// still required.
// r[impl parametric_memory.invalidation]
pub fn admit_reevaluation(
    plan: &super::ReevaluationPlan,
    receipt: &ReevaluationReceipt,
) -> Result<(), ReevaluationRefusal> {
    let identities = [
        (receipt.identity, "receipt"),
        (receipt.baseline_identity, "receipt.baseline"),
    ];
    for (identity, field) in identities {
        if identity.digest_bytes() == [0; 32] {
            return Err(ReevaluationRefusal::MissingIdentity(field));
        }
    }
    if receipt.manifest != plan.manifest() {
        return Err(ReevaluationRefusal::ManifestMismatch);
    }
    if !same_sources(&receipt.sources, plan.sources()) {
        return Err(ReevaluationRefusal::SourceMismatch);
    }
    if receipt.baseline != super::FallbackKind::ExplicitMemory {
        return Err(ReevaluationRefusal::BaselineMismatch);
    }
    if receipt.relation != BaselineRelation::AtLeastAsGood {
        return Err(ReevaluationRefusal::Regression);
    }
    debug_assert_eq!(receipt.sources.len(), plan.sources().len());
    Ok(())
}

/// Compare as sets: `current` is ordered by artifact and has unique artifacts.
fn same_sources(receipt: &[super::SourceDependency], current: &[super::SourceDependency]) -> bool {
    if receipt.len() != current.len() {
        return false;
    }
    let mut ordered: alloc::vec::Vec<&super::SourceDependency> = receipt.iter().collect();
    ordered.sort_by(|left, right| left.artifact.cmp(&right.artifact));
    ordered
        .into_iter()
        .zip(current)
        .all(|(left, right)| left == right)
}
