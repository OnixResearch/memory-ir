//! Drill-result reporting for the bounded disaster-recovery campaign.
//!
//! One drive result becomes exactly one campaign row. A failed adapter or a
//! mismatch between observed and expected facts is reported as an unpassed row
//! instead of being smoothed over.

/// One observed drill row's reporting inputs.
pub(super) struct RowInput<'a> {
    pub(super) id: &'static str,
    pub(super) fault: &'static str,
    pub(super) harness: &'a super::super::adapter::Harness,
    pub(super) outcome: String,
    pub(super) receipt: Option<&'a crate::recovery::evidence::Receipt>,
    pub(super) is_replayed: bool,
    pub(super) is_passed: bool,
}

/// Execute one configured drive.
pub(super) fn drive_request(
    harness: &mut super::super::adapter::Harness,
    drive: &super::Drive,
) -> Result<crate::recovery::flow::Outcome, crate::recovery::Failure> {
    match drive {
        super::Drive::Backup(request) => crate::recovery::execute_backup(harness, request.clone()),
        super::Drive::Restore(request) => {
            crate::recovery::execute_restore(harness, request.clone())
        }
        super::Drive::Replica(request) => {
            crate::recovery::execute_replica(harness, request.clone())
        }
        super::Drive::Failover(request) => {
            crate::recovery::execute_failover(harness, request.clone())
        }
        super::Drive::Propagation(request) => {
            crate::recovery::execute_propagation(harness, request.clone())
        }
        super::Drive::RepeatedFailover(request) => {
            let repeated = request.clone();
            crate::recovery::execute_failover(harness, request.clone())?;
            crate::recovery::execute_failover(harness, repeated)
        }
    }
}

/// Describe one drive result as an outcome label, receipt, and replay flag.
pub(super) fn describe(
    result: &Result<crate::recovery::flow::Outcome, crate::recovery::Failure>,
) -> (String, Option<crate::recovery::evidence::Receipt>, bool) {
    if let Ok(crate::recovery::flow::Outcome::Observed(receipt)) = result {
        (
            outcome_label(receipt),
            Some(receipt.as_ref().clone()),
            false,
        )
    } else if let Ok(crate::recovery::flow::Outcome::Replay(receipt)) = result {
        (outcome_label(receipt), Some(receipt.as_ref().clone()), true)
    } else if matches!(result, Err(crate::recovery::Failure::InfrastructureType)) {
        ("error:infrastructure-type".to_string(), None, false)
    } else if matches!(result, Err(crate::recovery::Failure::PortAdapter)) {
        ("error:port-adapter".to_string(), None, false)
    } else {
        ("error:other".to_string(), None, false)
    }
}

/// Return the `status:decision` label of one receipt.
fn outcome_label(receipt: &crate::recovery::evidence::Receipt) -> String {
    format!(
        "{}:{}",
        crate::recovery::labels::status_label(receipt.status),
        receipt.decision
    )
}

pub(super) fn pending_count(receipt: Option<&crate::recovery::evidence::Receipt>) -> usize {
    receipt.map_or(0, |value| value.pending_copies.len())
}

/// Render one observed drill row.
pub(super) fn row(input: RowInput<'_>) -> super::super::model::CaseRow {
    super::super::model::CaseRow {
        id: input.id,
        fault: input.fault,
        outcome: input.outcome,
        adapter_calls: input.harness.calls(),
        status: input
            .receipt
            .map(|value| crate::recovery::labels::status_label(value.status)),
        refusal: input.receipt.and_then(|value| value.refusal),
        durable_copy_claimed: input
            .receipt
            .is_some_and(|value| value.durable_copy_claimed),
        write_authority_claimed: input
            .receipt
            .is_some_and(|value| value.write_authority_claimed),
        is_observed: input.receipt.is_some_and(|value| value.is_observed),
        is_replayed: input.is_replayed,
        is_publication_attempted: input.harness.publication_calls() > 0,
        recovery_point_transactions: input
            .receipt
            .and_then(|value| value.recovery_point_transactions),
        recovery_time_seconds: input.receipt.and_then(|value| value.recovery_time_seconds),
        pending_copies: input
            .receipt
            .map_or_else(Vec::new, |value| value.pending_copies.clone()),
        receipt_blake3: input.receipt.map(|value| value.receipt_blake3.clone()),
        passed: input.is_passed,
    }
}
