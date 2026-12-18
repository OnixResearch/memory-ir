fn execute_scenario(
    id: &'static str,
    fault: super::adapter::Fault,
    is_rollback: bool,
) -> Result<super::model::ScenarioRow, crate::commit::issue::ExecutionFailure> {
    let mut host = super::adapter::SimulatedHost::new(fault)?;
    let mut transaction = super::adapter::request()?;
    if is_rollback {
        transaction.mode = neural_stream_memory_ir_store_core::store::TransactionMode::Rollback {
            target: super::adapter::epoch(1),
        };
        transaction.artifact_writes.clear();
        transaction.events[0].kind =
            neural_stream_memory_ir_store_core::store::EventKind::RollbackPlanned;
    }
    let outcome = crate::commit::flow::execute_transaction(
        &mut host,
        transaction,
        super::adapter::policy(),
        &[],
    )?;
    let crate::commit::flow::ExecutionOutcome::Observed(receipt) = outcome else {
        return Err(crate::commit::issue::ExecutionFailure::FixtureInput);
    };
    debug_assert_eq!(host.receipts.len(), 1);
    debug_assert!(!receipt.receipt_blake3.is_empty());
    let artifact_count = u16::try_from(host.state.artifacts.len())
        .map_err(|_error| crate::commit::issue::ExecutionFailure::FixtureInput)?;
    Ok(super::model::ScenarioRow {
        id,
        status: status_label(receipt.status),
        observed_phases: receipt.observed_phases.clone(),
        active_epoch_blake3: crate::commit::evidence::identity_hex(
            host.state.active_epoch.identity().content_identity(),
        ),
        artifact_count,
        evidence_retained: host
            .state
            .artifacts
            .iter()
            .any(|artifact| artifact.is_evidence),
        receipt_blake3: receipt.receipt_blake3,
    })
}

const fn status_label(status: crate::commit::evidence::ExecutionStatus) -> &'static str {
    if status as u8 == crate::commit::evidence::ExecutionStatus::FailedBeforeCommit as u8 {
        return "failed-before-commit";
    }
    if status as u8 == crate::commit::evidence::ExecutionStatus::CommittedUnpublished as u8 {
        return "committed-unpublished";
    }
    if status as u8 == crate::commit::evidence::ExecutionStatus::PublicationUncertain as u8 {
        return "publication-uncertain";
    }
    "published"
}

/// Run the finite repository transaction and crash-recovery campaign.
pub fn evaluate_campaign()
-> Result<super::model::CampaignOutput, crate::commit::issue::ExecutionFailure> {
    let scenarios = vec![
        execute_scenario("commit-success", super::adapter::Fault::None, false)?,
        execute_scenario(
            "crash-before-commit",
            super::adapter::Fault::BeforeCommit,
            false,
        )?,
        execute_scenario(
            "crash-after-commit",
            super::adapter::Fault::ExpiredAuthority,
            false,
        )?,
        execute_scenario(
            "failure-during-publication",
            super::adapter::Fault::PublicationFailed,
            false,
        )?,
        execute_scenario(
            "uncertain-after-rename",
            super::adapter::Fault::PublicationUncertain,
            false,
        )?,
        execute_scenario("authorized-rollback", super::adapter::Fault::None, true)?,
    ];
    let recovery = recovery_matrix()?;
    debug_assert_eq!(scenarios.len(), 6);
    debug_assert_eq!(recovery.len(), 7);
    let is_all_passed = scenarios_pass(&scenarios, &recovery);
    Ok(super::model::CampaignOutput {
        schema: "neural-stream.memory-repository-campaign.v1",
        kamacite_revision: crate::kamacite::model::REVISION,
        animus_revision: "4f08f89d652a6e6c83b2a41fd9d3c7651daf5d68",
        operation_identities: crate::commit::seal::operation_identities()?,
        scenarios,
        recovery,
        all_passed: is_all_passed,
        non_claims: vec![
            "the campaign uses controlled adapters and does not prove host crash recovery",
            "a receipt does not prove artifact truth or usefulness",
            "rollback retains evidence and does not reverse external effects",
            "the campaign grants no signing publication or promotion authority",
        ],
    })
}

/// One fixed scenario row: identifier, terminal status, observed phases,
/// the byte of the epoch left active, and the retained artifact count.
type ExpectedScenario = (&'static str, &'static str, &'static [&'static str], u8, u16);

/// The rows every bounded scenario must produce, in campaign order.
const EXPECTED_SCENARIOS: [ExpectedScenario; 6] = [
    (
        "commit-success",
        "published",
        &["prepared", "committed", "published"],
        23,
        2,
    ),
    (
        "crash-before-commit",
        "failed-before-commit",
        &["prepared", "failed-before-commit"],
        2,
        1,
    ),
    (
        "crash-after-commit",
        "committed-unpublished",
        &["prepared", "committed"],
        2,
        2,
    ),
    (
        "failure-during-publication",
        "committed-unpublished",
        &["prepared", "committed", "publication-failed"],
        2,
        2,
    ),
    (
        "uncertain-after-rename",
        "publication-uncertain",
        &["prepared", "committed", "publication-uncertain"],
        2,
        2,
    ),
    (
        "authorized-rollback",
        "published",
        &["prepared", "committed", "published"],
        1,
        1,
    ),
];

/// The core's recovery decision for each observed phase, in matrix order.
const EXPECTED_RECOVERY: [(&str, &str); 7] = [
    ("prepared", "abort-prepared"),
    ("committed", "publish"),
    ("publication-failed", "publish"),
    ("publication-uncertain", "committed-unpublished"),
    ("published", "acknowledge"),
    ("acknowledged", "complete"),
    ("failed-before-commit", "stop-before-commit"),
];

/// True only when every scenario and recovery row equals its fixed expected
/// row, evidence stays retained, and the six scenario receipts are distinct.
pub(crate) fn scenarios_pass(
    scenarios: &[super::model::ScenarioRow],
    recovery: &[super::model::RecoveryRow],
) -> bool {
    let receipts = scenarios
        .iter()
        .map(|row| row.receipt_blake3.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    scenarios.len() == EXPECTED_SCENARIOS.len()
        && scenarios
            .iter()
            .zip(EXPECTED_SCENARIOS)
            .all(|(row, expected)| scenario_matches(row, expected))
        && receipts.len() == scenarios.len()
        && recovery.len() == EXPECTED_RECOVERY.len()
        && recovery
            .iter()
            .zip(EXPECTED_RECOVERY)
            .all(|(row, (phase, decision))| row.phase == phase && row.decision == decision)
}

fn scenario_matches(
    row: &super::model::ScenarioRow,
    (id, status, phases, active_epoch, artifact_count): ExpectedScenario,
) -> bool {
    let active_epoch_blake3 = crate::commit::evidence::identity_hex(
        super::adapter::epoch(active_epoch).content_identity(),
    );
    row.id == id
        && row.status == status
        && row.observed_phases.as_slice() == phases
        && row.active_epoch_blake3 == active_epoch_blake3
        && row.artifact_count == artifact_count
        && row.evidence_retained
}

fn recovery_matrix()
-> Result<Vec<super::model::RecoveryRow>, crate::commit::issue::ExecutionFailure> {
    let state = super::adapter::SimulatedHost::new(super::adapter::Fault::None)?.state;
    let decision = neural_stream_memory_ir_store_core::store::decide_transaction(
        &state,
        super::adapter::request()?,
        super::adapter::policy(),
    )?;
    let neural_stream_memory_ir_store_core::store::TransactionDecision::Plan(plan) = decision
    else {
        return Err(crate::commit::issue::ExecutionFailure::FixtureInput);
    };
    let phases = [
        neural_stream_memory_ir_store_core::store::ObservedPhase::Prepared,
        neural_stream_memory_ir_store_core::store::ObservedPhase::Committed,
        neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationFailed,
        neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationUncertain,
        neural_stream_memory_ir_store_core::store::ObservedPhase::Published,
        neural_stream_memory_ir_store_core::store::ObservedPhase::Acknowledged,
        neural_stream_memory_ir_store_core::store::ObservedPhase::FailedBeforeCommit,
    ];
    debug_assert_eq!(plan.epoch.parent(), Some(super::adapter::epoch(2)));
    debug_assert_eq!(phases.len(), 7);
    phases
        .into_iter()
        .map(|phase| recovery_row(&plan, phase))
        .collect()
}

fn recovery_row(
    plan: &neural_stream_memory_ir_store_core::store::TransactionPlan,
    phase: neural_stream_memory_ir_store_core::store::ObservedPhase,
) -> Result<super::model::RecoveryRow, crate::commit::issue::ExecutionFailure> {
    let decision = neural_stream_memory_ir_store_core::store::decide_recovery(
        neural_stream_memory_ir_store_core::store::RecoveryRequest {
            plan,
            observed_phase: phase,
            observed_transaction: plan.transaction_identity,
            observed_transition_epoch: plan.epoch.identity(),
            observed_publication_epoch: plan.publication.epoch,
            current_authority: super::adapter::authority(),
            current_time: Some(150),
        },
    )?;
    Ok(super::model::RecoveryRow {
        phase: crate::commit::evidence::phase_label(phase),
        decision: recovery_label(decision),
    })
}

const fn recovery_label(
    decision: neural_stream_memory_ir_store_core::store::RecoveryDecision,
) -> &'static str {
    match decision {
        neural_stream_memory_ir_store_core::store::RecoveryDecision::AbortPrepared => {
            "abort-prepared"
        }
        neural_stream_memory_ir_store_core::store::RecoveryDecision::Publish(_) => "publish",
        neural_stream_memory_ir_store_core::store::RecoveryDecision::Acknowledge => "acknowledge",
        neural_stream_memory_ir_store_core::store::RecoveryDecision::Complete => "complete",
        neural_stream_memory_ir_store_core::store::RecoveryDecision::StopBeforeCommit => {
            "stop-before-commit"
        }
        neural_stream_memory_ir_store_core::store::RecoveryDecision::CommittedUnpublished => {
            "committed-unpublished"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::model::{RecoveryRow, ScenarioRow};
    use super::scenarios_pass;

    fn hex(byte: u8) -> String {
        crate::commit::evidence::identity_hex(super::super::adapter::content(byte))
    }

    fn row(
        id: &'static str,
        status: &'static str,
        phases: &[&'static str],
        active_epoch: u8,
        artifact_count: u16,
    ) -> ScenarioRow {
        ScenarioRow {
            id,
            status,
            observed_phases: phases.to_vec(),
            active_epoch_blake3: hex(active_epoch),
            artifact_count,
            evidence_retained: true,
            receipt_blake3: String::new(),
        }
    }

    // The rows the real campaign reports, with six distinct receipts.
    fn valid_scenarios() -> Vec<ScenarioRow> {
        let mut rows = vec![
            row(
                "commit-success",
                "published",
                &["prepared", "committed", "published"],
                23,
                2,
            ),
            row(
                "crash-before-commit",
                "failed-before-commit",
                &["prepared", "failed-before-commit"],
                2,
                1,
            ),
            row(
                "crash-after-commit",
                "committed-unpublished",
                &["prepared", "committed"],
                2,
                2,
            ),
            row(
                "failure-during-publication",
                "committed-unpublished",
                &["prepared", "committed", "publication-failed"],
                2,
                2,
            ),
            row(
                "uncertain-after-rename",
                "publication-uncertain",
                &["prepared", "committed", "publication-uncertain"],
                2,
                2,
            ),
            row(
                "authorized-rollback",
                "published",
                &["prepared", "committed", "published"],
                1,
                1,
            ),
        ];
        for (index, row) in rows.iter_mut().enumerate() {
            row.receipt_blake3 = format!("receipt-{index}");
        }
        rows
    }

    // The real recovery matrix.
    fn valid_recovery() -> Vec<RecoveryRow> {
        [
            ("prepared", "abort-prepared"),
            ("committed", "publish"),
            ("publication-failed", "publish"),
            ("publication-uncertain", "committed-unpublished"),
            ("published", "acknowledge"),
            ("acknowledged", "complete"),
            ("failed-before-commit", "stop-before-commit"),
        ]
        .into_iter()
        .map(|(phase, decision)| RecoveryRow { phase, decision })
        .collect()
    }

    // Rule: each campaign gate rejects its own single observed deviation.
    #[test]
    fn scenarios_pass_rejects_each_single_control_deviation() {
        let scenarios = valid_scenarios();
        let recovery = valid_recovery();

        let mut too_many_scenarios = scenarios.clone();
        too_many_scenarios.push(scenarios[0].clone());
        too_many_scenarios[6].receipt_blake3 = "receipt-6".to_string();

        let mut too_few_scenarios = scenarios.clone();
        too_few_scenarios.pop();

        let mut missing_evidence = scenarios.clone();
        missing_evidence[0].evidence_retained = false;

        let mut wrong_success_status = scenarios.clone();
        wrong_success_status[0].status = "committed-unpublished";

        let mut wrong_precommit_status = scenarios.clone();
        wrong_precommit_status[1].status = "published";

        let mut wrong_expired_status = scenarios.clone();
        wrong_expired_status[2].status = "published";

        let mut wrong_failed_publication_status = scenarios.clone();
        wrong_failed_publication_status[3].status = "published";

        let mut wrong_uncertain_status = scenarios.clone();
        wrong_uncertain_status[4].status = "committed-unpublished";

        let mut wrong_rollback_epoch = scenarios.clone();
        wrong_rollback_epoch[5].active_epoch_blake3 = "wrong-epoch".to_string();

        let mut too_few_recovery_rows = recovery.clone();
        too_few_recovery_rows.pop();

        let mut wrong_id = scenarios.clone();
        wrong_id[1].id = "commit-success";

        let mut wrong_rollback_status = scenarios.clone();
        wrong_rollback_status[5].status = "committed-unpublished";

        let mut missing_phases = scenarios.clone();
        missing_phases[0].observed_phases.clear();

        let mut extra_phase = scenarios.clone();
        extra_phase[2].observed_phases.push("published");

        let mut unmoved_success_epoch = scenarios.clone();
        unmoved_success_epoch[0].active_epoch_blake3 = hex(2);

        let mut moved_failed_publication_epoch = scenarios.clone();
        moved_failed_publication_epoch[3].active_epoch_blake3 = hex(23);

        let mut wrong_artifact_count = scenarios.clone();
        wrong_artifact_count[1].artifact_count = 2;

        let mut repeated_receipt = scenarios.clone();
        repeated_receipt[1].receipt_blake3 = repeated_receipt[0].receipt_blake3.clone();

        let mut wrong_recovery_decision = recovery.clone();
        wrong_recovery_decision[3].decision = "publish";

        let repeated_recovery_rows = vec![recovery[0].clone(); 7];

        let mut swapped_recovery_rows = recovery.clone();
        swapped_recovery_rows.swap(1, 2);

        let verdicts = [
            scenarios_pass(&scenarios, &recovery),
            scenarios_pass(&too_many_scenarios, &recovery),
            scenarios_pass(&missing_evidence, &recovery),
            scenarios_pass(&wrong_success_status, &recovery),
            scenarios_pass(&wrong_precommit_status, &recovery),
            scenarios_pass(&wrong_expired_status, &recovery),
            scenarios_pass(&wrong_failed_publication_status, &recovery),
            scenarios_pass(&wrong_uncertain_status, &recovery),
            scenarios_pass(&wrong_rollback_epoch, &recovery),
            scenarios_pass(&scenarios, &too_few_recovery_rows),
            scenarios_pass(&wrong_id, &recovery),
            scenarios_pass(&wrong_rollback_status, &recovery),
            scenarios_pass(&missing_phases, &recovery),
            scenarios_pass(&extra_phase, &recovery),
            scenarios_pass(&unmoved_success_epoch, &recovery),
            scenarios_pass(&moved_failed_publication_epoch, &recovery),
            scenarios_pass(&wrong_artifact_count, &recovery),
            scenarios_pass(&repeated_receipt, &recovery),
            scenarios_pass(&scenarios, &wrong_recovery_decision),
            scenarios_pass(&scenarios, &repeated_recovery_rows),
            scenarios_pass(&scenarios, &swapped_recovery_rows),
            scenarios_pass(&too_few_scenarios, &recovery),
        ];
        assert_eq!(
            verdicts,
            [
                true, false, false, false, false, false, false, false, false, false, false, false,
                false, false, false, false, false, false, false, false, false, false
            ]
        );
    }

    // Rule: the real campaign output passes its own gate.
    #[test]
    fn real_campaign_rows_pass() {
        let output = super::evaluate_campaign().expect("the fixed campaign must run");
        assert!(scenarios_pass(&output.scenarios, &output.recovery));
        assert!(output.all_passed);
    }
}
