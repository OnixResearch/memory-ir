/// Requested repository source preference.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Source {
    /// Use only the authoritative bounded scan.
    Authoritative,
    /// Try an index after comparing with the authoritative scan.
    Index,
    /// Try a snapshot cache after comparing with the authoritative scan.
    Cache,
}

/// Observed application response with one selected page and receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Response {
    /// Selected stable page.
    pub page: neural_stream_memory_ir_query_core::query::Page,
    /// Receipt recorded after adapter observations.
    pub receipt: super::evidence::Receipt,
}

/// Validate and execute one epoch-bound repository query.
pub fn execute<Host>(
    host: &mut Host,
    request: neural_stream_memory_ir_query_core::query::Request,
    policy: neural_stream_memory_ir_query_core::query::Policy,
    source: Source,
) -> Result<Response, super::issue::OperationFailure>
where
    Host: super::ports::RepositoryPort + super::ports::ReceiptPort,
{
    let plan = neural_stream_memory_ir_query_core::query::plan(request, policy)?;
    execute_plan(host, &plan, source)
}

/// Execute one authority-preserving experience recall through the same port.
pub fn recall<Host>(
    host: &mut Host,
    request: neural_stream_memory_ir_query_core::query::Request,
    proposal: &neural_stream_memory_ir_query_core::query::RecallProposal,
    policy: neural_stream_memory_ir_query_core::query::Policy,
    source: Source,
) -> Result<Response, super::issue::OperationFailure>
where
    Host: super::ports::RepositoryPort + super::ports::ReceiptPort,
{
    let plan = neural_stream_memory_ir_query_core::query::plan_recall(request, proposal, policy)?;
    execute_plan(host, &plan, source)
}

pub(super) struct FinishInput<'a> {
    pub(super) plan: &'a neural_stream_memory_ir_query_core::query::Plan,
    pub(super) page: neural_stream_memory_ir_query_core::query::Page,
    pub(super) authoritative: &'a super::ports::ScanObservation,
    pub(super) accelerated: Option<&'a super::ports::ScanObservation>,
    pub(super) decision: Option<neural_stream_memory_ir_query_core::query::Decision>,
    pub(super) accelerator_requested: bool,
}

pub(crate) fn execute_plan<Host>(
    host: &mut Host,
    plan: &neural_stream_memory_ir_query_core::query::Plan,
    source: Source,
) -> Result<Response, super::issue::OperationFailure>
where
    Host: super::ports::RepositoryPort + super::ports::ReceiptPort,
{
    let authoritative = host.authoritative_scan(plan)?;
    validate_authoritative(plan, &authoritative)?;
    let super::ports::ScanObservation {
        binding,
        records,
        adapter_identity,
        complete,
    } = authoritative;
    let base = neural_stream_memory_ir_query_core::query::scan(plan, records)?;
    let authoritative = super::ports::ScanObservation {
        binding,
        records: Vec::new(),
        adapter_identity,
        complete,
    };
    debug_assert_eq!(
        base.binding,
        neural_stream_memory_ir_query_core::query::Binding::from_plan(plan)
    );
    if source == Source::Authoritative {
        return finish(
            host,
            FinishInput {
                plan,
                page: base,
                authoritative: &authoritative,
                accelerated: None,
                decision: None,
                accelerator_requested: false,
            },
        );
    }
    let kind = if source == Source::Index {
        neural_stream_memory_ir_query_core::query::Kind::Index
    } else {
        neural_stream_memory_ir_query_core::query::Kind::Cache
    };
    let accelerated = host.accelerated_scan(plan, kind)?;
    let Some(observation) = accelerated else {
        return finish(
            host,
            FinishInput {
                plan,
                page: base,
                authoritative: &authoritative,
                accelerated: None,
                decision: None,
                accelerator_requested: true,
            },
        );
    };
    let (page, decision) = compare_accelerated(plan, &base, &observation, kind);
    finish(
        host,
        FinishInput {
            plan,
            page,
            authoritative: &authoritative,
            accelerated: Some(&observation),
            decision: Some(decision),
            accelerator_requested: true,
        },
    )
}

pub(super) fn compare_accelerated(
    plan: &neural_stream_memory_ir_query_core::query::Plan,
    base: &neural_stream_memory_ir_query_core::query::Page,
    observation: &super::ports::ScanObservation,
    kind: neural_stream_memory_ir_query_core::query::Kind,
) -> (
    neural_stream_memory_ir_query_core::query::Page,
    neural_stream_memory_ir_query_core::query::Decision,
) {
    if !observation.complete || is_zero(observation.adapter_identity) {
        return (
            base.clone(),
            neural_stream_memory_ir_query_core::query::Decision::UseAuthoritative(
                neural_stream_memory_ir_query_core::query::Fallback::ResultMismatch,
            ),
        );
    }
    let Ok(page) =
        neural_stream_memory_ir_query_core::query::scan(plan, observation.records.clone())
    else {
        return (
            base.clone(),
            neural_stream_memory_ir_query_core::query::Decision::UseAuthoritative(
                neural_stream_memory_ir_query_core::query::Fallback::ResultMismatch,
            ),
        );
    };
    debug_assert_eq!(
        page.binding,
        neural_stream_memory_ir_query_core::query::Binding::from_plan(plan)
    );
    debug_assert!(page.records.len() <= usize::from(plan.bounds.page_items));
    let candidate = neural_stream_memory_ir_query_core::query::Candidate {
        kind,
        adapter_identity: observation.adapter_identity,
        binding: observation.binding.clone(),
        page: page.clone(),
    };
    let decision = neural_stream_memory_ir_query_core::query::compare(base, &candidate);
    if matches!(
        decision,
        neural_stream_memory_ir_query_core::query::Decision::UseCandidate(_)
    ) {
        (page, decision)
    } else {
        (base.clone(), decision)
    }
}

pub(super) fn finish<Host>(
    host: &mut Host,
    input: FinishInput<'_>,
) -> Result<Response, super::issue::OperationFailure>
where
    Host: super::ports::ReceiptPort,
{
    let receipt = super::evidence::project(super::evidence::ProjectionInput {
        plan: input.plan,
        page: &input.page,
        authoritative: input.authoritative,
        accelerated: input.accelerated,
        decision: input.decision,
        accelerator_requested: input.accelerator_requested,
    })?;
    host.record(&receipt)?;
    debug_assert!(!receipt.receipt_blake3.is_empty());
    debug_assert_eq!(
        input.page.binding,
        neural_stream_memory_ir_query_core::query::Binding::from_plan(input.plan)
    );
    Ok(Response {
        page: input.page,
        receipt,
    })
}

pub(super) fn validate_authoritative(
    plan: &neural_stream_memory_ir_query_core::query::Plan,
    observation: &super::ports::ScanObservation,
) -> Result<(), super::issue::OperationFailure> {
    let is_binding_exact =
        observation.binding == neural_stream_memory_ir_query_core::query::Binding::from_plan(plan);
    let is_adapter_identified = !is_zero(observation.adapter_identity);
    if !is_binding_exact || !is_adapter_identified || !observation.complete {
        return Err(super::issue::OperationFailure::ObservationMismatch);
    }
    debug_assert!(observation.complete);
    debug_assert!(is_adapter_identified);
    Ok(())
}

pub(super) fn is_zero(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> bool {
    identity.digest_bytes() == [0; 32]
}

/// Unit tests for the query application operation.
///
/// They live beside the module so they run wherever it compiles: the shell
/// itself, and `memory-ir-case-service`, which includes this module by `#[path]`
/// and is the crate that exercises them in the extracted repository, where the
/// shell's private dependencies are unavailable.
#[cfg(test)]
mod flow_tests {
    use neural_stream_memory_ir_contracts_core::contracts::{ArtifactFamily, DomainText};
    use neural_stream_memory_ir_contracts_core::{
        ArtifactId, ArtifactStatus, ContentIdentity, Sensitivity, ValidTime,
    };
    use neural_stream_memory_ir_query_core::query::{
        self, Binding, Bounds, Field, Filters, Kind, Plan, Policy, Record, Request,
    };

    use super::{Response, Source, execute, recall};
    use crate::query::ports::{ReceiptPort, RepositoryPort, ScanObservation};
    use crate::query::{OperationFailure, Receipt, SelectedSource, evidence};

    const fn identity(byte: u8) -> ContentIdentity {
        ContentIdentity::from_digest([byte; 32])
    }

    fn text(value: &str) -> DomainText {
        DomainText::parse("test", value).expect("domain text must validate")
    }

    fn epoch(byte: u8) -> neural_stream_memory_ir_store_core::store::EpochIdentity {
        neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity(byte))
    }

    fn policy() -> Policy {
        Policy {
            identity: identity(40),
            ordering_identity: identity(41),
            max_families: 2,
            max_statuses: 2,
            max_fields: 2,
            max_authority_scopes: 1,
            max_page_items: 4,
            max_total_items: 8,
            max_scan_items: 16,
        }
    }

    fn request() -> Request {
        Request {
            repository_identity: identity(30),
            epoch: epoch(31),
            principal_identity: identity(32),
            authority: query::AuthorityFacts {
                decision_identity: identity(33),
                principal_identity: identity(32),
                can_read: true,
                allowed_scopes: vec![text("task:t")],
                sensitivity_ceiling: Sensitivity::Internal,
                allowed_fields: vec![Field::Identity, Field::Metadata],
                observed_at: 100,
                valid_until: 1_000,
            },
            filters: Filters {
                identity: identity(34),
                families: vec![ArtifactFamily::Episode],
                scope: text("task:t"),
                valid_time: ValidTime {
                    from: Some(0),
                    until: Some(1_000),
                },
                statuses: vec![ArtifactStatus::Active],
                sensitivity_ceiling: Sensitivity::Internal,
                fields: vec![Field::Identity],
            },
            bounds: Bounds {
                page_items: 2,
                total_items: 4,
            },
            policy_identity: identity(40),
            continuation: None,
            current_time: Some(500),
        }
    }

    fn plan() -> Plan {
        query::plan(request(), policy()).expect("request must plan")
    }

    fn record(name: &str, byte: u8) -> Record {
        Record {
            artifact_id: ArtifactId::parse(name).expect("artifact id must validate"),
            content_identity: identity(byte),
            family: ArtifactFamily::Episode,
            scope: text("task:t"),
            valid_time: ValidTime {
                from: Some(10),
                until: Some(900),
            },
            status: ArtifactStatus::Active,
            sensitivity: Sensitivity::Internal,
            available_fields: vec![Field::Identity, Field::Metadata],
        }
    }

    fn records() -> Vec<Record> {
        vec![
            record("episode-a", 50),
            record("episode-b", 51),
            record("episode-c", 52),
        ]
    }

    fn observation(records: Vec<Record>, adapter: u8, complete: bool) -> ScanObservation {
        ScanObservation {
            binding: Binding::from_plan(&plan()),
            records,
            adapter_identity: identity(adapter),
            complete,
        }
    }

    struct Host {
        base: Option<ScanObservation>,
        accelerated: Option<ScanObservation>,
        base_calls: usize,
        accelerator_calls: usize,
        receipts: Vec<Receipt>,
        fail_receipt: bool,
    }

    impl Host {
        fn observing(base: ScanObservation) -> Self {
            Self {
                base: Some(base),
                accelerated: None,
                base_calls: 0,
                accelerator_calls: 0,
                receipts: Vec::new(),
                fail_receipt: false,
            }
        }
    }

    impl RepositoryPort for Host {
        fn authoritative_scan(
            &mut self,
            _plan: &Plan,
        ) -> Result<ScanObservation, OperationFailure> {
            self.base_calls += 1;
            self.base.clone().ok_or(OperationFailure::RepositoryAdapter)
        }

        fn accelerated_scan(
            &mut self,
            _plan: &Plan,
            _kind: Kind,
        ) -> Result<Option<ScanObservation>, OperationFailure> {
            self.accelerator_calls += 1;
            Ok(self.accelerated.clone())
        }
    }

    impl ReceiptPort for Host {
        fn record(&mut self, receipt: &Receipt) -> Result<(), OperationFailure> {
            if self.fail_receipt {
                return Err(OperationFailure::Receipt);
            }
            self.receipts.push(receipt.clone());
            Ok(())
        }
    }

    #[test]
    fn authoritative_page_is_paged_and_receipted() {
        let mut host = Host::observing(observation(records(), 60, true));
        let response: Response = execute(&mut host, request(), policy(), Source::Authoritative)
            .expect("authoritative query must succeed");
        assert_eq!(response.page.records.len(), 2);
        assert!(response.page.truncated);
        assert!(response.page.continuation.is_some());
        assert_eq!(
            response.receipt.selected_source,
            SelectedSource::Authoritative
        );
        assert_eq!(response.receipt.result_items, 2);
        assert_eq!(response.receipt.exclusion_items, 0);
        assert!(response.receipt.has_continuation);
        assert!(!response.receipt.relevance_verified);
        assert_eq!(host.base_calls, 1);
        assert_eq!(host.accelerator_calls, 0);
        assert_eq!(host.receipts.len(), 1);
        assert_eq!(host.receipts[0], response.receipt);
        assert_eq!(
            response.receipt.authoritative_adapter_blake3,
            evidence::identity_hex(identity(60))
        );
    }

    // The scan, not an assertion, refuses an adapter that returns more records
    // than the plan's scan limit: no receipt is recorded, in any build.
    #[test]
    fn oversized_authoritative_scan_is_refused_without_a_receipt() {
        let records = |count: u8| {
            (0..count)
                .map(|index| record(&format!("episode-{index:02}"), 100 + index))
                .collect::<Vec<_>>()
        };
        let mut at_limit = Host::observing(observation(records(16), 60, true));
        let response = execute(&mut at_limit, request(), policy(), Source::Authoritative)
            .expect("a scan at the limit must be paged");
        assert_eq!(response.page.eligible_items, 16);
        assert_eq!(at_limit.receipts.len(), 1);

        let mut over = Host::observing(observation(records(17), 60, true));
        assert_eq!(
            execute(&mut over, request(), policy(), Source::Authoritative),
            Err(OperationFailure::Domain(query::Error::ScanLimitExceeded))
        );
        assert!(over.receipts.is_empty());
    }

    #[test]
    fn unbound_or_incomplete_authoritative_scan_records_nothing() {
        let mut wrong_binding = Host::observing(observation(records(), 60, true));
        wrong_binding.base.as_mut().expect("base").binding.epoch = epoch(99);
        assert_eq!(
            execute(
                &mut wrong_binding,
                request(),
                policy(),
                Source::Authoritative
            ),
            Err(OperationFailure::ObservationMismatch)
        );
        assert!(wrong_binding.receipts.is_empty());

        let mut unbound = Host::observing(observation(records(), 0, true));
        assert_eq!(
            execute(&mut unbound, request(), policy(), Source::Authoritative),
            Err(OperationFailure::ObservationMismatch)
        );
        assert!(unbound.receipts.is_empty());

        let mut incomplete = Host::observing(observation(records(), 60, false));
        assert_eq!(
            execute(&mut incomplete, request(), policy(), Source::Authoritative),
            Err(OperationFailure::ObservationMismatch)
        );
        assert!(incomplete.receipts.is_empty());
    }

    #[test]
    fn accelerator_is_used_only_when_it_reproduces_the_authoritative_page() {
        let mut exact = Host::observing(observation(records(), 60, true));
        exact.accelerated = Some(observation(records(), 61, true));
        let response = execute(&mut exact, request(), policy(), Source::Index)
            .expect("exact accelerator must be admitted");
        assert_eq!(response.receipt.selected_source, SelectedSource::Index);
        assert_eq!(response.receipt.fallback, None);
        assert_eq!(
            response.receipt.accelerator_adapter_blake3,
            Some(evidence::identity_hex(identity(61)))
        );

        let mut partial = Host::observing(observation(records(), 60, true));
        partial.accelerated = Some(observation(vec![record("episode-a", 50)], 61, true));
        let response = execute(&mut partial, request(), policy(), Source::Cache)
            .expect("a refused accelerator still answers authoritatively");
        assert_eq!(
            response.receipt.selected_source,
            SelectedSource::Authoritative
        );
        assert_eq!(response.receipt.fallback, Some("result-mismatch"));
        assert_eq!(response.page.records.len(), 2);

        let mut incomplete = Host::observing(observation(records(), 60, true));
        incomplete.accelerated = Some(observation(records(), 61, false));
        let response = execute(&mut incomplete, request(), policy(), Source::Cache)
            .expect("an incomplete accelerator still answers authoritatively");
        assert_eq!(
            response.receipt.selected_source,
            SelectedSource::Authoritative
        );
        assert_eq!(response.receipt.fallback, Some("result-mismatch"));
        assert_eq!(response.page.records.len(), 2);

        // An accelerator that names no identity is refused and recorded
        // without one: the all-zero digest means absent.
        let mut unidentified = Host::observing(observation(records(), 60, true));
        unidentified.accelerated = Some(observation(records(), 0, true));
        let response = execute(&mut unidentified, request(), policy(), Source::Cache)
            .expect("an unidentified accelerator still answers authoritatively");
        assert_eq!(
            response.receipt.selected_source,
            SelectedSource::Authoritative
        );
        assert_eq!(response.receipt.fallback, Some("result-mismatch"));
        assert_eq!(response.receipt.accelerator_adapter_blake3, None);
        assert_eq!(response.page.records.len(), 2);

        let mut missing = Host::observing(observation(records(), 60, true));
        let response = execute(&mut missing, request(), policy(), Source::Cache)
            .expect("an absent accelerator still answers authoritatively");
        assert_eq!(response.receipt.fallback, Some("accelerator-missing"));
        assert_eq!(missing.accelerator_calls, 1);
    }

    #[test]
    fn recall_uses_the_same_port_and_keeps_the_authorized_filters() {
        let mut host = Host::observing(observation(records(), 60, true));
        let proposal = query::RecallProposal {
            scope: text("task:t"),
            sensitivity_ceiling: Sensitivity::Public,
            fields: vec![Field::Identity],
        };
        let response = recall(&mut host, request(), &proposal, policy(), Source::Cache)
            .expect("narrower recall must be admitted");
        assert_eq!(response.receipt.result_items, 2);
        assert_eq!(response.receipt.fallback, Some("accelerator-missing"));
        assert_eq!(
            response.receipt.filters_blake3,
            evidence::identity_hex(identity(34))
        );
        assert_eq!(host.base_calls, 1);
        assert_eq!(host.receipts.len(), 1);
    }

    // The receipt binds the continuation a request resumes, its identity and
    // boundary, even where resuming leaves the page as it was; a receipt for a
    // request that resumes none serializes no continuation field at all.
    #[test]
    fn receipt_binds_the_resumed_continuation() {
        let resumed = |continuation: u8, boundary: u8, artifact: &str| {
            let mut request = request();
            request.continuation = Some(query::Continuation {
                identity: identity(continuation),
                epoch: epoch(31),
                policy_identity: identity(40),
                filters_identity: identity(34),
                ordering_identity: identity(41),
                last_content_identity: identity(boundary),
                last_artifact_id: ArtifactId::parse(artifact).expect("artifact id must validate"),
            });
            request
        };
        let respond = |request: Request| {
            let plan = query::plan(request.clone(), policy()).expect("request must plan");
            let mut host = Host::observing(ScanObservation {
                binding: Binding::from_plan(&plan),
                records: records(),
                adapter_identity: identity(60),
                complete: true,
            });
            execute(&mut host, request, policy(), Source::Authoritative)
                .expect("query must succeed")
        };

        let fresh = respond(request());
        assert_eq!(fresh.receipt.continuation_blake3, None);
        assert_eq!(fresh.receipt.boundary_content_blake3, None);
        assert_eq!(fresh.receipt.boundary_artifact_id, None);
        let serialized = serde_json::to_value(&fresh.receipt).expect("receipt must serialize");
        for field in [
            "continuation_blake3",
            "boundary_content_blake3",
            "boundary_artifact_id",
        ] {
            assert!(serialized.get(field).is_none(), "{field}");
        }

        let continued = respond(resumed(70, 1, "episode-0"));
        assert_eq!(continued.page.records, fresh.page.records);
        assert_eq!(
            continued.receipt.continuation_blake3,
            Some(evidence::identity_hex(identity(70)))
        );
        assert_eq!(
            continued.receipt.boundary_content_blake3,
            Some(evidence::identity_hex(identity(1)))
        );
        assert_eq!(
            continued.receipt.boundary_artifact_id.as_deref(),
            Some("episode-0")
        );

        let mut receipts = std::collections::BTreeSet::from([
            fresh.receipt.receipt_blake3,
            continued.receipt.receipt_blake3,
        ]);
        assert_eq!(receipts.len(), 2);
        for request in [
            resumed(71, 1, "episode-0"),
            resumed(70, 2, "episode-0"),
            resumed(70, 1, "episode-1"),
        ] {
            let response = respond(request);
            assert_eq!(response.page.records, fresh.page.records);
            assert!(receipts.insert(response.receipt.receipt_blake3));
        }
    }

    // Query execution must return the exact error when durable receipt recording fails.
    #[test]
    fn receipt_recording_failure_is_returned_to_the_query_caller() {
        let mut host = Host::observing(observation(records(), 60, true));
        host.fail_receipt = true;

        assert_eq!(
            execute(&mut host, request(), policy(), Source::Authoritative),
            Err(OperationFailure::Receipt)
        );
        assert!(host.receipts.is_empty());
    }
}
