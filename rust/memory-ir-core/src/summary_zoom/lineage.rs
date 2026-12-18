//! Pure validation of immutable raw-span candidate lineage.

/// One exact half-open span in an immutable source.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawLeaf {
    /// Distinct identity of this child span.
    pub child: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Immutable full source content identity.
    pub source: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Inclusive byte offset.
    pub start_bytes: u64,
    /// Exclusive byte offset.
    pub end_bytes: u64,
    /// Source chronology key.
    pub chronology: i64,
}

/// Complete transformation lineage; never an assertion of verified truth.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Candidate {
    /// Exact immutable repository epoch containing every bound source.
    pub epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    /// Identity of exact canonical candidate bytes.
    pub content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Identity of exact canonical ordered manifest bytes.
    pub manifest: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Children in admitted source order.
    pub children: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// All underlying immutable source spans in child order.
    pub leaves: alloc::vec::Vec<RawLeaf>,
    /// Inclusive earliest source chronology.
    pub from: i64,
    /// Inclusive latest source chronology.
    pub until: i64,
    /// Compiler version identity.
    pub compiler_version: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Compiler configuration identity.
    pub compiler_config: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reviewed policy identity.
    pub policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current admission authority decision.
    pub authority: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Test references.
    pub tests: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Explicit known information loss.
    pub known_loss: alloc::string::String,
    /// Explicit remaining uncertainty, not promoted to truth.
    pub uncertainty: alloc::string::String,
    /// Optional recorded generation evidence; absent for earlier lineage-only candidates.
    pub generation: Option<super::generation::Record>,
}

/// Model output is only a derived candidate; other labels fail before effects.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProposedRole {
    /// Untrusted model-derived CandidateClaim.
    DerivedCandidate,
    /// Invalid attempt to label model output as direct observation.
    Observation,
    /// Invalid attempt to label model output as verified.
    VerifiedClaim,
}

/// Deterministic lineage rejection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    /// Model output cannot establish original observation or verification.
    FalseRole,
    /// Child membership, order, or identity differs from admitted sources, or
    /// the page is not in canonical query order with each artifact listed once,
    /// or its binding names an absent identity, or its counts, prior boundary
    /// or exclusions are inconsistent.
    Children,
    /// Span or immutable source does not correspond to the authorized page.
    Source,
    /// Chronology coverage differs from exactly these leaves.
    Coverage,
    /// Required derivation binding is missing, or recorded generation evidence
    /// names source artifacts other than the checked records, in their order.
    MissingBinding,
}

/// Reviewed policy and current admission authority for a selected child slice.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SubsetAuthority {
    /// Reviewed policy identity required in the derived candidate.
    pub policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current admission authority identity required in the derived candidate.
    pub authority: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Validate exact ordered source metadata before any read or protected effect.
/// The page must be ordered as `query::scan` emits it: rows strictly ascending
/// by content identity, then artifact ID, each artifact listed once. Its binding
/// must name no absent epoch, policy, filters or ordering identity, and a prior
/// boundary, if any, both a present content identity and an artifact ID. Its
/// eligible items must equal its records, every record must follow that
/// boundary, and each exclusion must name, once, an artifact the page does not
/// return.
pub fn validate(
    candidate: &Candidate,
    role: ProposedRole,
    page: &neural_stream_memory_ir_query_core::query::Page,
    policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    authority: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<(), Failure> {
    if role != ProposedRole::DerivedCandidate {
        return Err(Failure::FalseRole);
    }
    validate_structure(candidate)?;
    let is_incomplete =
        candidate.children.is_empty() || candidate.leaves.len() != page.records.len();
    let is_page_partial = !page.complete || page.truncated;
    if is_incomplete || is_page_partial || !is_canonical(page) {
        return Err(Failure::Children);
    }
    if candidate.epoch != page.binding.epoch
        || candidate.policy != policy
        || candidate.authority != authority
        || !is_roster_bound(candidate, &page.records)
    {
        return Err(Failure::MissingBinding);
    }
    for (leaf, record) in candidate.leaves.iter().zip(&page.records) {
        if leaf.source != record.content_identity || record.valid_time.from != Some(leaf.chronology)
        {
            return Err(Failure::Source);
        }
    }
    debug_assert_eq!(candidate.leaves.len(), page.records.len());
    debug_assert!(page.complete);
    Ok(())
}

/// Check the page is as `query::scan` emits it: rows strictly ascending by
/// content identity, then artifact ID, each artifact listed once, with the
/// present binding identities and consistent counts, prior boundary and
/// exclusions `complete` also requires.
fn is_canonical(page: &neural_stream_memory_ir_query_core::query::Page) -> bool {
    let is_ordered = page.records.windows(2).all(|pair| {
        (pair[0].content_identity, &pair[0].artifact_id)
            < (pair[1].content_identity, &pair[1].artifact_id)
    });
    let mut artifacts = alloc::collections::BTreeSet::new();
    is_ordered
        && page
            .records
            .iter()
            .all(|record| artifacts.insert(&record.artifact_id))
        && super::planning::is_page_consistent(page)
}

/// Check recorded generation evidence names exactly these records' artifacts,
/// in order. Legacy lineage-only and length-prefixed records carry none.
fn is_roster_bound(
    candidate: &Candidate,
    records: &[neural_stream_memory_ir_query_core::query::Record],
) -> bool {
    candidate.generation.as_ref().is_none_or(|generation| {
        generation.raw_artifacts.is_empty()
            || generation
                .raw_artifacts
                .iter()
                .map(alloc::string::String::as_str)
                .eq(records.iter().map(|record| record.artifact_id.as_str()))
    })
}

/// Check distinct selected records occur in authoritative page order.
fn has_ordered_membership(
    page: &neural_stream_memory_ir_query_core::query::Page,
    selected: &[neural_stream_memory_ir_query_core::query::Record],
) -> bool {
    if selected.iter().enumerate().any(|(index, record)| {
        selected[..index]
            .iter()
            .any(|prior| prior.artifact_id == record.artifact_id)
    }) {
        return false;
    }
    let mut expected = selected.iter();
    for record in &page.records {
        let is_selected = selected
            .iter()
            .any(|item| item.artifact_id == record.artifact_id);
        if is_selected && expected.next() != Some(record) {
            return false;
        }
    }
    expected.next().is_none()
}

/// A child candidate's complete interval selected by identity from an
/// unchanged complete authoritative parent-source page. This is NOT a new
/// query Page, an inferred continuation, or permission to skip withheld
/// sources. Time/family exclusions outside the requested source slice are
/// expected from a complete cross-family epoch scan. The whole page, selected
/// or not, must be in the canonical order, with the present binding identities
/// and consistent counts, prior boundary and exclusions, that `validate`
/// requires.
pub fn validate_subset(
    candidate: &Candidate,
    role: ProposedRole,
    page: &neural_stream_memory_ir_query_core::query::Page,
    selected: &[neural_stream_memory_ir_query_core::query::Record],
    bound: SubsetAuthority,
) -> Result<(), Failure> {
    if role != ProposedRole::DerivedCandidate {
        return Err(Failure::FalseRole);
    }
    validate_structure(candidate)?;
    if selected.is_empty() || selected.len() != candidate.leaves.len() {
        return Err(Failure::Children);
    }
    if !page.complete || page.truncated || !is_canonical(page) {
        return Err(Failure::Children);
    }
    if page.exclusions.iter().any(|exclusion| {
        !matches!(
            exclusion.reason,
            neural_stream_memory_ir_query_core::query::ExclusionReason::Family
                | neural_stream_memory_ir_query_core::query::ExclusionReason::Time
        )
    }) {
        return Err(Failure::Children);
    }
    if candidate.epoch != page.binding.epoch {
        return Err(Failure::Children);
    }
    if candidate.policy != bound.policy || candidate.authority != bound.authority {
        return Err(Failure::Children);
    }
    debug_assert_eq!(selected.len(), candidate.leaves.len());
    debug_assert!(selected.len() <= 64);
    if !has_ordered_membership(page, selected) {
        return Err(Failure::Children);
    }
    if !is_roster_bound(candidate, selected) {
        return Err(Failure::MissingBinding);
    }
    if candidate.leaves.iter().zip(selected).any(|(leaf, record)| {
        leaf.source != record.content_identity || record.valid_time.from != Some(leaf.chronology)
    }) {
        return Err(Failure::Source);
    }
    Ok(())
}

/// Validate all identity, ordering, coverage, loss and uncertainty facts even
/// when only stored canonical bytes (not the original source page) are read.
pub fn validate_structure(candidate: &Candidate) -> Result<(), Failure> {
    let is_missing = [
        candidate.content,
        candidate.manifest,
        candidate.compiler_version,
        candidate.compiler_config,
        candidate.policy,
        candidate.authority,
    ]
    .iter()
    .any(|identity| identity.digest_bytes() == [0; 32]);
    let is_epoch_missing = candidate.epoch.content_identity().digest_bytes() == [0; 32];
    let is_leaf_bounds_invalid = candidate.leaves.is_empty() || candidate.leaves.len() > 64;
    let is_test_bounds_invalid = candidate.tests.is_empty() || candidate.tests.len() > 64;
    let has_bad_test = candidate
        .tests
        .iter()
        .any(|id| id.digest_bytes() == [0; 32]);
    let has_bad_loss = candidate.known_loss.trim().is_empty() || candidate.known_loss.len() > 4_096;
    let has_bad_uncertainty =
        candidate.uncertainty.trim().is_empty() || candidate.uncertainty.len() > 4_096;
    if is_missing || is_epoch_missing || is_leaf_bounds_invalid {
        return Err(Failure::MissingBinding);
    }
    if is_test_bounds_invalid || has_bad_test {
        return Err(Failure::MissingBinding);
    }
    if has_bad_loss || has_bad_uncertainty {
        return Err(Failure::MissingBinding);
    }
    if candidate.children.len() != candidate.leaves.len() {
        return Err(Failure::Children);
    }
    for (index, leaf) in candidate.leaves.iter().enumerate() {
        if candidate.children[index] != leaf.child
            || leaf.child.digest_bytes() == [0; 32]
            || candidate.children[..index].contains(&leaf.child)
        {
            return Err(Failure::Children);
        }
        if leaf.source.digest_bytes() == [0; 32] || leaf.start_bytes >= leaf.end_bytes {
            return Err(Failure::Source);
        }
    }
    if candidate.tests.windows(2).any(|pair| pair[0] >= pair[1]) {
        return Err(Failure::MissingBinding);
    }
    if let Some(record) = &candidate.generation {
        super::generation::validate(candidate, record).map_err(|_| Failure::MissingBinding)?;
    }
    let from = candidate.leaves.iter().map(|leaf| leaf.chronology).min();
    let until = candidate.leaves.iter().map(|leaf| leaf.chronology).max();
    if from != Some(candidate.from) || until != Some(candidate.until) {
        return Err(Failure::Coverage);
    }
    debug_assert_eq!(candidate.children.len(), candidate.leaves.len());
    debug_assert!(!candidate.known_loss.is_empty());
    Ok(())
}
