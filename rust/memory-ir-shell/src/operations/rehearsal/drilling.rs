//! Incident drills: quarantine, route disablement, fencing, restore through the
//! archived recovery contract, rollback, key revocation, and evidence export.

/// One drilled action and its observed detail.
pub(super) struct Drill {
    pub(super) acted: super::super::drills::Acted,
    pub(super) detail: String,
}

/// Positive drill observations.
pub(super) struct Drilled {
    pub(super) rows: Vec<super::IncidentRow>,
    pub(super) recovery_time_seconds: Option<i64>,
    pub(super) failed_count: u32,
}

fn act(
    root: &mut super::super::Root,
    request: &neural_stream_memory_ir_core::operations::ActionRequest,
    port: &mut impl super::super::interfaces::OperatorActionPort,
) -> Result<super::super::drills::Acted, super::super::Error> {
    let desk = super::sample::reviewed::desk();
    super::super::drills::act(&desk, request, port, &mut root.adapters.ledger)
}

/// Quarantine one inbound evidence subject through the writer.
pub(super) fn quarantine(root: &mut super::super::Root) -> Result<Drill, super::super::Error> {
    let request = super::sample::reviewed::request(
        neural_stream_memory_ir_core::operations::Action::Quarantine,
        super::sample::Domain("evidence").named("suspicious-intake"),
    );
    let mut writer = core::mem::take(&mut root.adapters.writer);
    let acted = act(root, &request, &mut writer);
    root.adapters.writer = writer;
    let detail = format!("quarantined={}", root.adapters.writer.quarantined.len());
    Ok(Drill {
        acted: acted?,
        detail,
    })
}

/// Start an operator canary route, then disable it.
pub(super) fn disable_route(root: &mut super::super::Root) -> Result<Drill, super::super::Error> {
    let canary = super::super::id(0xb3);
    let mut board = root.adapters.switchboard.clone();
    let started = neural_stream_memory_ir_core::operations::Routes {
        canary: Some(canary),
        ..board.routes
    };
    super::super::interfaces::RolloutPort::apply_routes(&mut board, started)
        .map_err(super::super::Error::Port)?;
    let request = super::sample::reviewed::request(
        neural_stream_memory_ir_core::operations::Action::DisableRoute,
        canary,
    );
    let acted = act(root, &request, &mut board)?;
    let detail = format!("canary_routed={}", board.routes.canary.is_some());
    root.adapters.switchboard = board;
    Ok(Drill { acted, detail })
}

/// Fence the repository writer through the recovery fencing port.
pub(super) fn fence(root: &mut super::super::Root) -> Result<Drill, super::super::Error> {
    let writer = super::sample::reviewed::writer();
    let request = super::sample::reviewed::request(
        neural_stream_memory_ir_core::operations::Action::FenceWriter,
        writer.content_identity(),
    );
    let requested_count = root.adapters.fencer.request_count;
    let mut fencer = root.adapters.fencer.clone();
    let mut action = super::super::drills::FencingAction {
        fencer: &mut fencer,
        writer,
        observation: None,
    };
    let acted = act(root, &request, &mut action)?;
    debug_assert!(
        action
            .observation
            .as_ref()
            .is_none_or(|observation| observation.writer == writer)
    );
    let is_fenced = action
        .observation
        .as_ref()
        .is_some_and(|observation| observation.is_fenced);
    debug_assert!(fencer.request_count <= requested_count.saturating_add(1));
    root.adapters.fencer = fencer;
    Ok(Drill {
        acted,
        detail: format!("fenced={is_fenced}"),
    })
}

/// Restore through the archived isolated-restore flow.
pub(super) fn restore(
    root: &mut super::super::Root,
) -> Result<(Drill, Option<i64>), super::super::Error> {
    let request = super::sample::reviewed::request(
        neural_stream_memory_ir_core::operations::Action::Restore,
        super::super::id(0x21),
    );
    let published_count = root.adapters.restorer.publication_count;
    let mut restorer = root.adapters.restorer.clone();
    let mut action = super::super::drills::RestoreAction {
        restorer: &mut restorer,
        request: super::sample::reviewed::restore_request(),
        receipt: None,
        unrecorded: None,
    };
    let acted = act(root, &request, &mut action)?;
    let receipt = action.receipt.take();
    debug_assert!(
        receipt
            .as_ref()
            .is_none_or(|row| row.operation == "restore")
    );
    root.adapters.restorer = restorer;
    let status = receipt.as_ref().map_or_else(
        || "unobserved".to_string(),
        |row| super::super::label(&row.status),
    );
    let seconds = receipt.as_ref().and_then(|row| row.recovery_time_seconds);
    let publications = root.adapters.restorer.publication_count;
    debug_assert!(publications <= published_count.saturating_add(1));
    Ok((
        Drill {
            acted,
            detail: format!("recovery={status};publications={publications}"),
        },
        seconds,
    ))
}

/// Roll back the active release to its verified predecessor.
pub(super) fn rollback(root: &mut super::super::Root) -> Result<Drill, super::super::Error> {
    let release = super::sample::release(super::sample::RELEASE_BYTE);
    let rollback = neural_stream_memory_ir_core::operations::Rollback {
        routes: root.adapters.switchboard.routes,
        active: release,
        predecessor: neural_stream_memory_ir_core::operations::Predecessor {
            identity: release.predecessor,
            is_verified: true,
        },
        is_authority_current: true,
    };
    let plan = neural_stream_memory_ir_core::operations::plan_rollback(&rollback)
        .map_err(|_denial| super::super::Error::Fixture("rollback plan denied"))?;
    debug_assert_eq!(plan.from, release.identity);
    debug_assert_eq!(plan.to, release.predecessor);
    let request = super::sample::reviewed::request(
        neural_stream_memory_ir_core::operations::Action::Rollback,
        release.identity,
    );
    let mut board = root.adapters.switchboard.clone();
    let mut action = super::super::drills::RollbackAction {
        switchboard: &mut board,
        plan,
        routes: None,
    };
    let acted = act(root, &request, &mut action)?;
    root.adapters.switchboard = board;
    let routes = root.adapters.switchboard.routes;
    let detail = format!(
        "active_is_predecessor={};serving={}",
        routes.active == plan.to,
        routes.is_serving
    );
    Ok(Drill { acted, detail })
}

/// Revoke the external key, then show signing is denied before any request.
pub(super) fn revoke(root: &mut super::super::Root) -> Result<Drill, super::super::Error> {
    let key = root.adapters.custody.key.key;
    let request = super::sample::reviewed::request(
        neural_stream_memory_ir_core::operations::Action::RevokeKey,
        key,
    );
    let mut custody = root.adapters.custody.clone();
    let acted = act(root, &request, &mut custody)?;
    root.adapters.custody = custody;
    let before_count = root.adapters.custody.signing_request_count;
    let after = super::super::drills::protect(root, &super::sample::protection())?;
    let is_unsigned = root.adapters.custody.signing_request_count == before_count;
    Ok(Drill {
        acted,
        detail: format!("post_revocation={after:?};unsigned={is_unsigned}"),
    })
}

/// Export one bounded incident evidence bundle.
pub(super) fn export(root: &mut super::super::Root) -> Result<Drill, super::super::Error> {
    let request = super::sample::reviewed::request(
        neural_stream_memory_ir_core::operations::Action::ExportEvidence,
        super::sample::Domain("bundle").named("incident-evidence"),
    );
    let mut collector = core::mem::take(&mut root.adapters.collector);
    let acted = act(root, &request, &mut collector);
    root.adapters.collector = collector;
    let detail = format!("bundles={}", root.adapters.collector.bundles.len());
    Ok(Drill {
        acted: acted?,
        detail,
    })
}

/// Report one drill.
pub(super) fn incident_row(
    action: neural_stream_memory_ir_core::operations::Action,
    drill: Drill,
) -> super::IncidentRow {
    let standing = drill.acted.standing().map_or_else(
        || super::super::label(&drill.acted),
        |standing| super::super::label(&standing),
    );
    let receipt_blake3 = if let super::super::drills::Acted::Settled { receipt, .. } = &drill.acted
    {
        receipt.receipt_blake3.clone()
    } else {
        String::new()
    };
    super::IncidentRow {
        action: super::super::label(&action),
        standing,
        receipt_blake3,
        detail: drill.detail,
    }
}

// r[impl memory_operations.incidents]
/// Run every positive incident drill on one root, in canonical action order.
pub(super) fn positive(root: &mut super::super::Root) -> Result<Drilled, super::super::Error> {
    let actions = neural_stream_memory_ir_core::operations::ACTIONS;
    let quarantined = quarantine(root)?;
    let fenced = fence(root)?;
    let disabled = disable_route(root)?;
    let revoked = revoke(root)?;
    let (restored, recovery_time_seconds) = restore(root)?;
    let rolled_back = rollback(root)?;
    let exported = export(root)?;
    let drills = [
        quarantined,
        fenced,
        disabled,
        revoked,
        restored,
        rolled_back,
        exported,
    ];
    debug_assert_eq!(drills.len(), actions.len());
    let rows: Vec<super::IncidentRow> = actions
        .into_iter()
        .zip(drills)
        .map(|(action, drill)| incident_row(action, drill))
        .collect();
    let failed_count = u32::try_from(rows.iter().filter(|row| row.standing != "Executed").count())
        .map_err(|_error| super::super::Error::Fixture("failed drill count"))?;
    debug_assert_eq!(rows.len(), actions.len());
    Ok(Drilled {
        rows,
        recovery_time_seconds,
        failed_count,
    })
}
