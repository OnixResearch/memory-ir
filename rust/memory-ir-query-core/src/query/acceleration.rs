/// Optional acceleration source.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// Secondary repository index.
    Index,
    /// Snapshot-bound result cache.
    Cache,
}

/// Reason an accelerated result cannot replace the authoritative scan.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fallback {
    /// Accelerator binding is stale or for another query, or names an absent
    /// identity.
    BindingMismatch,
    /// Accelerator output is missing, partial, reordered, or otherwise different.
    ResultMismatch,
}

/// Accelerated page after the same core filter and ordering policy ran.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Candidate {
    /// Index or cache source.
    pub kind: Kind,
    /// Exact adapter identity supplied by the shell.
    pub adapter_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Epoch and query binding supplied by the adapter.
    pub binding: super::model::Binding,
    /// Page selected from accelerator records.
    pub page: super::model::Page,
}

/// Deterministic decision after bounded base-versus-accelerator comparison.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Decision {
    /// The accelerated page matches the authoritative page exactly.
    UseCandidate(Kind),
    /// Return the authoritative page and report why acceleration was denied.
    UseAuthoritative(Fallback),
}

/// Compare one candidate page with an authoritative bounded scan.
///
/// An unidentified adapter, a binding other than the authoritative page's,
/// or an authoritative page bound to an absent epoch, policy, filters,
/// ordering, or prior-boundary identity is a [`Fallback::BindingMismatch`];
/// any other difference in the page is a [`Fallback::ResultMismatch`].
#[must_use]
pub fn compare(base: &super::model::Page, candidate: &Candidate) -> Decision {
    let is_adapter_identified = !super::planning::is_zero(candidate.adapter_identity);
    let is_base_bound = !super::planning::has_absent_identity(&base.binding);
    let is_binding_exact =
        candidate.binding == base.binding && candidate.page.binding == base.binding;
    if !is_adapter_identified || !is_base_bound || !is_binding_exact {
        return Decision::UseAuthoritative(Fallback::BindingMismatch);
    }
    let is_result_exact = candidate.page.records == base.records
        && candidate.page.exclusions == base.exclusions
        && candidate.page.eligible_items == base.eligible_items
        && candidate.page.truncated == base.truncated
        && candidate.page.complete == base.complete
        && candidate.page.continuation == base.continuation;
    if !is_result_exact {
        return Decision::UseAuthoritative(Fallback::ResultMismatch);
    }
    debug_assert_eq!(candidate.page.records, base.records);
    debug_assert_eq!(candidate.page.continuation, base.continuation);
    Decision::UseCandidate(candidate.kind)
}
