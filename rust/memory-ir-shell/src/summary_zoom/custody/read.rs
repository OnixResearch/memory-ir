//! Real source/canonical-content readback through the ordinary lineage ports.
//! The original repository remains authoritative for query, graph, admissions
//! and accepted receipts; this private store supplies only verified bytes.

/// Independent storage permission observation at each source/content read.
pub trait CurrentReadAuthority {
    /// Consult the current clock and reviewed storage policy, not a cached token.
    fn observe_read(
        &mut self,
    ) -> Result<
        neural_stream_memory_ir_core::summary_zoom::storage::Authority,
        super::super::lineage::Error,
    >;
}

impl super::Placement {
    pub(super) fn can_audit(
        &self,
        current: neural_stream_memory_ir_core::summary_zoom::storage::Authority,
        grants: &[neural_stream_memory_ir_core::summary_zoom::storage::AuditGrant],
    ) -> Option<()> {
        let (source_grants, derived_grants) = grants.split_at_checked(self.sources.len())?;
        let is_audit_allowed = current.policy_identity == self.authority.policy_identity
            && neural_stream_memory_ir_core::summary_zoom::storage::audit_allowed(
                &self.sources,
                source_grants,
                current,
            )
            && neural_stream_memory_ir_core::summary_zoom::storage::audit_allowed(
                &self.derived,
                derived_grants,
                current,
            );
        is_audit_allowed.then_some(())
    }
}

/// Bridge private byte custody into authoritative epoch-bound lineage inspection.
/// A fresh authorized query, graph, admission and repository receipt still pass
/// to the original host; the host's content observation provides metadata only.
pub struct GovernedRead<'a, Host, Authority> {
    store: &'a super::GovernedStore,
    host: &'a mut Host,
    authority: &'a mut Authority,
    placement: &'a super::Placement,
    source: Vec<u8>,
    content: Vec<u8>,
    manifest: Vec<u8>,
}

impl<'a, Host, Authority> GovernedRead<'a, Host, Authority> {
    /// Compose existing authoritative metadata ports with reopened private files.
    pub fn new(
        store: &'a super::GovernedStore,
        host: &'a mut Host,
        authority: &'a mut Authority,
        placement: &'a super::Placement,
    ) -> Self {
        Self {
            store,
            host,
            authority,
            placement,
            source: Vec::new(),
            content: Vec::new(),
            manifest: Vec::new(),
        }
    }
}

impl<Host: crate::query::RepositoryPort, Authority> crate::query::RepositoryPort
    for GovernedRead<'_, Host, Authority>
{
    fn authoritative_scan(
        &mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
    ) -> Result<crate::query::ScanObservation, crate::query::OperationFailure> {
        self.host.authoritative_scan(plan)
    }

    fn accelerated_scan(
        &mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
        kind: neural_stream_memory_ir_query_core::query::Kind,
    ) -> Result<Option<crate::query::ScanObservation>, crate::query::OperationFailure> {
        self.host.accelerated_scan(plan, kind)
    }
}

impl<Host: crate::query::ReceiptPort, Authority> crate::query::ReceiptPort
    for GovernedRead<'_, Host, Authority>
{
    fn record(
        &mut self,
        receipt: &crate::query::Receipt,
    ) -> Result<(), crate::query::OperationFailure> {
        self.host.record(receipt)
    }
}

impl<Host: super::super::admission::AdmissionPort, Authority> super::super::admission::AdmissionPort
    for GovernedRead<'_, Host, Authority>
{
    fn epoch_record_time(
        &mut self,
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    ) -> Result<i64, super::super::lineage::Error> {
        self.host.epoch_record_time(epoch)
    }

    fn policy_identity(
        &mut self,
        target: super::super::admission::Target<'_>,
        snapshot: super::super::admission::Snapshot,
        principal: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, super::super::lineage::Error>
    {
        self.host.policy_identity(target, snapshot, principal)
    }

    fn observe(
        &mut self,
        target: super::super::admission::Target<'_>,
        snapshot: super::super::admission::Snapshot,
        principal: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<
        neural_stream_memory_ir_core::summary_zoom::admission::Facts,
        super::super::lineage::Error,
    > {
        let observed = self.host.observe(target, snapshot, principal)?;
        Ok(observed)
    }

    fn record_audit(
        &mut self,
        decision: &neural_stream_memory_ir_core::summary_zoom::admission::Decision,
    ) -> Result<(), super::super::lineage::Error> {
        self.host.record_audit(decision)
    }
}

impl<Host: super::super::invalidation::GraphPort, Authority> super::super::invalidation::GraphPort
    for GovernedRead<'_, Host, Authority>
{
    fn read_graph(
        &mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
    ) -> Result<
        neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot,
        super::super::lineage::Error,
    > {
        let graph = self.host.read_graph(plan)?;
        Ok(graph)
    }
}

impl<Host: super::super::zoom::AuditPort, Authority> super::super::zoom::AuditPort
    for GovernedRead<'_, Host, Authority>
{
    fn record_zoom(
        &mut self,
        audit: &super::super::zoom::Audit<'_>,
    ) -> Result<(), super::super::lineage::Error> {
        self.host.record_zoom(audit)
    }
}

impl<Host: super::super::invalidation::GraphPort, Authority: CurrentReadAuthority>
    super::super::SourcePort for GovernedRead<'_, Host, Authority>
{
    fn read_source<'b>(
        &'b mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
        record: &neural_stream_memory_ir_query_core::query::Record,
        max_bytes: u32,
    ) -> Result<super::super::SourceObservation<'b>, super::super::lineage::Error> {
        let current = self.authority.observe_read()?;
        let bytes = self
            .store
            .read_with_current(
                super::ReadTarget {
                    kind: super::Kind::Source,
                    artifact: &record.artifact_id,
                    epoch: plan.epoch.content_identity(),
                    content: record.content_identity,
                },
                self.placement,
                current,
            )
            .map_err(|_| super::super::lineage::Error::Unavailable)?;
        let bound =
            usize::try_from(max_bytes).map_err(|_| super::super::lineage::Error::Unavailable)?;
        if bytes.len() > bound {
            return Err(super::super::lineage::Error::Unavailable);
        }
        self.source = bytes;
        Ok(super::super::SourceObservation {
            epoch: plan.epoch,
            content_identity: record.content_identity,
            bytes: &self.source,
        })
    }
}

impl<Host: super::super::ContentPort, Authority: CurrentReadAuthority> super::super::ContentPort
    for GovernedRead<'_, Host, Authority>
{
    fn read_content<'b>(
        &'b mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
        record: &neural_stream_memory_ir_query_core::query::Record,
    ) -> Result<super::super::ContentObservation<'b>, super::super::lineage::Error> {
        let current = self.authority.observe_read()?;
        // The host is still authoritative for original commit epoch and actual
        // Published receipt references. Its returned byte slices are not used.
        let observed = self.host.read_content(plan, record)?;
        let epoch = observed.epoch.content_identity();
        for (kind, bytes) in [
            (
                super::Kind::AdmissionReceipt,
                super::writer::receipt_bytes(observed.admission),
            ),
            (
                super::Kind::RepositoryReceipt,
                super::writer::receipt_bytes(observed.repository),
            ),
        ] {
            let bytes = bytes.map_err(|_| super::super::lineage::Error::Unavailable)?;
            let saved = self
                .store
                .read_with_current(
                    super::ReadTarget {
                        kind,
                        artifact: &record.artifact_id,
                        epoch,
                        content: super::disk::digest(&bytes),
                    },
                    self.placement,
                    current,
                )
                .map_err(|_| super::super::lineage::Error::Unavailable)?;
            if saved != bytes {
                return Err(super::super::lineage::Error::Unavailable);
            }
        }
        self.content = self
            .store
            .read_with_current(
                super::ReadTarget {
                    kind: super::Kind::Candidate,
                    artifact: &record.artifact_id,
                    epoch,
                    content: record.content_identity,
                },
                self.placement,
                current,
            )
            .map_err(|_| super::super::lineage::Error::Unavailable)?;
        self.manifest = self
            .store
            .read_with_current(
                super::ReadTarget {
                    kind: super::Kind::Manifest,
                    artifact: &record.artifact_id,
                    epoch,
                    content: observed.manifest_identity,
                },
                self.placement,
                current,
            )
            .map_err(|_| super::super::lineage::Error::Unavailable)?;
        Ok(super::super::ContentObservation {
            epoch: observed.epoch,
            artifact_id: observed.artifact_id,
            content_identity: observed.content_identity,
            content: &self.content,
            manifest_identity: observed.manifest_identity,
            manifest: &self.manifest,
            role: observed.role,
            source_role: observed.source_role,
            admission_identity: observed.admission_identity,
            admission: observed.admission,
            repository: observed.repository,
        })
    }
}
