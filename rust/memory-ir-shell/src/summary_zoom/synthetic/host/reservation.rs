use super::*;

impl Repository {
    /// Bind prospective policy facts before model input. This cannot publish
    /// anything, and no candidate bytes are asserted at the reserved identity.
    pub fn reserve_node(&mut self, rights: NodeRights) -> Result<(), Error> {
        let parent_recorded_minute = self
            .view(rights.parent_epoch)
            .ok_or(Error::Invalid("missing parent record time"))?
            .recorded_minute;
        if self.view(rights.next_epoch).is_some() {
            return Err(Error::Invalid("duplicate synthetic publication epoch"));
        }
        authority::validate_node(
            &self.config,
            authority::NodeAdmission {
                state: &self.state,
                sources: &self.sources,
                nodes: &self.nodes,
                parent_recorded_minute,
                rights: &rights,
            },
        )?;
        if self.reserved.is_some() || self.pending.is_some() {
            return Err(Error::Invalid("prior reservation unfinished"));
        }
        self.reserved = Some(rights);
        Ok(())
    }

    /// A synthetic current-policy withdrawal, NOT an immutable graph rewrite.
    /// The original bytes and recorded grant remain retained as audit history.
    pub fn deny_source(
        &mut self,
        artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
    ) -> Result<(), Error> {
        let source = self
            .sources
            .iter()
            .find(|source| &source.record.artifact_id == artifact)
            .ok_or(Error::Invalid("unknown synthetic source"))?;
        if source.withdrawal.is_some() || self.reserved.is_some() || self.pending.is_some() {
            return Err(Error::Invalid(
                "synthetic source already withdrawn or in flight",
            ));
        }
        let marker = format!(
            "synthetic-current-withdrawal-v1\n{}\n{}\n{}\n",
            artifact.as_str(),
            storage::hex(source.record.content_identity),
            self.config.current_minute
        );
        let filename = format!(
            "withdrawal-{}",
            blake3::hash(artifact.as_str().as_bytes()).to_hex()
        );
        self.store.immutable(&filename, marker.as_bytes())?;
        let source = self
            .sources
            .iter_mut()
            .find(|source| &source.record.artifact_id == artifact)
            .ok_or(Error::Invalid("synthetic withdrawal lost source"))?;
        source.current.authorized = false;
        source.current.retention =
            neural_stream_memory_ir_core::summary_zoom::admission::Retention::Withdrawn;
        source.withdrawal = Some((filename, marker.into_bytes()));
        Ok(())
    }

    /// Retained private directory descriptor, never a caller-reopened path.
    pub fn audit_directory(&self) -> &std::fs::File {
        self.store.directory()
    }
    /// Transfer ownership of the already verified resident model sidecar.
    pub fn attach_model(&mut self, model: super::super::model::Resident) -> Result<(), Error> {
        if self.model.is_some() {
            return Err(Error::Invalid("model already attached"));
        }
        self.model = Some(model);
        Ok(())
    }
    /// Move the same resident model to the next case after all effects settle.
    pub fn detach_model(&mut self) -> Option<super::super::model::Resident> {
        if self.reserved.is_some() || self.pending.is_some() {
            return None;
        }
        self.model.take()
    }
    /// Discard only an uncommitted prospective policy reservation, for a
    /// rejected case; a durable but unpublished batch cannot be abandoned.
    pub fn abandon_reservation(&mut self) -> Result<(), Error> {
        if self.pending.is_some() {
            return Err(Error::Invalid(
                "committed synthetic batch cannot be abandoned",
            ));
        }
        self.reserved = None;
        Ok(())
    }
    /// Inspect the owned model's observed token and duration records.
    pub fn model(&self) -> Option<&super::super::model::Resident> {
        self.model.as_ref()
    }
    /// Number of query receipts actually recorded to the private root.
    pub const fn recorded_query_count(&self) -> u64 {
        self.query_count
    }
    /// Number of restricted audit records written, whether an admission
    /// decision, a zoom decision or a forged-denial record.
    pub const fn restricted_audit_count(&self) -> u64 {
        self.audit_count
    }
    /// Cumulative monotonic time spent durably publishing owner admission receipts.
    pub const fn admission_receipt_wall_ns(&self) -> u128 {
        self.admission_receipt_wall_ns
    }
    /// First effect phase whose receipt or wall-time witness could not be
    /// recorded after the effect happened; such an arm has invalid evidence.
    pub const fn unwitnessed_effect(&self) -> Option<&'static str> {
        self.unwitnessed_effect
    }

    /// Private, durable audit of an attempted forged lineage admission denied
    /// by the real admission flow. Call only after its exact rejection is seen.
    pub fn record_forged_rejection(
        &mut self,
        artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
        content: neural_stream_memory_ir_contracts_core::ContentIdentity,
        reason: &str,
    ) -> Result<(), Error> {
        let next = self
            .audit_count
            .checked_add(1)
            .ok_or(Error::Invalid("restricted audit count overflow"))?;
        let exact = forged_rejection_record(artifact.as_str(), content, reason)?;
        let name = format!("audit-{next}");
        self.store.immutable(&name, exact.as_bytes())?;
        if !self.store.matches(&name, exact.as_bytes())? {
            return Err(Error::Invalid("forged admission audit readback"));
        }
        self.audit_count = next;
        Ok(())
    }

    /// Preserve the exact omitted-child draft bytes before governed admission
    /// rejects them. This is private proof of an attempted draft, not a commit.
    pub fn record_omitted_manifest(
        &mut self,
        bytes: &[u8],
        identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<(), Error> {
        if self.reserved.is_none()
            || self.pending.is_some()
            || super::super::super::lineage::codec::digest(bytes) != identity
        {
            return Err(Error::Invalid("omitted-child draft manifest binding"));
        }
        let name = "forged-manifest-omitted-child";
        self.store.immutable(name, bytes)?;
        if !self.store.matches(name, bytes)? {
            return Err(Error::Invalid("omitted-child draft manifest readback"));
        }
        Ok(())
    }

    /// Immutable canonical attempted payload, binding the rejected content
    /// digest to the separate packed candidate manifest and denial receipt.
    pub fn record_omitted_payload(
        &mut self,
        bytes: &[u8],
        identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<(), Error> {
        if self.reserved.is_none()
            || self.pending.is_some()
            || super::super::super::lineage::codec::digest(bytes) != identity
        {
            return Err(Error::Invalid("omitted-child draft content binding"));
        }
        let name = "forged-payload-omitted-child";
        self.store.immutable(name, bytes)?;
        if !self.store.matches(name, bytes)? {
            return Err(Error::Invalid("omitted-child payload readback"));
        }
        Ok(())
    }

    /// The denied artifact has neither an unpublished batch nor a published
    /// repository entry/epoch; counts alone could conceal a substituted write.
    pub fn forged_artifact_absent(
        &self,
        artifact: &neural_stream_memory_ir_contracts_core::ArtifactId,
        next_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    ) -> bool {
        let epoch = storage::hex(next_epoch.content_identity());
        self.pending.is_none()
            && self.reserved.is_none()
            && self.view(next_epoch).is_none()
            && self
                .nodes
                .iter()
                .all(|node| &node.record.artifact_id != artifact)
            && self
                .state
                .artifacts
                .iter()
                .all(|row| &row.artifact_id != artifact)
            && [
                "commit",
                "repository",
                "admission",
                "wall-canonical-fsync",
                "wall-active-pointer",
                "wall-repository-receipt",
                "wall-admission-receipt",
            ]
            .iter()
            .all(|prefix| self.store.absent(&format!("{prefix}-{epoch}")))
    }
}

/// The exact bytes of one forged-admission denial record.
///
/// The record is line framed, so a reason carrying a line break could add
/// fields of its own, and the all-zero digest is the absent identity, so a
/// rejection that names no content is refused rather than recorded.
fn forged_rejection_record(
    artifact: &str,
    content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    reason: &str,
) -> Result<String, Error> {
    if content.digest_bytes() == [0; 32] {
        return Err(Error::Invalid("forged rejection names no content"));
    }
    if reason.is_empty() || reason.bytes().any(|byte| byte == b'\n' || byte == b'\r') {
        return Err(Error::Invalid("forged rejection reason is not one line"));
    }
    Ok(format!(
        "synthetic-forged-admission-denial-v1\nartifact={artifact}\ncontent={}\nreason={reason}\n",
        storage::hex(content),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
    }

    #[test]
    fn a_forged_rejection_needs_content_and_one_line() {
        assert_eq!(
            forged_rejection_record("derived-candidate", content(0), "denied")
                .err()
                .map(|error| format!("{error:?}")),
            Some("Invalid(\"forged rejection names no content\")".to_string())
        );
        for reason in ["", "denied\ncontent=\n", "denied\rreason="] {
            assert_eq!(
                forged_rejection_record("derived-candidate", content(9), reason)
                    .err()
                    .map(|error| format!("{error:?}")),
                Some("Invalid(\"forged rejection reason is not one line\")".to_string()),
                "{reason:?}"
            );
        }
        let record = forged_rejection_record("derived-candidate", content(9), "denied")
            .expect("one-line reason and a present content");
        assert_eq!(
            record,
            format!(
                "synthetic-forged-admission-denial-v1\nartifact=derived-candidate\ncontent={}\nreason=denied\n",
                storage::hex(content(9))
            )
        );
        assert_eq!(record.lines().count(), 4, "no reason can add a field");
    }
}
