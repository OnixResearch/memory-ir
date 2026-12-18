mod observations;

type ScanResult = Result<
    neural_stream_memory_ir_shell::query::ScanObservation,
    neural_stream_memory_ir_shell::query::OperationFailure,
>;
type AcceleratedResult = Result<
    Option<neural_stream_memory_ir_shell::query::ScanObservation>,
    neural_stream_memory_ir_shell::query::OperationFailure,
>;

pub(super) fn observe_scan(
    host: &mut super::TestHost,
    plan: &neural_stream_memory_ir_query_core::query::Plan,
) -> ScanResult {
    host.query_epochs.push(plan.epoch);
    debug_assert_eq!(host.query_epochs.last(), Some(&plan.epoch));
    let scan_number = u32::try_from(host.query_epochs.len()).unwrap_or(u32::MAX);
    let is_source_scan = plan
        .filters
        .families
        .contains(&neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode);
    let mut records = if host.read_epoch == Some(plan.epoch) && is_source_scan {
        host.read_epoch_sources.clone()
    } else if plan.epoch == super::epoch(2)
        || (host.expose_sources_at_node_epoch && plan.epoch == super::epoch(22) && is_source_scan)
    {
        host.source_records.clone()
    } else {
        Vec::new()
    };
    records.extend(
        host.canonical
            .iter()
            .filter(|(epoch, _)| {
                (*epoch == plan.epoch || host.read_epoch == Some(plan.epoch))
                    && (!host.expose_sources_at_node_epoch || !is_source_scan)
                    && (host.read_epoch != Some(plan.epoch) || !is_source_scan)
            })
            .map(|(_, write)| neural_stream_memory_ir_query_core::query::Record {
                artifact_id: write.artifact_id().clone(),
                content_identity: write.content_identity(),
                family: host
                    .candidate_family_override
                    .unwrap_or(neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim),
                scope: plan.filters.scope.clone(),
                valid_time: plan.filters.valid_time,
                status: host
                    .candidate_status_override
                    .unwrap_or(neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate),
                sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
                available_fields: plan.filters.fields.clone(),
            }),
    );
    if host
        .scan_replacement_after
        .is_some_and(|after| scan_number > after)
    {
        let has_replacement = host
            .scan_replacement_records
            .iter()
            .any(|record| plan.filters.families.contains(&record.family));
        if has_replacement {
            records.retain(|record| !plan.filters.families.contains(&record.family));
            records.extend(
                host.scan_replacement_records
                    .iter()
                    .filter(|record| plan.filters.families.contains(&record.family))
                    .cloned(),
            );
        }
    }
    if host
        .extra_scan_records_after
        .is_some_and(|after| scan_number > after)
    {
        records.extend(
            host.extra_scan_records
                .iter()
                .filter(|record| plan.filters.families.contains(&record.family))
                .cloned(),
        );
    }
    debug_assert!(records.iter().all(
        |record: &neural_stream_memory_ir_query_core::query::Record| {
            record.available_fields == plan.filters.fields
        }
    ));
    Ok(neural_stream_memory_ir_shell::query::ScanObservation {
        binding: neural_stream_memory_ir_query_core::query::Binding::from_plan(plan),
        records,
        adapter_identity: super::identity(90),
        complete: true,
    })
}

impl neural_stream_memory_ir_shell::query::RepositoryPort for super::TestHost {
    fn authoritative_scan(
        &mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
    ) -> ScanResult {
        observe_scan(self, plan)
    }

    fn accelerated_scan(
        &mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
        _kind: neural_stream_memory_ir_query_core::query::Kind,
    ) -> AcceleratedResult {
        self.accelerator_epochs.push(plan.epoch);
        Err(neural_stream_memory_ir_shell::query::OperationFailure::AcceleratorAdapter)
    }
}

impl neural_stream_memory_ir_shell::query::ReceiptPort for super::TestHost {
    fn record(
        &mut self,
        _receipt: &neural_stream_memory_ir_shell::query::Receipt,
    ) -> Result<(), neural_stream_memory_ir_shell::query::OperationFailure> {
        Ok(())
    }
}

impl neural_stream_memory_ir_shell::summary_zoom::invalidation::GraphPort for super::TestHost {
    fn read_graph(
        &mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
    ) -> Result<
        neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot,
        neural_stream_memory_ir_shell::summary_zoom::lineage::Error,
    > {
        self.graph_reads = self.graph_reads.saturating_add(1);
        if self.graph_missing
            || self.graph_missing_at_read == Some(self.graph_reads)
            || (self.graph_missing_before_content_read && self.content_reads == 0)
            || (self.graph_missing_before_source_read && self.source_reads == 0)
            || self.graph_missing_at_source_read_count == Some(self.source_reads)
        {
            return Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable);
        }
        let (mut lineages, mut witnesses, generated_lineages, generated_witnesses) =
            observations::stored_lineages(self, plan)?;
        if self.graph_missing_lineage {
            lineages.clear();
        }
        if let Some(child) = &self.graph_omit_child {
            lineages.retain(|lineage| &lineage.child != child);
        }
        lineages.extend(self.graph_lineages.iter().cloned());
        witnesses.extend(self.graph_witnesses.iter().cloned());
        let versions = self.graph_versions.clone().unwrap_or_else(|| {
            self.read_epoch_sources
                .iter()
                .filter(|_| self.read_epoch == Some(plan.epoch))
                .chain(
                    self.source_records
                        .iter()
                        .filter(|_| self.read_epoch != Some(plan.epoch)),
                )
                .map(
                    |record| neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
                        artifact: record.artifact_id.clone(),
                        content: record.content_identity,
                        status: record.status,
                        kind: neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Source,
                    },
                )
                .chain(
                    self.canonical
                        .iter()
                        .map(|(_, write)| {
                            neural_stream_memory_ir_core::summary_zoom::invalidation::Version {
                        artifact: write.artifact_id().clone(),
                        content: write.content_identity(),
                        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate,
                        kind: neural_stream_memory_ir_core::summary_zoom::invalidation::VersionKind::Candidate,
                    }
                        }),
                )
                .collect()
        });
        Ok(
            neural_stream_memory_ir_core::summary_zoom::invalidation::Snapshot {
                epoch: plan.epoch,
                versions,
                edges: if self.read_epoch.is_some() && self.read_epoch != Some(plan.epoch) {
                    Vec::new()
                } else {
                    self.graph_edges.clone()
                },
                lineages,
                witnesses,
                generated_lineages,
                generated_witnesses,
            },
        )
    }
}

impl neural_stream_memory_ir_shell::summary_zoom::SourcePort for super::TestHost {
    fn read_source<'a>(
        &'a mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
        record: &neural_stream_memory_ir_query_core::query::Record,
        max_bytes: u32,
    ) -> Result<
        neural_stream_memory_ir_shell::summary_zoom::SourceObservation<'a>,
        neural_stream_memory_ir_shell::summary_zoom::lineage::Error,
    > {
        self.source_reads = self.source_reads.saturating_add(1);
        let index = self
            .source_records
            .iter()
            .position(|item| item.artifact_id == record.artifact_id);
        let late_index = self
            .late_source_records
            .iter()
            .position(|(item, _)| item.artifact_id == record.artifact_id);
        if index.is_none() && late_index.is_none() {
            return Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Content);
        }
        if self.source_bytes_mismatch_on_read == Some(self.source_reads) {
            if let Some(index) = index {
                self.source_bytes[index].push(0);
            } else if let Some(index) = late_index {
                self.late_source_records[index].1.push(0);
            }
        }
        let limit_bytes = usize::try_from(max_bytes)
            .map_err(|_| neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Content)?;
        let bytes = if let Some(index) = index {
            &self.source_bytes[index]
        } else {
            &self.late_source_records[late_index.expect("late source index checked")].1
        };
        if bytes.len() > limit_bytes && !self.ignore_source_limit {
            return Err(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Content);
        }
        let epoch = self.source_epoch_override.unwrap_or(plan.epoch);
        let content_identity = self
            .source_content_identity_override
            .unwrap_or(record.content_identity);
        Ok(
            neural_stream_memory_ir_shell::summary_zoom::SourceObservation {
                epoch,
                content_identity,
                bytes,
            },
        )
    }
}

impl neural_stream_memory_ir_shell::summary_zoom::ContentPort for super::TestHost {
    fn read_content<'a>(
        &'a mut self,
        plan: &neural_stream_memory_ir_query_core::query::Plan,
        record: &neural_stream_memory_ir_query_core::query::Record,
    ) -> Result<
        neural_stream_memory_ir_shell::summary_zoom::ContentObservation<'a>,
        neural_stream_memory_ir_shell::summary_zoom::lineage::Error,
    > {
        self.content_reads = self.content_reads.saturating_add(1);
        let (committed_epoch, write) = self
            .canonical
            .iter()
            .find(|(epoch, write)| {
                (*epoch == plan.epoch || self.read_epoch == Some(plan.epoch))
                    && write.artifact_id() == &record.artifact_id
                    && write.content_identity() == record.content_identity
            })
            .ok_or(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Content)?;
        let admission_hex =
            blake3::Hash::from_bytes(write.admission_identity().digest_bytes()).to_hex();
        let admission = self
            .admission_receipts
            .iter()
            .find(|receipt| receipt.admission_blake3 == admission_hex.as_str())
            .ok_or(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Content)?;
        let repository = self
            .repository_receipts
            .iter()
            .find(|receipt| {
                admission.repository_receipt_blake3.as_deref()
                    == Some(receipt.receipt_blake3.as_str())
            })
            .ok_or(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Content)?;
        let manifest = self
            .read_manifest_override
            .as_deref()
            .filter(|_| {
                self.read_manifest_override_after
                    .is_none_or(|after| self.content_reads > after)
            })
            .unwrap_or_else(|| write.manifest());
        let is_manifest_override = self.read_manifest_override.as_deref().is_some_and(|_| {
            self.read_manifest_override_after
                .is_none_or(|after| self.content_reads > after)
        });
        let manifest_identity = if is_manifest_override {
            neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                *blake3::hash(manifest).as_bytes(),
            )
        } else {
            write.manifest_identity()
        };
        Ok(
            neural_stream_memory_ir_shell::summary_zoom::ContentObservation {
                epoch: *committed_epoch,
                artifact_id: write.artifact_id().clone(),
                content_identity: write.content_identity(),
                content: write.content(),
                manifest_identity,
                manifest,
                role: write.role(),
                source_role: write.source_role(),
                admission_identity: write.admission_identity(),
                admission,
                repository,
            },
        )
    }
}
