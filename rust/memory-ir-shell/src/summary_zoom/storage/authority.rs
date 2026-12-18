//! Fresh application-owned review at the exact public export effect boundary.

/// Exact bytes and opened destination for an independent effect-time review.
///
/// The implementation must resolve every `fixture` item against its actual
/// current review, rights, retention, purge and sensitivity authority, and
/// observe the trusted clock. Caller-provided facts are only a comparison
/// target, never proof that a review is still in force.
#[derive(Clone, Copy)]
pub struct ExportTarget<'a, 'f> {
    /// Opened destination directory capability, not an ambient worktree path.
    pub directory: &'a std::fs::File,
    /// Exact destination leaf.
    pub leaf: &'a str,
    /// Device identity of the destination directory.
    pub directory_device: u64,
    /// Inode identity of the destination directory.
    pub directory_inode: u64,
    /// Content digest of the complete prepared fixture.
    pub fixture_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact byte and review identities for every source and derivative.
    pub fixture: &'a super::Fixture<'f>,
}

/// Independent current observation bound to one prepared export target.
pub struct CurrentExportObservation {
    /// Observed destination directory device.
    pub directory_device: u64,
    /// Observed destination directory inode.
    pub directory_inode: u64,
    /// Observed destination leaf.
    pub leaf: String,
    /// Observed fixture identity.
    pub fixture_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Fresh reviewed permission and trusted clock, not a caller's snapshot.
    pub authority: neural_stream_memory_ir_core::summary_zoom::storage::Authority,
    /// Fresh reviewed rights, status, and retention for every source.
    pub sources: Vec<neural_stream_memory_ir_core::summary_zoom::storage::Item>,
    /// Fresh reviewed rights, status, and retention for the candidate.
    pub summary: neural_stream_memory_ir_core::summary_zoom::storage::Item,
    /// Fresh reviewed rights, status, and retention for its input manifest.
    pub manifest: neural_stream_memory_ir_core::summary_zoom::storage::Item,
}

/// Application-owned review and clock observation immediately before export.
///
/// An implementation must independently check the exact destination, fixture
/// digest and each content/review identity against its trusted current
/// authority; a cached request snapshot is not an implementation of this
/// contract. This port does not authenticate externally asserted legal rights.
pub trait CurrentExportAuthority {
    /// Reobserve permission and every byte-bearing review at the effect edge.
    fn observe(
        &mut self,
        target: ExportTarget<'_, '_>,
    ) -> Result<CurrentExportObservation, super::Error>;
}

pub(super) fn current_export(
    fixture: &super::Fixture<'_>,
    snapshot: neural_stream_memory_ir_core::summary_zoom::storage::Authority,
    target: &ExportTarget<'_, '_>,
    observation: CurrentExportObservation,
) -> Result<(), super::Error> {
    let is_exact_destination = observation.directory_device == target.directory_device
        && observation.directory_inode == target.directory_inode
        && observation.leaf == target.leaf
        && observation.fixture_identity == target.fixture_identity;
    if !is_exact_destination {
        return Err(super::Error::Denied);
    }
    let is_fresh_policy = observation.authority.decision_identity == snapshot.decision_identity
        && observation.authority.policy_identity == snapshot.policy_identity
        && observation.authority.observed_at >= snapshot.observed_at
        && observation.authority.current_time >= snapshot.current_time;
    if !is_fresh_policy {
        return Err(super::Error::Denied);
    }
    let is_exact_items = observation.sources.len() == fixture.sources.len()
        && observation
            .sources
            .iter()
            .zip(fixture.sources)
            .all(|(observed, supplied)| observed == &supplied.facts)
        && observation.summary == fixture.summary.facts
        && observation.manifest == fixture.manifest.facts;
    if !is_exact_items {
        return Err(super::Error::Denied);
    }
    if neural_stream_memory_ir_core::summary_zoom::storage::decide(
        observation.sources.iter(),
        [&observation.summary, &observation.manifest],
        observation.authority,
    ) != neural_stream_memory_ir_core::summary_zoom::storage::Decision::TrackApproved
    {
        return Err(super::Error::Denied);
    }
    debug_assert_eq!(observation.directory_device, target.directory_device);
    debug_assert_eq!(observation.fixture_identity, target.fixture_identity);
    Ok(())
}
