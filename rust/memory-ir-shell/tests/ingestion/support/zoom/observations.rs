type GraphLineages = (
    Vec<neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage>,
    Vec<neural_stream_memory_ir_core::summary_zoom::invalidation::Witness>,
    Vec<neural_stream_memory_ir_core::summary_zoom::invalidation::Lineage>,
    Vec<neural_stream_memory_ir_core::summary_zoom::invalidation::Witness>,
);

pub(super) fn stored_lineages(
    host: &super::super::TestHost,
    _plan: &neural_stream_memory_ir_query_core::query::Plan,
) -> Result<GraphLineages, neural_stream_memory_ir_shell::summary_zoom::lineage::Error> {
    let stored_count = host.canonical.len();
    if stored_count != host.canonical_sources.len() {
        return Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable);
    }
    let mut lineages = Vec::with_capacity(stored_count.saturating_mul(host.source_records.len()));
    let mut witnesses = Vec::with_capacity(stored_count);
    let mut generated_lineages = Vec::with_capacity(stored_count.saturating_mul(2));
    let mut generated_witnesses = Vec::with_capacity(stored_count);
    for ((_, write), original_sources) in host.canonical.iter().zip(&host.canonical_sources) {
        let (edges, generated) =
            neural_stream_memory_ir_shell::summary_zoom::lineage::all_edges_from_manifest(
                neural_stream_memory_ir_shell::summary_zoom::lineage::ManifestInput {
                    manifest: write.manifest(),
                    manifest_identity: write.manifest_identity(),
                    content: write.content_identity(),
                    artifact: write.artifact_id(),
                    epoch: super::super::epoch(2),
                    records: original_sources,
                },
            )?;
        debug_assert!(
            edges
                .iter()
                .all(|edge| &edge.dependent == write.artifact_id())
        );
        debug_assert!(
            edges
                .iter()
                .map(|edge| &edge.child)
                .eq(original_sources.iter().map(|record| &record.artifact_id))
        );
        witnesses.push(
            neural_stream_memory_ir_core::summary_zoom::invalidation::Witness {
                dependent: write.artifact_id().clone(),
                children: edges.iter().map(|edge| edge.child.clone()).collect(),
            },
        );
        if let Some((dependencies, witness)) = generated {
            generated_lineages.extend(dependencies);
            generated_witnesses.push(witness);
        }
        lineages.extend(edges);
    }
    Ok((lineages, witnesses, generated_lineages, generated_witnesses))
}

type IdentityResult = Result<
    neural_stream_memory_ir_contracts_core::ContentIdentity,
    neural_stream_memory_ir_shell::summary_zoom::lineage::Error,
>;

impl neural_stream_memory_ir_shell::summary_zoom::generation::ModelPort for super::super::TestHost {
    fn infer(
        &mut self,
        input: &[u8],
        _revision: neural_stream_memory_ir_contracts_core::ContentIdentity,
        _decoding: neural_stream_memory_ir_core::summary_zoom::generation::Decoding,
        max_bytes: u32,
    ) -> Result<Vec<u8>, neural_stream_memory_ir_shell::summary_zoom::lineage::Error> {
        let limit_bytes = usize::try_from(max_bytes)
            .map_err(|_| neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Binding)?;
        if !self.ignore_model_output_limit && self.model_output.len() > limit_bytes {
            return Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Binding);
        }
        self.model_inputs.push(input.to_vec());
        Ok(self.model_output.clone())
    }
}
type RecordTimeResult = Result<i64, neural_stream_memory_ir_shell::summary_zoom::lineage::Error>;

pub(super) fn recorded_at(
    host: &super::super::TestHost,
    epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> RecordTimeResult {
    if host.missing_epoch_receipt {
        return Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable);
    }
    let source_epoch = super::super::epoch(2);
    let node_epoch = super::super::epoch(22);
    let recorded_at = match epoch {
        id if id == source_epoch && host.mismatched_epoch_receipt => 120,
        id if id == source_epoch => 100,
        id if host.expose_sources_at_node_epoch && id == node_epoch => 110,
        id if host.read_epoch == Some(id) => 120,
        id if host.canonical.iter().any(|(stored, _)| *stored == id) => 110,
        _ => return Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable),
    };
    debug_assert!(epoch != source_epoch || (recorded_at == 120) == host.mismatched_epoch_receipt);
    debug_assert!(epoch != node_epoch || !host.expose_sources_at_node_epoch || recorded_at == 110);
    debug_assert!(
        epoch == source_epoch
            || host.read_epoch != Some(epoch)
            || (host.expose_sources_at_node_epoch && epoch == node_epoch)
            || recorded_at == 120
    );
    Ok(recorded_at)
}

impl neural_stream_memory_ir_shell::summary_zoom::admission::AdmissionPort
    for super::super::TestHost
{
    fn policy_identity(
        &mut self,
        target: neural_stream_memory_ir_shell::summary_zoom::admission::Target<'_>,
        snapshot: neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot,
        _principal: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> IdentityResult {
        if self
            .fail_policy_identity_for
            .as_ref()
            .is_some_and(|(name, phase)| name == target.artifact.as_str() && *phase == snapshot)
        {
            return Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable);
        }
        Ok(super::super::identity(73))
    }

    fn epoch_record_time(
        &mut self,
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    ) -> RecordTimeResult {
        self.epoch_record_time_calls = self.epoch_record_time_calls.saturating_add(1);
        recorded_at(self, epoch)
    }

    fn record_audit(
        &mut self,
        decision: &neural_stream_memory_ir_core::summary_zoom::admission::Decision,
    ) -> Result<(), neural_stream_memory_ir_shell::summary_zoom::lineage::Error> {
        self.admission_audit_calls = self.admission_audit_calls.saturating_add(1);
        if self.admission_audit_failure {
            return Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable);
        }
        self.admission_audit.push(decision.clone());
        Ok(())
    }

    fn observe(
        &mut self,
        target: neural_stream_memory_ir_shell::summary_zoom::admission::Target<'_>,
        snapshot: neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot,
        principal: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<
        neural_stream_memory_ir_core::summary_zoom::admission::Facts,
        neural_stream_memory_ir_shell::summary_zoom::lineage::Error,
    > {
        self.admission_observations = self.admission_observations.saturating_add(1);
        if target.is_node
            && self.fail_node_observation_at_source_read_count == Some(self.source_reads)
        {
            return Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable);
        }
        if let Some((_, _, sequence, next)) = self
            .admission_observation_sequences
            .iter_mut()
            .find(|(name, phase, _, _)| name == target.artifact.as_str() && *phase == snapshot)
        {
            let facts = sequence
                .get(*next)
                .or_else(|| sequence.last())
                .ok_or(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable)?;
            *next = (*next).saturating_add(1);
            return Ok(facts.clone());
        }
        if let Some((_, _, facts)) = self
            .admission_overrides
            .iter()
            .find(|(name, phase, _)| name == target.artifact.as_str() && *phase == snapshot)
        {
            return Ok(facts.clone());
        }
        let record = if target.is_node {
            None
        } else {
            Some(
                self.source_records
                    .iter()
                    .find(|record| record.artifact_id == *target.artifact)
                    .ok_or(
                        neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable,
                    )?,
            )
        };
        match snapshot {
            neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Recorded(epoch)
                if target.is_node =>
            {
                if !self.canonical.iter().any(|(stored, write)| {
                    (*stored == epoch || self.read_epoch == Some(epoch))
                        && write.artifact_id() == target.artifact
                        && write.content_identity() == target.content
                }) {
                    return Err(
                        neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable,
                    );
                }
            }
            neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Prospective(
                epoch,
            ) if target.is_node
                && epoch == self.state.active_epoch.identity()
                && (epoch == super::super::epoch(2)
                    || self.repository_receipts.iter().any(|receipt| {
                        receipt.status
                            == neural_stream_memory_ir_shell::commit::ExecutionStatus::Published
                            && receipt.transition_epoch_blake3
                                == blake3::Hash::from_bytes(epoch.content_identity().digest_bytes())
                                    .to_hex()
                                    .as_str()
                    })) => {}
            neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Recorded(epoch)
                if epoch == super::super::epoch(2) => {}
            neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Recorded(epoch)
                if !target.is_node
                    && self.expose_sources_at_node_epoch
                    && epoch == super::super::epoch(22) => {}
            neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Recorded(epoch)
                if self.read_epoch == Some(epoch) => {}
            neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current => {}
            neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Recorded(_)
            | neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Prospective(_) => {
                return Err(
                    neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable,
                );
            }
        }
        if !target.is_node
            && snapshot == neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current
            && self.source_reads > 0
            && self.fail_current_source_after_read.as_deref() == Some(target.artifact.as_str())
        {
            return Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable);
        }
        let mut facts = neural_stream_memory_ir_core::summary_zoom::admission::Facts {
            content: record.map_or(target.content, |row| row.content_identity),
            principal,
            authority: super::super::identity(70),
            policy: super::super::identity(73),
            observed_at: 100,
            authority_until: 200,
            authorized: true,
            sensitivity: record.map_or(
                self.candidate_sensitivity_override
                    .unwrap_or(neural_stream_memory_ir_contracts_core::Sensitivity::Public),
                |row| row.sensitivity,
            ),
            scopes: vec![match record {
                Some(row) => row.scope.clone(),
                None => neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
                    "fixture",
                    "task:zoom",
                )
                .map_err(|_| {
                    neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable
                })?,
            }],
            derive_use: neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
            derive_purpose:
                neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
            expose_use: neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
            expose_purpose:
                neural_stream_memory_ir_core::summary_zoom::admission::Permission::Allowed,
            retention: neural_stream_memory_ir_core::summary_zoom::admission::Retention::Retained,
            valid_time: record.map_or(
                neural_stream_memory_ir_contracts_core::ValidTime {
                    from: Some(10),
                    until: Some(80),
                },
                |row| row.valid_time,
            ),
            recorded_at: if target.is_node
                && matches!(
                    snapshot,
                    neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Recorded(_)
                ) {
                110
            } else if target.is_node {
                100
            } else {
                10
            },
            record_until: None,
            status: record.map_or(
                neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate,
                |row| row.status,
            ),
            dependencies_valid: true,
            conflict: neural_stream_memory_ir_core::summary_zoom::admission::Conflict::None,
        };
        if ((self.withdraw_after_commit && self.atomic_calls > 0)
            || (self.withdraw_after_model && !self.model_inputs.is_empty())
            || (self.withdraw_after_source_read && self.source_reads > 0))
            && snapshot == neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current
            && target.artifact.as_str() == "source-a"
        {
            facts.retention =
                neural_stream_memory_ir_core::summary_zoom::admission::Retention::Withdrawn;
        }
        Ok(facts)
    }
}
