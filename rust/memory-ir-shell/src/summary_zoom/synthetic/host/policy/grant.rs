//! Source-use observation from explicit registered grants, not from model text.

impl super::Repository {
    fn observe_reserved(
        &self,
        target: crate::summary_zoom::admission::Target<'_>,
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    ) -> Result<
        neural_stream_memory_ir_core::summary_zoom::admission::Facts,
        crate::summary_zoom::lineage::Error,
    > {
        let unavailable = || crate::summary_zoom::lineage::Error::Unavailable;
        let rights = self.reserved.as_ref().ok_or_else(unavailable)?;
        if epoch != rights.parent_epoch {
            return Err(unavailable());
        }
        if target.artifact != &rights.artifact {
            return Err(unavailable());
        }
        if self.state.active_epoch.identity() != epoch {
            return Err(unavailable());
        }
        if self.view(epoch).is_none() {
            return Err(unavailable());
        }
        // A provisional target is not a byte claim; the reserved artifact's
        // independently supplied synthetic grant is content-agnostic.
        let mut facts = rights.prospective_recorded.clone();
        facts.content = target.content;
        Ok(facts)
    }

    fn observe_node(
        &self,
        target: crate::summary_zoom::admission::Target<'_>,
        snapshot: crate::summary_zoom::admission::Snapshot,
    ) -> Result<
        neural_stream_memory_ir_core::summary_zoom::admission::Facts,
        crate::summary_zoom::lineage::Error,
    > {
        let unavailable = || crate::summary_zoom::lineage::Error::Unavailable;
        if let crate::summary_zoom::admission::Snapshot::Prospective(epoch) = snapshot {
            return self.observe_reserved(target, epoch);
        }
        if matches!(snapshot, crate::summary_zoom::admission::Snapshot::Current)
            && let Some(rights) = self
                .reserved
                .as_ref()
                .filter(|rights| target.artifact == &rights.artifact)
        {
            let mut facts = rights.prospective_current.clone();
            facts.content = target.content;
            return Ok(facts);
        }
        let node = self
            .nodes
            .iter()
            .find(|node| {
                &node.record.artifact_id == target.artifact
                    && node.record.content_identity == target.content
            })
            .ok_or_else(unavailable)?;
        let epoch = if let crate::summary_zoom::admission::Snapshot::Recorded(epoch) = snapshot {
            epoch
        } else if matches!(snapshot, crate::summary_zoom::admission::Snapshot::Current) {
            self.state.active_epoch.identity()
        } else {
            return Err(unavailable());
        };
        if !self
            .view(epoch)
            .is_some_and(|view| view.records.contains(&node.record))
        {
            return Err(unavailable());
        }
        if !super::authority::valid_read(&self.config, &node.current, &node.record) {
            return Err(unavailable());
        }
        if super::persistence::read(self, node).is_err() {
            return Err(unavailable());
        }
        if !super::persistence::receipts_match(self, node) {
            return Err(unavailable());
        }
        if matches!(snapshot, crate::summary_zoom::admission::Snapshot::Current) {
            Ok(node.current.clone())
        } else {
            Ok(node.recorded.clone())
        }
    }

    fn observe_source(
        &self,
        target: crate::summary_zoom::admission::Target<'_>,
        snapshot: crate::summary_zoom::admission::Snapshot,
    ) -> Result<
        neural_stream_memory_ir_core::summary_zoom::admission::Facts,
        crate::summary_zoom::lineage::Error,
    > {
        let unavailable = || crate::summary_zoom::lineage::Error::Unavailable;
        let source = self
            .sources
            .iter()
            .find(|source| {
                &source.record.artifact_id == target.artifact
                    && source.record.content_identity == target.content
            })
            .ok_or_else(unavailable)?;
        let epoch = if let crate::summary_zoom::admission::Snapshot::Recorded(epoch) = snapshot {
            epoch
        } else if matches!(snapshot, crate::summary_zoom::admission::Snapshot::Current) {
            self.state.active_epoch.identity()
        } else {
            return Err(unavailable());
        };
        if !self
            .view(epoch)
            .is_some_and(|view| view.records.contains(&source.record))
        {
            return Err(unavailable());
        }
        if !self.source_withdrawal_verified(source) {
            return Err(unavailable());
        }
        let bytes = self
            .store
            .read(&source.filename)
            .map_err(|_| unavailable())?;
        if super::super::super::lineage::codec::digest(&bytes) != source.record.content_identity {
            return Err(unavailable());
        }
        if matches!(snapshot, crate::summary_zoom::admission::Snapshot::Current) {
            Ok(source.current.clone())
        } else {
            Ok(source.recorded.clone())
        }
    }
}

impl crate::summary_zoom::admission::AdmissionPort for super::Repository {
    fn epoch_record_time(
        &mut self,
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    ) -> Result<i64, crate::summary_zoom::lineage::Error> {
        self.view(epoch)
            .map(|view| view.recorded_minute)
            .ok_or(crate::summary_zoom::lineage::Error::Unavailable)
    }

    fn policy_identity(
        &mut self,
        target: crate::summary_zoom::admission::Target<'_>,
        snapshot: crate::summary_zoom::admission::Snapshot,
        principal: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<
        neural_stream_memory_ir_contracts_core::ContentIdentity,
        crate::summary_zoom::lineage::Error,
    > {
        let facts = self.observe(target, snapshot, principal)?;
        Ok(facts.policy)
    }

    fn observe(
        &mut self,
        target: crate::summary_zoom::admission::Target<'_>,
        snapshot: crate::summary_zoom::admission::Snapshot,
        principal: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<
        neural_stream_memory_ir_core::summary_zoom::admission::Facts,
        crate::summary_zoom::lineage::Error,
    > {
        if principal != self.config.principal_identity {
            return Err(crate::summary_zoom::lineage::Error::Unavailable);
        }
        let facts = if target.is_node {
            self.observe_node(target, snapshot)
        } else {
            self.observe_source(target, snapshot)
        }?;
        if facts.principal != principal {
            return Err(crate::summary_zoom::lineage::Error::Unavailable);
        }
        Ok(facts)
    }

    fn record_audit(
        &mut self,
        decision: &neural_stream_memory_ir_core::summary_zoom::admission::Decision,
    ) -> Result<(), crate::summary_zoom::lineage::Error> {
        let next = self
            .audit_count
            .checked_add(1)
            .ok_or(crate::summary_zoom::lineage::Error::Unavailable)?;
        let exact = format!("synthetic-restricted-audit-v1\n{decision:?}\n");
        let name = format!("audit-{next}");
        let is_recorded = self.store.immutable(&name, exact.as_bytes()).is_ok()
            && self.store.matches(&name, exact.as_bytes()).unwrap_or(false);
        if !is_recorded {
            // The decision it records was already made; without this audit
            // the arm's evidence of it is incomplete.
            self.mark_unwitnessed("restricted-audit");
            return Err(crate::summary_zoom::lineage::Error::Unavailable);
        }
        self.audit_count = next;
        Ok(())
    }
}
