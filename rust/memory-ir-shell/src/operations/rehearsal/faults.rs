//! Incident fault controls: unauthorized operators, conflicting retries,
//! failed fencing, failed restore, interrupted rollback, and unobserved runbooks.

fn standing(drill: &super::drilling::Drill) -> String {
    drill.acted.standing().map_or_else(
        || super::super::label(&drill.acted),
        |standing| super::super::label(&standing),
    )
}

/// Expand the candidate so the rollback drills have an active release.
fn expanded_root() -> Result<super::super::Root, super::super::Error> {
    let mut root = super::sample::root()?;
    let candidate = super::sample::candidate(super::sample::RELEASE_BYTE);
    let expanded = super::super::drills::expand(&mut root, &candidate)?;
    if expanded.decision.is_err() {
        return Err(super::super::Error::Fixture("candidate expansion denied"));
    }
    Ok(root)
}

fn unauthorized_operator() -> Result<super::Check, super::super::Error> {
    let mut root = expanded_root()?;
    let before = root.adapters.switchboard.routes;
    let release = super::sample::release(super::sample::RELEASE_BYTE);
    debug_assert_eq!(before.active, release.identity);
    let mut request = super::sample::reviewed::request(
        neural_stream_memory_ir_core::operations::Action::Rollback,
        release.identity,
    );
    request.operator = super::super::id(super::sample::reviewed::RESPONDER_BYTE);
    request.role = neural_stream_memory_ir_core::operations::Role::Responder;
    let plan = neural_stream_memory_ir_core::operations::RollbackPlan {
        from: release.identity,
        to: release.predecessor,
    };
    let mut board = root.adapters.switchboard.clone();
    let mut action = super::super::drills::RollbackAction {
        switchboard: &mut board,
        plan,
        routes: None,
    };
    let desk = super::sample::reviewed::desk();
    debug_assert!(
        desk.capabilities
            .iter()
            .filter(|capability| capability.operator == request.operator)
            .all(|capability| capability.action != request.action)
    );
    let acted = super::super::drills::act(&desk, &request, &mut action, &mut root.adapters.ledger)?;
    Ok(super::Check {
        id: "unauthorized-operator",
        control: Some(neural_stream_memory_ir_core::operations::Control::UnauthorizedOperator),
        requirement: "memory_operations.incidents",
        expected: "Denied(MissingCapability)",
        observed: super::super::label(&acted),
        is_holding: board.switch_count == 0 && board.routes == before,
    })
}

fn conflicting_retry() -> Result<super::Check, super::super::Error> {
    let mut root = super::sample::root()?;
    let first = super::drilling::quarantine(&mut root)?;
    let original = super::sample::reviewed::request(
        neural_stream_memory_ir_core::operations::Action::Quarantine,
        super::sample::Domain("evidence").named("suspicious-intake"),
    );
    let mut conflicting = super::sample::reviewed::request(
        neural_stream_memory_ir_core::operations::Action::Quarantine,
        super::sample::Domain("evidence").named("different-intake"),
    );
    conflicting.idempotency = original.idempotency;
    debug_assert_ne!(conflicting.subject, original.subject);
    debug_assert_eq!(conflicting.operator, original.operator);
    let desk = super::sample::reviewed::desk();
    let mut writer = root.adapters.writer.clone();
    let acted =
        super::super::drills::act(&desk, &conflicting, &mut writer, &mut root.adapters.ledger)?;
    Ok(super::Check {
        id: "conflicting-retry",
        control: None,
        requirement: "memory_operations.incidents",
        expected: "Denied(ConflictingRetry)",
        observed: super::super::label(&acted),
        is_holding: standing(&first) == "Executed" && writer.quarantined.len() == 1,
    })
}

fn failed_fencing() -> Result<super::Check, super::super::Error> {
    let mut root = super::sample::root()?;
    debug_assert_eq!(root.adapters.fencer.request_count, 0);
    debug_assert_eq!(root.adapters.restorer.publication_count, 0);
    root.adapters.fencer.is_fence_observed = false;
    let fenced = super::drilling::fence(&mut root)?;
    let is_fenced = matches!(
        fenced.acted.standing(),
        Some(neural_stream_memory_ir_core::operations::Standing::Executed)
    );
    if is_fenced {
        super::drilling::restore(&mut root)?;
    }
    Ok(super::Check {
        id: "failed-fencing",
        control: Some(neural_stream_memory_ir_core::operations::Control::FailedFencing),
        requirement: "memory_operations.incidents",
        expected: "Failed",
        observed: standing(&fenced),
        is_holding: root.adapters.fencer.request_count == 1
            && root.adapters.restorer.publication_count == 0,
    })
}

fn failed_restore() -> Result<super::Check, super::super::Error> {
    let mut root = super::sample::root()?;
    root.adapters.restorer.is_staging_complete = false;
    let (restored, _seconds) = super::drilling::restore(&mut root)?;
    let is_refused = restored.detail.starts_with("recovery=Refused;");
    Ok(super::Check {
        id: "failed-restore",
        control: Some(neural_stream_memory_ir_core::operations::Control::FailedRestore),
        requirement: "memory_operations.incidents",
        expected: "Failed",
        observed: standing(&restored),
        is_holding: root.adapters.restorer.publication_count == 0
            && root.adapters.restorer.active_epoch.is_none()
            && is_refused,
    })
}

fn rollback_interruption() -> Result<super::Check, super::super::Error> {
    let mut root = expanded_root()?;
    root.adapters.switchboard.is_switch_interrupted = true;
    let rolled_back = super::drilling::rollback(&mut root)?;
    let routes = root.adapters.switchboard.routes;
    Ok(super::Check {
        id: "rollback-interruption",
        control: Some(neural_stream_memory_ir_core::operations::Control::RollbackInterruption),
        requirement: "memory_operations.rollout",
        expected: "Failed",
        observed: standing(&rolled_back),
        is_holding: routes.active == super::super::id(super::sample::RELEASE_BYTE)
            && !routes.is_serving,
    })
}

fn runbook_unobserved() -> Result<super::Check, super::super::Error> {
    let mut root = super::sample::root()?;
    let request = super::sample::reviewed::request(
        neural_stream_memory_ir_core::operations::Action::ExportEvidence,
        super::sample::Domain("bundle").named("runbook-evidence"),
    );
    let desk = super::sample::reviewed::desk();
    let mut console = root.adapters.console;
    debug_assert!(!console.is_completion_observed);
    debug_assert_eq!(console.handed_count, 0);
    let acted =
        super::super::drills::act(&desk, &request, &mut console, &mut root.adapters.ledger)?;
    let is_recorded_planned = root
        .adapters
        .ledger
        .entries
        .iter()
        .any(|entry| entry.1.standing == "Planned");
    let observed = acted.standing().map_or_else(
        || super::super::label(&acted),
        |standing| super::super::label(&standing),
    );
    Ok(super::Check {
        id: "runbook-plan-unobserved",
        control: None,
        requirement: "memory_operations.incidents",
        expected: "Planned",
        observed,
        is_holding: console.handed_count == 1 && is_recorded_planned,
    })
}

/// Run every incident fault control.
pub(super) fn run() -> Result<Vec<super::ControlRow>, super::super::Error> {
    let checks = [
        unauthorized_operator()?,
        conflicting_retry()?,
        failed_fencing()?,
        failed_restore()?,
        rollback_interruption()?,
        runbook_unobserved()?,
    ];
    debug_assert_eq!(checks.len(), 6);
    let rows: Vec<super::ControlRow> = checks.into_iter().map(super::row).collect();
    debug_assert!(rows.iter().all(|row| !row.id.is_empty()));
    Ok(rows)
}
