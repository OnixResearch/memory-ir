//! Observation folding for the backup, replica, and copy flows.
//!
//! Each helper drives one adapter request and folds only the reported
//! observation back into domain facts and receipt effect rows. A missing,
//! mismatched, or infrastructure-classed observation is never reported as a
//! completed copy.

/// Planned replica action and observed outcome of one replica effect row.
pub(super) struct ReplicaStep {
    action: &'static str,
    outcome: &'static str,
    is_observed: bool,
}

impl ReplicaStep {
    /// An epoch-bound read the replica served.
    pub(super) const fn served() -> Self {
        Self {
            action: "read",
            outcome: "served",
            is_observed: true,
        }
    }

    /// A write attempt denied before any write.
    pub(super) const fn write_denied() -> Self {
        Self {
            action: "transaction",
            outcome: "denied",
            is_observed: false,
        }
    }

    /// A read the replica could not serve at the requested epoch.
    pub(super) const fn not_served() -> Self {
        Self {
            action: "read",
            outcome: "not-served",
            is_observed: false,
        }
    }
}

/// Drive one adapter request and fold any reported completion back in.
pub(super) fn observed_copy<Host>(
    host: &mut Host,
    request: &super::BackupRequest,
    receipt: &mut super::super::evidence::Receipt,
    plan: neural_stream_memory_ir_core::recovery::BackupPlan,
) -> Result<neural_stream_memory_ir_core::recovery::BackupPlan, super::super::Failure>
where
    Host: super::super::ports::BackupPort,
{
    let observation = host
        .create_backup(&plan)
        .map_err(|_failure| super::super::Failure::PortAdapter)?;
    let Some(observed) = observation else {
        receipt.status = super::super::evidence::Status::Planned;
        receipt.decision = "plan";
        return Ok(plan);
    };
    reject_class(observed.observation_class)?;
    if observed.backup_identity != plan.backup_identity {
        return Err(super::super::Failure::ObservationMismatch);
    }
    let folded = neural_stream_memory_ir_core::recovery::Manifest {
        created_at: Some(observed.created_at),
        integrity: Some(observed.integrity),
        ..request.manifest.clone()
    };
    debug_assert!(folded.created_at.is_some());
    debug_assert!(folded.integrity.is_some());
    match neural_stream_memory_ir_core::recovery::decide_backup(&folded, request.policy)? {
        neural_stream_memory_ir_core::recovery::BackupDecision::Observe(confirmed) => {
            record_observed_backup(receipt, &confirmed, observed.observed_bytes);
            Ok(confirmed)
        }
        neural_stream_memory_ir_core::recovery::BackupDecision::Refuse(refusal) => {
            receipt.decision = "refuse";
            receipt.refusal = Some(super::super::labels::backup_refusal_label(refusal));
            Ok(plan)
        }
        neural_stream_memory_ir_core::recovery::BackupDecision::Plan(_unobserved) => {
            receipt.status = super::super::evidence::Status::Planned;
            receipt.decision = "plan";
            Ok(plan)
        }
    }
}

/// Record one complete copy the adapter observed, with its byte count.
fn record_observed_backup(
    receipt: &mut super::super::evidence::Receipt,
    plan: &neural_stream_memory_ir_core::recovery::BackupPlan,
    bytes: u64,
) {
    receipt.status = super::super::evidence::Status::BackupObserved;
    receipt.decision = "observe";
    receipt.is_observed = plan.is_observed;
    receipt.is_integrity_verified = plan.integrity.is_some_and(|facts| facts.is_verified());
    receipt.observed_bytes = Some(bytes);
    receipt.durable_copy_claimed = true;
    receipt.effects.push(super::super::evidence::Effect {
        class: "backup",
        subject: format!(
            "backup:{}",
            super::super::evidence::identity_hex(plan.backup_identity.content_identity())
        ),
        action: "create",
        adapter_identity: Some(super::super::evidence::identity_hex(plan.adapter_identity)),
        outcome: "observed",
        is_observed: true,
    });
    debug_assert!(receipt.is_observed);
    debug_assert!(receipt.is_integrity_verified);
}

/// Reject an infrastructure observation class at the domain boundary.
fn reject_class(class: super::super::ports::ObservationClass) -> Result<(), super::super::Failure> {
    if class.is_domain() {
        return Ok(());
    }
    debug_assert!(!class.is_domain());
    Err(super::super::Failure::InfrastructureType)
}

/// Return one replica effect row.
pub(super) fn replica_effect(
    view: neural_stream_memory_ir_core::recovery::ReplicaView,
    step: ReplicaStep,
) -> super::super::evidence::Effect {
    super::super::evidence::Effect {
        class: "replica",
        subject: format!(
            "replica:{}",
            super::super::evidence::identity_hex(view.replica_identity.content_identity())
        ),
        action: step.action,
        adapter_identity: None,
        outcome: step.outcome,
        is_observed: step.is_observed,
    }
}
