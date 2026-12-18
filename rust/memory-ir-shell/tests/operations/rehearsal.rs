use neural_stream_memory_ir_contracts_core::ContentIdentity;
use neural_stream_memory_ir_core::operations as core_operations;
use neural_stream_memory_ir_shell::materialization::PortFailure;
use neural_stream_memory_ir_shell::operations as shell_operations;
use neural_stream_memory_ir_shell::recovery as shell_recovery;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const CONTROL_IDS: [&str; 19] = [
    "missing-writer",
    "model-signing-authority",
    "identity-drift",
    "stale-policy",
    "stale-revocation",
    "unknown-revocation",
    "key-loss",
    "infrastructure-object",
    "canary-regression",
    "unverified-predecessor",
    "secret-log",
    "payload-log",
    "secret-log-fixture-absent",
    "unauthorized-operator",
    "conflicting-retry",
    "failed-fencing",
    "failed-restore",
    "rollback-interruption",
    "runbook-plan-unobserved",
];

// r[verify memory_operations.tests]
// r[verify memory_operations.receipt]
#[test]
fn campaign_passes_every_control_and_is_deterministic() -> TestResult {
    let campaign = neural_stream_memory_ir_shell::operations::evaluate()?;
    let ids: Vec<&str> = campaign.controls.iter().map(|row| row.id).collect();
    assert_eq!(ids, CONTROL_IDS);
    let failed: Vec<&str> = campaign
        .controls
        .iter()
        .filter(|row| !row.passed)
        .map(|row| row.id)
        .collect();
    assert!(failed.is_empty(), "failed controls: {failed:?}");
    assert_eq!(campaign.coverage.missing, None);
    assert_eq!(campaign.coverage.required.len(), 11);
    assert!(campaign.indicators.breaches.is_empty());
    assert_eq!(
        campaign.verdict,
        neural_stream_memory_ir_shell::operations::VERIFIED
    );
    assert!(campaign.all_passed);
    assert_eq!(
        neural_stream_memory_ir_shell::operations::evaluate()?,
        campaign
    );
    Ok(())
}

// r[verify memory_operations.incidents]
#[test]
fn positive_drills_execute_every_action_through_observed_ports() -> TestResult {
    let campaign = neural_stream_memory_ir_shell::operations::evaluate()?;
    let actions: Vec<&str> = campaign
        .incidents
        .iter()
        .map(|row| row.action.as_str())
        .collect();
    assert_eq!(
        actions,
        [
            "Quarantine",
            "FenceWriter",
            "DisableRoute",
            "RevokeKey",
            "Restore",
            "Rollback",
            "ExportEvidence"
        ]
    );
    assert!(
        campaign
            .incidents
            .iter()
            .all(|row| row.standing == "Executed")
    );
    let details: Vec<&str> = campaign
        .incidents
        .iter()
        .map(|row| row.detail.as_str())
        .collect();
    assert!(details.contains(&"recovery=RestorePublished;publications=1"));
    assert!(details.contains(&"post_revocation=Denied(KeyRevoked);unsigned=true"));
    assert!(details.contains(&"active_is_predecessor=true;serving=true"));
    Ok(())
}

// Pins the retained evidence-bundle count in its incident row.
// r[verify memory_operations.incidents]
#[test]
fn exported_bundle_is_retained_in_the_incident_row() -> TestResult {
    let campaign = neural_stream_memory_ir_shell::operations::evaluate()?;
    let export = campaign
        .incidents
        .iter()
        .find(|row| row.action == "ExportEvidence")
        .ok_or("missing evidence-export incident")?;
    assert_eq!(export.detail, "bundles=1");
    assert_eq!(export.standing, "Executed");
    Ok(())
}

// r[verify memory_operations.receipt]
#[test]
fn receipt_is_self_bound_and_scoped_to_the_observed_cohort() -> TestResult {
    let campaign = neural_stream_memory_ir_shell::operations::evaluate()?;
    let receipt = &campaign.receipt;
    let mut blank = receipt.clone();
    blank.receipt_blake3 = String::new();
    assert_eq!(
        neural_stream_memory_ir_shell::operations::digest(&blank)?,
        receipt.receipt_blake3
    );
    assert_eq!(receipt.cohort_blake3, campaign.positive.cohort_blake3);
    assert!(!receipt.is_availability_claimed);
    assert!(!receipt.is_slo_claimed);
    assert!(!receipt.is_key_custody_claimed);
    assert!(!receipt.is_outside_effect_reversal_claimed);
    assert!(!campaign.indicators.is_slo_claimed);
    assert!(!campaign.positive.is_key_material_held);
    assert_eq!(
        receipt.non_claims,
        neural_stream_memory_ir_shell::operations::NON_CLAIMS.to_vec()
    );
    Ok(())
}

// r[verify memory_operations.observability]
#[test]
fn exported_trace_carries_no_credential_span() -> TestResult {
    let campaign = neural_stream_memory_ir_shell::operations::evaluate()?;
    let trace = campaign
        .positive
        .exports
        .iter()
        .find(|row| row.signal == "Trace")
        .ok_or("trace export")?;
    assert_eq!(trace.redacted_field_count, 1);
    assert_eq!(trace.field_count, 2);
    assert_eq!(trace.record_bytes, 96);
    assert_eq!(campaign.positive.exports.len(), 4);
    Ok(())
}

fn id(byte: u8) -> ContentIdentity {
    super::boundary::id(byte)
}

fn action_request(
    action: core_operations::Action,
    subject: ContentIdentity,
) -> core_operations::ActionRequest {
    core_operations::ActionRequest {
        action,
        subject,
        operator: id(0x40),
        role: core_operations::Role::Responder,
        reason: id(0xd1),
        idempotency: id(0xd2),
        authority_epoch: id(0x90),
    }
}

fn action_plan(
    action: core_operations::Action,
    subject: ContentIdentity,
) -> core_operations::ActionPlan {
    core_operations::ActionPlan {
        request: action_request(action, subject),
        is_replay: false,
    }
}

fn desk(action: core_operations::Action) -> shell_operations::Desk {
    shell_operations::Desk {
        capabilities: vec![core_operations::Capability {
            operator: id(0x40),
            role: core_operations::Role::Responder,
            action,
        }],
        authority_epoch: id(0x90),
    }
}

fn record(field_sizes: &[u32]) -> core_operations::Record {
    core_operations::Record {
        signal: core_operations::Signal::Log,
        service: core_operations::Service::Signer,
        receipt: id(0xd0),
        fields: field_sizes
            .iter()
            .enumerate()
            .map(|(index, length_bytes)| core_operations::Field {
                name: id(u8::try_from(index + 1).expect("small fixture field index")),
                sensitivity: core_operations::Sensitivity::Operational,
                length_bytes: *length_bytes,
            })
            .collect(),
    }
}

const EXPORT_BOUNDS: core_operations::Bounds = core_operations::Bounds {
    max_field_count: 8,
    max_record_bytes: 512,
};

fn valid_restore_request() -> shell_recovery::RestoreRequest {
    let epoch = neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(id(0x31));
    shell_recovery::RestoreRequest {
        retry: shell_recovery::Retry {
            idempotency_identity: id(0xa5),
            request_identity: id(0xa6),
        },
        restore_identity: neural_stream_memory_ir_core::recovery::RestoreIdentity::from_content(
            id(0x81),
        ),
        backup_identity: neural_stream_memory_ir_core::recovery::BackupIdentity::from_content(id(
            0x21,
        )),
        binding: neural_stream_memory_ir_core::recovery::EpochBinding {
            epoch,
            parent: None,
            content_identity: id(0x11),
            graph_identity: id(0x12),
            history_identity: id(0x13),
        },
        policy_identity: id(0x41),
        authority: Some(neural_stream_memory_ir_core::recovery::AuthorityFacts {
            decision_identity: id(0x51),
            can_transition_role: false,
            can_publish_restore: true,
            observed_at: 2_000,
            valid_until: 9_000,
        }),
        current_time: Some(4_000),
        observation: neural_stream_memory_ir_core::recovery::RestoreObservation {
            point: neural_stream_memory_ir_core::recovery::PointObservation {
                lost_from: neural_stream_memory_ir_core::recovery::EpochPosition {
                    epoch,
                    sequence: 7,
                },
                restored_to: neural_stream_memory_ir_core::recovery::EpochPosition {
                    epoch,
                    sequence: 5,
                },
            },
            clock: Some(neural_stream_memory_ir_core::recovery::ClockWindow {
                started_at: 3_900,
                finished_at: 4_004,
            }),
        },
        adapter_identity: "fake.operations.restore".to_string(),
        fault: None,
    }
}

// Pins receipt-port failure propagation, before the action's port runs,
// instead of settling an unrecorded action.
// r[verify memory_operations.incidents]
#[test]
fn receipt_record_failure_is_returned_to_the_caller() -> TestResult {
    struct RejectingLedger;

    impl shell_operations::ReceiptPort for RejectingLedger {
        fn admitted(&mut self) -> Result<Vec<core_operations::ActionRequest>, PortFailure> {
            Ok(Vec::new())
        }

        fn record(
            &mut self,
            _request: &core_operations::ActionRequest,
            _receipt: &shell_operations::ActionReceipt,
        ) -> Result<(), PortFailure> {
            Err(PortFailure::Unavailable)
        }
    }

    let request = action_request(core_operations::Action::Quarantine, id(0xd3));
    let mut console = shell_operations::Console {
        is_completion_observed: true,
        handed_count: 0,
    };
    let mut ledger = RejectingLedger;
    assert_eq!(
        shell_operations::act(&desk(request.action), &request, &mut console, &mut ledger),
        Err(shell_operations::Error::Port(PortFailure::Unavailable))
    );
    assert_eq!(console.handed_count, 0);
    Ok(())
}

// Pins the one-shot receipt's non-replay field on its first execution.
// r[verify memory_operations.receipt]
#[test]
fn first_execution_receipt_is_not_marked_as_a_replay() -> TestResult {
    let request = action_request(core_operations::Action::Quarantine, id(0xd3));
    let mut console = shell_operations::Console {
        is_completion_observed: true,
        handed_count: 0,
    };
    let mut ledger = shell_operations::Ledger::default();
    let acted = shell_operations::act(&desk(request.action), &request, &mut console, &mut ledger)?;
    let shell_operations::Acted::Settled { standing, receipt } = acted else {
        panic!("first action was not settled: {acted:?}");
    };
    assert_eq!(standing, core_operations::Standing::Executed);
    assert!(!receipt.is_replay);
    let standings: Vec<&str> = ledger
        .entries
        .iter()
        .map(|entry| entry.1.standing.as_str())
        .collect();
    assert_eq!(standings, ["Planned", "Executed"]);
    assert!(ledger.entries.iter().all(|entry| !entry.1.is_replay));
    assert_eq!(
        ledger.entries.last().map(|entry| &entry.1),
        Some(receipt.as_ref())
    );
    Ok(())
}

/// The fake ledger, except that the chosen `record` calls fail.
struct FlakyLedger {
    ledger: shell_operations::Ledger,
    record_calls: usize,
    failing_calls: &'static [usize],
}

impl FlakyLedger {
    fn failing(failing_calls: &'static [usize]) -> Self {
        Self {
            ledger: shell_operations::Ledger::default(),
            record_calls: 0,
            failing_calls,
        }
    }

    fn standings(&self) -> Vec<String> {
        self.ledger
            .entries
            .iter()
            .map(|entry| entry.1.standing.clone())
            .collect()
    }
}

impl shell_operations::ReceiptPort for FlakyLedger {
    fn admitted(&mut self) -> Result<Vec<core_operations::ActionRequest>, PortFailure> {
        shell_operations::ReceiptPort::admitted(&mut self.ledger)
    }

    fn record(
        &mut self,
        request: &core_operations::ActionRequest,
        receipt: &shell_operations::ActionReceipt,
    ) -> Result<(), PortFailure> {
        self.record_calls += 1;
        if self.failing_calls.contains(&self.record_calls) {
            return Err(PortFailure::Unavailable);
        }
        shell_operations::ReceiptPort::record(&mut self.ledger, request, receipt)
    }
}

/// An incident port whose external effects a test can count.
trait Incident: shell_operations::OperatorActionPort + Clone {
    /// Quarantined subjects, exported bundles, or one for a disabled canary.
    fn effects(&self) -> usize;
}

impl Incident for shell_operations::Writer {
    fn effects(&self) -> usize {
        self.quarantined.len()
    }
}

impl Incident for shell_operations::Collector {
    fn effects(&self) -> usize {
        self.bundles.len()
    }
}

impl Incident for shell_operations::Switchboard {
    fn effects(&self) -> usize {
        usize::from(self.routes.canary.is_none())
    }
}

/// An incident port that counts every plan handed to it.
struct Counted<P> {
    port: P,
    executions: u32,
}

impl<P: shell_operations::OperatorActionPort> shell_operations::OperatorActionPort for Counted<P> {
    fn execute(
        &mut self,
        plan: &core_operations::ActionPlan,
    ) -> Result<Option<core_operations::Execution>, PortFailure> {
        self.executions += 1;
        self.port.execute(plan)
    }
}

fn quarantine() -> (core_operations::ActionRequest, shell_operations::Writer) {
    (
        action_request(core_operations::Action::Quarantine, id(0xd3)),
        shell_operations::Writer::default(),
    )
}

fn evidence_export() -> (core_operations::ActionRequest, shell_operations::Collector) {
    (
        action_request(core_operations::Action::ExportEvidence, id(0xd4)),
        shell_operations::Collector::default(),
    )
}

fn route_disablement() -> (
    core_operations::ActionRequest,
    shell_operations::Switchboard,
) {
    let canary = id(0xd5);
    (
        action_request(core_operations::Action::DisableRoute, canary),
        shell_operations::Switchboard {
            routes: core_operations::Routes {
                active: id(0xd6),
                canary: Some(canary),
                is_serving: true,
            },
            canaries: Vec::new(),
            is_switch_interrupted: false,
            switch_count: 0,
        },
    )
}

/// What one incident's calls returned, ran, and left in the ledger.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Trace {
    results: Vec<String>,
    executions: u32,
    effects: usize,
    standings: Vec<String>,
}

impl Trace {
    fn once(results: &[&str]) -> Self {
        Self {
            results: results.iter().map(ToString::to_string).collect(),
            executions: 1,
            effects: 1,
            standings: vec!["Planned".to_string(), "Executed".to_string()],
        }
    }
}

fn label(acted: &Result<shell_operations::Acted, shell_operations::Error>) -> String {
    match acted {
        Ok(shell_operations::Acted::Settled { standing, .. }) => format!("Settled({standing:?})"),
        Ok(other) => format!("{other:?}"),
        Err(error) => format!("Err({error:?})"),
    }
}

/// Act on one incident, then retry the same request, with the chosen
/// receipt writes failing.
fn act_and_retry<P: Incident>(
    failing_calls: &'static [usize],
    (request, port): (core_operations::ActionRequest, P),
) -> Trace {
    let desk = desk(request.action);
    let mut port = Counted {
        port,
        executions: 0,
    };
    let mut ledger = FlakyLedger::failing(failing_calls);
    let first = shell_operations::act(&desk, &request, &mut port, &mut ledger);
    let retry = shell_operations::act(&desk, &request, &mut port, &mut ledger);
    Trace {
        results: vec![label(&first), label(&retry)],
        executions: port.executions,
        effects: port.port.effects(),
        standings: ledger.standings(),
    }
}

// With every receipt write succeeding, each action runs once and an identical
// retry is replayed.
// r[verify memory_operations.incidents]
#[test]
fn recorded_actions_run_once_and_replay() {
    assert_eq!(
        [
            act_and_retry(&[], quarantine()),
            act_and_retry(&[], evidence_export()),
            act_and_retry(&[], route_disablement()),
        ],
        [
            Trace::once(&["Settled(Executed)", "Replayed"]),
            Trace::once(&["Settled(Executed)", "Replayed"]),
            Trace::once(&["Settled(Executed)", "Replayed"]),
        ]
    );
}

// A failed first receipt write leaves no effect behind, so the retry runs each
// action exactly once and records its settled receipt.
// r[verify memory_operations.incidents]
#[test]
fn failed_first_receipt_write_never_repeats_an_action() {
    assert_eq!(
        [
            act_and_retry(&[1], quarantine()),
            act_and_retry(&[1], evidence_export()),
            act_and_retry(&[1], route_disablement()),
        ],
        [
            Trace::once(&["Err(Port(Unavailable))", "Settled(Executed)"]),
            Trace::once(&["Err(Port(Unavailable))", "Settled(Executed)"]),
            Trace::once(&["Err(Port(Unavailable))", "Settled(Executed)"]),
        ]
    );
}

/// Act on one incident with its settled receipt write failing, retry the
/// request, then record the returned receipt, whose first write fails too.
fn record_settled_after_failure<P: Incident>(
    (request, port): (core_operations::ActionRequest, P),
) -> Result<Trace, String> {
    let desk = desk(request.action);
    let control = shell_operations::act(
        &desk,
        &request,
        &mut port.clone(),
        &mut shell_operations::Ledger::default(),
    );
    let Ok(shell_operations::Acted::Settled {
        receipt: recorded, ..
    }) = control
    else {
        return Err(format!("control was not settled: {control:?}"));
    };
    let mut port = Counted {
        port,
        executions: 0,
    };
    let mut ledger = FlakyLedger::failing(&[2, 3]);
    let first = shell_operations::act(&desk, &request, &mut port, &mut ledger);
    let Err(shell_operations::Error::ReceiptUnrecorded(unrecorded)) = first else {
        return Err(format!("settled receipt was not returned: {first:?}"));
    };
    assert_eq!(*unrecorded.request(), request);
    assert_eq!(unrecorded.standing(), core_operations::Standing::Executed);
    assert_eq!(*unrecorded.receipt(), *recorded);
    assert_eq!(ledger.standings(), ["Planned"]);
    let retry = shell_operations::act(&desk, &request, &mut port, &mut ledger);
    assert_eq!(
        shell_operations::record_settled(&mut ledger, (*unrecorded).clone()),
        Err(shell_operations::Error::ReceiptUnrecorded(
            unrecorded.clone()
        ))
    );
    let settled = shell_operations::record_settled(&mut ledger, (*unrecorded).clone());
    assert_eq!(
        settled,
        Ok(shell_operations::Acted::Settled {
            standing: core_operations::Standing::Executed,
            receipt: recorded.clone(),
        })
    );
    assert_eq!(ledger.ledger.entries.last(), Some(&(request, *recorded)));
    let replayed = shell_operations::act(&desk, &request, &mut port, &mut ledger);
    Ok(Trace {
        results: vec![label(&retry), label(&settled), label(&replayed)],
        executions: port.executions,
        effects: port.port.effects(),
        standings: ledger.standings(),
    })
}

// A settled receipt write that fails after the port ran returns the receipt
// a recorded call would have written: the retry is replayed without running
// the port, and record_settled records the returned receipt. Each action
// runs exactly once.
// r[verify memory_operations.incidents]
#[test]
fn failed_settled_receipt_write_returns_the_receipt() -> TestResult {
    assert_eq!(
        [
            record_settled_after_failure(quarantine())?,
            record_settled_after_failure(evidence_export())?,
            record_settled_after_failure(route_disablement())?,
        ],
        [
            Trace::once(&["Replayed", "Settled(Executed)", "Replayed"]),
            Trace::once(&["Replayed", "Settled(Executed)", "Replayed"]),
            Trace::once(&["Replayed", "Settled(Executed)", "Replayed"]),
        ]
    );
    Ok(())
}

// Pins acceptance when cumulative exported bytes equal the ceiling.
// r[verify memory_operations.observability]
#[test]
fn export_byte_ceiling_is_inclusive() -> TestResult {
    let mut root = super::boundary::root()?;
    let boundary_record = record(&[256]);
    let expected = core_operations::admit_record(&boundary_record, EXPORT_BOUNDS)
        .expect("record exactly at per-record bound is admitted");
    let emitted = shell_operations::emit(&mut root, &boundary_record, EXPORT_BOUNDS)?;
    assert_eq!(expected.record_bytes, 256);
    assert_eq!(
        emitted,
        shell_operations::Emitted::Exported(expected.clone())
    );
    assert_eq!(root.adapters.collector.exports, [expected]);
    Ok(())
}

// Pins saturating accumulation across prior exports and the new record.
// r[verify memory_operations.observability]
#[test]
fn export_budget_accumulates_existing_and_new_bytes() -> TestResult {
    let mut root = super::boundary::root()?;
    let previous = core_operations::admit_record(&record(&[250]), EXPORT_BOUNDS)
        .expect("prior export is valid");
    root.adapters.collector.exports.push(previous);
    let emitted = shell_operations::emit(&mut root, &record(&[10]), EXPORT_BOUNDS)?;
    assert_eq!(emitted, shell_operations::Emitted::CeilingReached);
    assert_eq!(root.adapters.collector.exports.len(), 1);
    Ok(())
}

// Pins exact fixture-clock ages and the reviewed ppm and millisecond scales.
// r[verify memory_operations.receipt]
#[test]
fn measured_sample_binds_every_reviewed_clock_and_scale_constant() -> TestResult {
    let campaign = shell_operations::evaluate()?;
    assert_eq!(
        campaign.indicators.measured,
        shell_operations::SampleRow {
            availability_ppm: 1_000_000,
            latency_ms: 57,
            queue_age_ms: 1_200,
            repository_lag_ms: 300,
            backup_age_ms: 6_000,
            revocation_age_ms: 500,
            error_count: 0,
            recovery_ms: 104_000,
        }
    );
    Ok(())
}

fn fixture_identity(domain: &str, label: &str) -> ContentIdentity {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"neural-stream.memory-operations.fixture.v1\0");
    hasher.update(domain.as_bytes());
    hasher.update(&[0]);
    hasher.update(label.as_bytes());
    ContentIdentity::from_digest(*hasher.finalize().as_bytes())
}

fn expected_receipt(
    action: &str,
    role: &str,
    operator: u8,
    subject: ContentIdentity,
) -> Result<shell_operations::ActionReceipt, shell_operations::Error> {
    let subject_blake3 = shell_operations::hex(subject);
    let mut receipt = shell_operations::ActionReceipt {
        action: action.to_string(),
        role: role.to_string(),
        subject_blake3: subject_blake3.clone(),
        operator_blake3: shell_operations::hex(id(operator)),
        reason_blake3: shell_operations::hex(fixture_identity("reason", action)),
        idempotency_blake3: shell_operations::hex(fixture_identity(
            "idempotency",
            &format!("{action}/{subject_blake3}"),
        )),
        authority_epoch_blake3: shell_operations::hex(id(0x90)),
        standing: "Executed".to_string(),
        is_replay: false,
        receipt_blake3: String::new(),
    };
    receipt.receipt_blake3 = shell_operations::digest(&receipt)?;
    Ok(receipt)
}

// Pins the operator identity and role bound into recovery and custody receipts.
// r[verify memory_operations.receipt]
#[test]
fn incident_receipts_bind_recovery_and_custody_roles() -> TestResult {
    let campaign = shell_operations::evaluate()?;
    let writer = neural_stream_memory_ir_core::recovery::WriterIdentity::from_content(id(0x63));
    let expected = [
        (
            "FenceWriter",
            "RecoveryOperator",
            0x43,
            writer.content_identity(),
        ),
        ("Restore", "RecoveryOperator", 0x43, id(0x21)),
        ("RevokeKey", "KeyCustodian", 0x42, id(0x72)),
    ];
    for (action, role, operator, subject) in expected {
        let row = campaign
            .incidents
            .iter()
            .find(|row| row.action == action)
            .ok_or_else(|| format!("missing {action} incident"))?;
        let receipt = expected_receipt(action, role, operator, subject)?;
        assert_eq!(row.receipt_blake3, receipt.receipt_blake3, "{action} role");
    }
    Ok(())
}

// Pins the exact recovery incident subset bound by the campaign receipt.
// r[verify memory_operations.receipt]
#[test]
fn recovery_receipt_commits_only_fencing_and_restore_incidents() -> TestResult {
    let campaign = shell_operations::evaluate()?;
    let recovery_incidents: Vec<_> = campaign
        .incidents
        .iter()
        .filter(|row| matches!(row.action.as_str(), "FenceWriter" | "Restore"))
        .collect();
    let actions: Vec<&str> = recovery_incidents
        .iter()
        .map(|row| row.action.as_str())
        .collect();
    assert_eq!(actions, ["FenceWriter", "Restore"]);
    assert_eq!(
        campaign.receipt.recovery_blake3,
        shell_operations::digest(&recovery_incidents)?
    );
    Ok(())
}

// Pins the port-specific requirement label on the infrastructure control.
// r[verify memory_operations.ports]
#[test]
fn infrastructure_control_names_the_port_requirement() -> TestResult {
    let campaign = shell_operations::evaluate()?;
    let row = campaign
        .controls
        .iter()
        .find(|row| row.id == "infrastructure-object")
        .ok_or("missing infrastructure-object control")?;
    assert_eq!(row.requirement, "memory_operations.ports");
    assert_eq!(row.expected, "InfrastructureValue");
    assert_eq!(row.observed, "InfrastructureValue");
    assert!(row.passed);
    Ok(())
}

// Pins serving state in the route returned for admitted traffic.
// r[verify memory_operations.rollout]
#[test]
fn admitted_traffic_reports_the_observed_serving_route() -> TestResult {
    let release = id(0xb1);
    let predecessor = id(0xb0);
    let cohort = id(0xc0);
    let mut root = super::boundary::root()?;
    root.adapters
        .switchboard
        .canaries
        .push(core_operations::Canary {
            release,
            cohort,
            results: core_operations::GATES
                .iter()
                .map(|gate| core_operations::GateResult {
                    gate: *gate,
                    is_passed: true,
                })
                .collect(),
            throughput_delta_ppm: 20_000,
        });
    let expanded = shell_operations::expand(
        &mut root,
        &shell_operations::Candidate {
            release: core_operations::Release {
                kind: core_operations::ReleaseKind::Policy,
                identity: release,
                predecessor,
            },
            frozen_cohort: cohort,
            predecessor: core_operations::Predecessor {
                identity: predecessor,
                is_verified: true,
            },
            is_authority_current: true,
            is_recovery_ready: true,
        },
    )?;
    assert_eq!(
        expanded.decision,
        Ok(core_operations::Traffic {
            release,
            predecessor
        })
    );
    assert_eq!(
        expanded.routes,
        core_operations::Routes {
            active: release,
            canary: None,
            is_serving: true,
        }
    );
    Ok(())
}

// Pins fencing refusal before the recovery port runs for another action.
// r[verify memory_operations.incidents]
#[test]
fn fencing_bridge_refuses_a_different_action() {
    let writer = neural_stream_memory_ir_core::recovery::WriterIdentity::from_content(id(0x63));
    let mut fencer = shell_operations::Fencer {
        is_fence_observed: true,
        request_count: 0,
    };
    let mut action = shell_operations::FencingAction {
        fencer: &mut fencer,
        writer,
        observation: None,
    };
    assert_eq!(
        shell_operations::OperatorActionPort::execute(
            &mut action,
            &action_plan(
                core_operations::Action::Quarantine,
                writer.content_identity()
            )
        ),
        Err(PortFailure::MissingCapability)
    );
    assert_eq!(action.observation, None);
    assert_eq!(fencer.request_count, 0);
}

// Pins retention of the writer observation used to settle fencing.
// r[verify memory_operations.incidents]
#[test]
fn fencing_bridge_retains_the_observed_writer_fact() {
    let writer = neural_stream_memory_ir_core::recovery::WriterIdentity::from_content(id(0x63));
    let mut fencer = shell_operations::Fencer {
        is_fence_observed: true,
        request_count: 0,
    };
    let mut action = shell_operations::FencingAction {
        fencer: &mut fencer,
        writer,
        observation: None,
    };
    assert_eq!(
        shell_operations::OperatorActionPort::execute(
            &mut action,
            &action_plan(
                core_operations::Action::FenceWriter,
                writer.content_identity()
            )
        ),
        Ok(Some(core_operations::Execution {
            idempotency: id(0xd2),
            is_succeeded: true,
        }))
    );
    assert_eq!(
        action.observation.as_ref().map(|row| row.writer),
        Some(writer)
    );
    assert_eq!(
        action.observation.as_ref().map(|row| row.is_fenced),
        Some(true)
    );
    assert_eq!(fencer.request_count, 1);
}

// Pins fencing refusal before the recovery port runs for a subject other
// than its writer.
// r[verify memory_operations.incidents]
#[test]
fn fencing_bridge_refuses_a_different_subject() {
    let writer = neural_stream_memory_ir_core::recovery::WriterIdentity::from_content(id(0x63));
    for subject in [id(0xd3), id(0x21)] {
        let mut fencer = shell_operations::Fencer {
            is_fence_observed: true,
            request_count: 0,
        };
        let mut action = shell_operations::FencingAction {
            fencer: &mut fencer,
            writer,
            observation: None,
        };
        assert_eq!(
            shell_operations::OperatorActionPort::execute(
                &mut action,
                &action_plan(core_operations::Action::FenceWriter, subject)
            ),
            Err(PortFailure::MissingCapability)
        );
        assert_eq!(action.observation, None);
        assert_eq!(fencer.request_count, 0);
    }
}

// Pins restore refusal before staging for another action.
// r[verify memory_operations.incidents]
#[test]
fn restore_bridge_refuses_a_different_action() {
    let mut restorer = shell_operations::Restorer::completing();
    let mut action = shell_operations::RestoreAction {
        restorer: &mut restorer,
        request: valid_restore_request(),
        receipt: None,
        unrecorded: None,
    };
    assert_eq!(
        shell_operations::OperatorActionPort::execute(
            &mut action,
            &action_plan(core_operations::Action::Quarantine, id(0x21))
        ),
        Err(PortFailure::MissingCapability)
    );
    assert_eq!(action.receipt, None);
}

// Pins restore refusal before staging for a subject other than the restored
// backup, including the request's own restore identity.
// r[verify memory_operations.incidents]
#[test]
fn restore_bridge_refuses_a_different_subject() {
    for subject in [id(0xd3), id(0x81)] {
        let mut restorer = shell_operations::Restorer::completing();
        let mut action = shell_operations::RestoreAction {
            restorer: &mut restorer,
            request: valid_restore_request(),
            receipt: None,
            unrecorded: None,
        };
        assert_eq!(
            shell_operations::OperatorActionPort::execute(
                &mut action,
                &action_plan(core_operations::Action::Restore, subject)
            ),
            Err(PortFailure::MissingCapability)
        );
        assert_eq!(action.receipt, None);
        assert_eq!(restorer.publication_count, 0);
        assert_eq!(restorer.active_epoch, None);
        assert!(restorer.receipts.is_empty());
    }
}

// Pins the published epoch and exact recovery receipt retained by the fake.
// r[verify memory_operations.incidents]
#[test]
fn restore_publication_and_receipt_are_retained_by_the_fake() -> TestResult {
    let request = valid_restore_request();
    let epoch = request.binding.epoch;
    let idempotency = request.retry.idempotency_identity;
    let mut restorer = shell_operations::Restorer::completing();
    let receipt;
    {
        let mut action = shell_operations::RestoreAction {
            restorer: &mut restorer,
            request,
            receipt: None,
            unrecorded: None,
        };
        assert_eq!(
            shell_operations::OperatorActionPort::execute(
                &mut action,
                &action_plan(core_operations::Action::Restore, id(0x21))
            ),
            Ok(Some(core_operations::Execution {
                idempotency: id(0xd2),
                is_succeeded: true,
            }))
        );
        receipt = action.receipt.clone().expect("restore receipt is observed");
    }
    assert_eq!(receipt.status, shell_recovery::Status::RestorePublished);
    assert_eq!(restorer.publication_count, 1);
    assert_eq!(restorer.active_epoch, Some(epoch));
    assert_eq!(restorer.receipts.as_slice(), std::slice::from_ref(&receipt));
    assert_eq!(
        shell_recovery::ReceiptPort::prior_receipt(&mut restorer, idempotency).unwrap(),
        Some(receipt)
    );
    Ok(())
}

// A restore whose recovery receipt write fails has already published. The
// bridge records the carried receipt instead of dropping it, so the action
// settles Executed with one publication and its receipt recorded once.
// r[verify memory_operations.incidents]
#[test]
fn restore_bridge_records_a_receipt_whose_first_write_fails() -> TestResult {
    let request = valid_restore_request();
    let epoch = request.binding.epoch;
    let idempotency = request.retry.idempotency_identity;
    let mut restorer = shell_operations::Restorer::completing();
    restorer.failing_record_count = 1;
    let incident = action_request(core_operations::Action::Restore, id(0x21));
    let mut ledger = shell_operations::Ledger::default();
    let receipt;
    {
        let mut action = shell_operations::RestoreAction {
            restorer: &mut restorer,
            request,
            receipt: None,
            unrecorded: None,
        };
        let acted =
            shell_operations::act(&desk(incident.action), &incident, &mut action, &mut ledger)?;
        assert_eq!(acted.standing(), Some(core_operations::Standing::Executed));
        assert!(action.unrecorded.is_none());
        receipt = action
            .receipt
            .clone()
            .ok_or("the restore receipt is recorded")?;
    }
    assert_eq!(receipt.status, shell_recovery::Status::RestorePublished);
    assert_eq!(restorer.failing_record_count, 0);
    assert_eq!(restorer.publication_count, 1);
    assert_eq!(restorer.active_epoch, Some(epoch));
    assert_eq!(restorer.receipts.as_slice(), std::slice::from_ref(&receipt));
    assert_eq!(
        shell_recovery::ReceiptPort::prior_receipt(&mut restorer, idempotency).unwrap(),
        Some(receipt)
    );
    let standings: Vec<&str> = ledger
        .entries
        .iter()
        .map(|entry| entry.1.standing.as_str())
        .collect();
    assert_eq!(standings, ["Planned", "Executed"]);
    Ok(())
}

// When the carried receipt cannot be recorded either, the bridge keeps it
// for recovery::record_unrecorded and the action stays a plan. Recording the
// kept receipt then publishes nothing more.
// r[verify memory_operations.incidents]
#[test]
fn restore_bridge_keeps_a_receipt_it_cannot_record() -> TestResult {
    let mut restorer = shell_operations::Restorer::completing();
    restorer.failing_record_count = 2;
    let incident = action_request(core_operations::Action::Restore, id(0x21));
    let mut ledger = shell_operations::Ledger::default();
    let kept;
    {
        let mut action = shell_operations::RestoreAction {
            restorer: &mut restorer,
            request: valid_restore_request(),
            receipt: None,
            unrecorded: None,
        };
        let acted =
            shell_operations::act(&desk(incident.action), &incident, &mut action, &mut ledger)?;
        assert_eq!(acted.standing(), Some(core_operations::Standing::Planned));
        assert_eq!(action.receipt, None);
        kept = action
            .unrecorded
            .take()
            .ok_or("the unrecorded restore receipt is kept")?;
    }
    assert_eq!(
        kept.receipt().status,
        shell_recovery::Status::RestorePublished
    );
    assert_eq!(restorer.failing_record_count, 0);
    assert_eq!(restorer.publication_count, 1);
    assert!(restorer.receipts.is_empty());
    assert_eq!(ledger.entries.len(), 1);
    let receipt = kept.receipt().clone();
    assert_eq!(
        shell_recovery::record_unrecorded(&mut restorer, kept)?,
        shell_recovery::Outcome::Observed(Box::new(receipt.clone()))
    );
    assert_eq!(restorer.publication_count, 1);
    assert_eq!(restorer.receipts, [receipt]);
    Ok(())
}

// A receipt the bridge kept is recorded by its next call before anything
// runs: a second Restore request, under another idempotency key, settles
// Executed from the kept receipt and never stages or publishes again.
// r[verify memory_operations.incidents]
#[test]
fn restore_bridge_records_a_kept_receipt_before_restoring_again() -> TestResult {
    let mut restorer = shell_operations::Restorer::completing();
    restorer.failing_record_count = 2;
    let first = action_request(core_operations::Action::Restore, id(0x21));
    let second = core_operations::ActionRequest {
        idempotency: id(0xd5),
        ..first
    };
    let mut ledger = shell_operations::Ledger::default();
    let kept;
    {
        let mut action = shell_operations::RestoreAction {
            restorer: &mut restorer,
            request: valid_restore_request(),
            receipt: None,
            unrecorded: None,
        };
        let acted = shell_operations::act(&desk(first.action), &first, &mut action, &mut ledger)?;
        assert_eq!(acted.standing(), Some(core_operations::Standing::Planned));
        kept = action
            .unrecorded
            .as_ref()
            .ok_or("the unrecorded restore receipt is kept")?
            .receipt()
            .clone();
        let acted = shell_operations::act(&desk(second.action), &second, &mut action, &mut ledger)?;
        assert_eq!(acted.standing(), Some(core_operations::Standing::Executed));
        assert!(action.unrecorded.is_none());
        assert_eq!(action.receipt.as_ref(), Some(&kept));
    }
    assert_eq!(kept.status, shell_recovery::Status::RestorePublished);
    assert_eq!(restorer.publication_count, 1);
    assert_eq!(restorer.receipts, [kept]);
    let standings: Vec<&str> = ledger
        .entries
        .iter()
        .map(|entry| entry.1.standing.as_str())
        .collect();
    assert_eq!(standings, ["Planned", "Planned", "Executed"]);
    Ok(())
}

// Pins rollback refusal before switching for another action.
// r[verify memory_operations.incidents]
#[test]
fn rollback_bridge_refuses_a_different_action() {
    let from = id(0xb1);
    let to = id(0xb0);
    let routes = core_operations::Routes {
        active: from,
        canary: None,
        is_serving: true,
    };
    let mut switchboard = shell_operations::Switchboard {
        routes,
        canaries: Vec::new(),
        is_switch_interrupted: false,
        switch_count: 0,
    };
    let mut action = shell_operations::RollbackAction {
        switchboard: &mut switchboard,
        plan: core_operations::RollbackPlan { from, to },
        routes: None,
    };
    assert_eq!(
        shell_operations::OperatorActionPort::execute(
            &mut action,
            &action_plan(core_operations::Action::Quarantine, from)
        ),
        Err(PortFailure::MissingCapability)
    );
    assert_eq!(action.routes, None);
    assert_eq!(switchboard.routes, routes);
    assert_eq!(switchboard.switch_count, 0);
}

// Pins rollback refusal when the request subject is not the planned source.
// r[verify memory_operations.incidents]
#[test]
fn rollback_bridge_refuses_a_different_subject() {
    let from = id(0xb1);
    let to = id(0xb0);
    let routes = core_operations::Routes {
        active: from,
        canary: None,
        is_serving: true,
    };
    let mut switchboard = shell_operations::Switchboard {
        routes,
        canaries: Vec::new(),
        is_switch_interrupted: false,
        switch_count: 0,
    };
    let mut action = shell_operations::RollbackAction {
        switchboard: &mut switchboard,
        plan: core_operations::RollbackPlan { from, to },
        routes: None,
    };
    assert_eq!(
        shell_operations::OperatorActionPort::execute(
            &mut action,
            &action_plan(core_operations::Action::Rollback, id(0xd3))
        ),
        Err(PortFailure::MissingCapability)
    );
    assert_eq!(action.routes, None);
    assert_eq!(switchboard.routes, routes);
    assert_eq!(switchboard.switch_count, 0);
}

// Pins the route observation retained after an admitted rollback switch.
// r[verify memory_operations.incidents]
#[test]
fn rollback_bridge_retains_the_observed_route_state() {
    let from = id(0xb1);
    let to = id(0xb0);
    let mut switchboard = shell_operations::Switchboard {
        routes: core_operations::Routes {
            active: from,
            canary: Some(id(0xc0)),
            is_serving: true,
        },
        canaries: Vec::new(),
        is_switch_interrupted: false,
        switch_count: 4,
    };
    let expected = core_operations::Routes {
        active: to,
        canary: None,
        is_serving: true,
    };
    let mut action = shell_operations::RollbackAction {
        switchboard: &mut switchboard,
        plan: core_operations::RollbackPlan { from, to },
        routes: None,
    };
    assert_eq!(
        shell_operations::OperatorActionPort::execute(
            &mut action,
            &action_plan(core_operations::Action::Rollback, from)
        ),
        Ok(Some(core_operations::Execution {
            idempotency: id(0xd2),
            is_succeeded: true,
        }))
    );
    assert_eq!(action.routes, Some(expected));
}

// Pins the exact credential-port refusal for an unexpected actor.
// r[verify memory_operations.authority]
#[test]
fn custodian_rejects_credentials_for_another_actor() {
    let mut custody = shell_operations::Custody::fixture();
    assert_eq!(
        shell_operations::CredentialFactPort::credential(&mut custody, id(0x99)),
        Err(PortFailure::MissingCapability)
    );
}

fn signing_claim(key: core_operations::KeyFacts) -> core_operations::Claim {
    core_operations::Claim {
        effect: core_operations::Effect::Sign,
        subject: id(0xb1),
        policy: id(0xa0),
        now_ms: 10_000,
        credential: core_operations::Credential {
            actor: id(0x71),
            service: core_operations::Service::Signer,
            capabilities: vec![core_operations::Effect::Sign],
        },
        revocation: core_operations::Revocation::Observed(core_operations::Feed {
            observed_at_ms: 9_500,
            is_actor_revoked: false,
            is_key_revoked: false,
        }),
        key,
        authority: core_operations::AuthorityPolicy {
            current_policy: id(0xa0),
            max_revocation_age_ms: 1_000,
        },
    }
}

// Pins signer refusal when custody's key no longer matches the admitted permit.
// r[verify memory_operations.authority]
#[test]
fn custodian_rechecks_that_the_permitted_key_is_still_current() -> TestResult {
    let root = super::boundary::root()?;
    let mut custody = shell_operations::Custody::fixture();
    let permit = core_operations::admit_protected(root.deployment(), &signing_claim(custody.key))
        .expect("current fixture facts admit signing");
    custody.key.key = id(0x73);
    assert_eq!(
        shell_operations::SignerPort::sign(&mut custody, &permit),
        Err(PortFailure::AuthorityRevoked)
    );
    assert_eq!(custody.signing_request_count, 1);
    Ok(())
}

// Pins signer refusal when the admitted external key becomes unavailable.
// r[verify memory_operations.authority]
#[test]
fn custodian_rejects_a_key_that_became_unavailable() -> TestResult {
    let root = super::boundary::root()?;
    let mut custody = shell_operations::Custody::fixture();
    let permit = core_operations::admit_protected(root.deployment(), &signing_claim(custody.key))
        .expect("current fixture facts admit signing");
    custody.key.state = core_operations::KeyState::Lost;
    assert_eq!(
        shell_operations::SignerPort::sign(&mut custody, &permit),
        Err(PortFailure::AuthorityRevoked)
    );
    assert_eq!(custody.signing_request_count, 1);
    Ok(())
}

// Pins that the custodian does not revoke a key for another action.
// r[verify memory_operations.incidents]
#[test]
fn custodian_refuses_a_non_revocation_action() {
    let mut custody = shell_operations::Custody::fixture();
    assert_eq!(
        shell_operations::OperatorActionPort::execute(
            &mut custody,
            &action_plan(core_operations::Action::Quarantine, id(0x72))
        ),
        Err(PortFailure::MissingCapability)
    );
    assert_eq!(custody.key.state, core_operations::KeyState::Available);
}

// Pins that the custodian does not revoke a subject other than its key.
// r[verify memory_operations.incidents]
#[test]
fn custodian_refuses_to_revoke_a_different_key() {
    let mut custody = shell_operations::Custody::fixture();
    assert_eq!(
        shell_operations::OperatorActionPort::execute(
            &mut custody,
            &action_plan(core_operations::Action::RevokeKey, id(0x73))
        ),
        Err(PortFailure::MissingCapability)
    );
    assert_eq!(custody.key.state, core_operations::KeyState::Available);
}

// Pins evidence collector refusal before bundling a different action.
// r[verify memory_operations.incidents]
#[test]
fn evidence_collector_refuses_a_different_action() {
    let mut collector = shell_operations::Collector::default();
    assert_eq!(
        shell_operations::OperatorActionPort::execute(
            &mut collector,
            &action_plan(core_operations::Action::Quarantine, id(0xd3))
        ),
        Err(PortFailure::MissingCapability)
    );
    assert!(collector.bundles.is_empty());
}

// Pins bundle subject and success evidence for an admitted export action.
// r[verify memory_operations.incidents]
#[test]
fn evidence_collector_retains_successful_bundle_observations() {
    let subject = id(0xd3);
    let mut collector = shell_operations::Collector::default();
    assert_eq!(
        shell_operations::OperatorActionPort::execute(
            &mut collector,
            &action_plan(core_operations::Action::ExportEvidence, subject)
        ),
        Ok(Some(core_operations::Execution {
            idempotency: id(0xd2),
            is_succeeded: true,
        }))
    );
    assert_eq!(collector.bundles, [subject]);
}

// Pins the observed active pointer and exact switch request count.
// r[verify memory_operations.rollout]
#[test]
fn switchboard_observes_active_switches_and_counts_requests() {
    let target = id(0xb1);
    let mut switchboard = shell_operations::Switchboard {
        routes: core_operations::Routes {
            active: id(0xb0),
            canary: Some(id(0xc0)),
            is_serving: true,
        },
        canaries: Vec::new(),
        is_switch_interrupted: false,
        switch_count: 5,
    };
    assert_eq!(
        shell_operations::RolloutPort::switch_active(&mut switchboard, target),
        Ok(Some(target))
    );
    assert_eq!(switchboard.routes.active, target);
    assert_eq!(switchboard.switch_count, 6);
}

// Pins route preservation when the switchboard receives another action.
// r[verify memory_operations.incidents]
#[test]
fn switchboard_refuses_a_non_disable_action() {
    let routes = core_operations::Routes {
        active: id(0xb0),
        canary: Some(id(0xc0)),
        is_serving: true,
    };
    let mut switchboard = shell_operations::Switchboard {
        routes,
        canaries: Vec::new(),
        is_switch_interrupted: false,
        switch_count: 0,
    };
    assert_eq!(
        shell_operations::OperatorActionPort::execute(
            &mut switchboard,
            &action_plan(core_operations::Action::Quarantine, id(0xc0))
        ),
        Err(PortFailure::MissingCapability)
    );
    assert_eq!(switchboard.routes, routes);
}

// Pins route preservation when disablement names a different canary.
// r[verify memory_operations.incidents]
#[test]
fn switchboard_refuses_to_disable_a_different_canary() {
    let routes = core_operations::Routes {
        active: id(0xb0),
        canary: Some(id(0xc0)),
        is_serving: true,
    };
    let mut switchboard = shell_operations::Switchboard {
        routes,
        canaries: Vec::new(),
        is_switch_interrupted: false,
        switch_count: 0,
    };
    assert_eq!(
        shell_operations::OperatorActionPort::execute(
            &mut switchboard,
            &action_plan(core_operations::Action::DisableRoute, id(0xc1))
        ),
        Err(PortFailure::MissingCapability)
    );
    assert_eq!(switchboard.routes, routes);
}

// Pins committed subject retention and one counted repository operation.
// r[verify memory_operations.ports]
#[test]
fn writer_commit_retains_subjects_and_counts_operations() {
    let subject = id(0xd3);
    let mut writer = shell_operations::Writer {
        operation_count: 4,
        committed: Vec::new(),
        quarantined: Vec::new(),
    };
    assert_eq!(writer.commit(subject), subject);
    assert_eq!(writer.operation_count, 5);
    assert_eq!(writer.committed, [subject]);
}

// Pins writer refusal and unchanged counters for a non-quarantine action.
// r[verify memory_operations.ports]
#[test]
fn writer_refuses_a_non_quarantine_action() {
    let mut writer = shell_operations::Writer {
        operation_count: 4,
        committed: Vec::new(),
        quarantined: Vec::new(),
    };
    assert_eq!(
        shell_operations::OperatorActionPort::execute(
            &mut writer,
            &action_plan(core_operations::Action::ExportEvidence, id(0xd3))
        ),
        Err(PortFailure::MissingCapability)
    );
    assert_eq!(writer.operation_count, 4);
    assert!(writer.quarantined.is_empty());
}

// Pins quarantine subject retention and one counted repository operation.
// r[verify memory_operations.ports]
#[test]
fn writer_quarantine_retains_subject_and_counts_operations() {
    let subject = id(0xd3);
    let mut writer = shell_operations::Writer {
        operation_count: 4,
        committed: Vec::new(),
        quarantined: Vec::new(),
    };
    assert_eq!(
        shell_operations::OperatorActionPort::execute(
            &mut writer,
            &action_plan(core_operations::Action::Quarantine, subject)
        ),
        Ok(Some(core_operations::Execution {
            idempotency: id(0xd2),
            is_succeeded: true,
        }))
    );
    assert_eq!(writer.operation_count, 5);
    assert_eq!(writer.quarantined, [subject]);
}
