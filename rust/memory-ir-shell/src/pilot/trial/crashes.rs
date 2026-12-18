//! Crash points at commit, publication, acknowledgement, disablement, and rollback.

type Stage = neural_stream_memory_ir_core::pilot::Stage;
type Point = neural_stream_memory_ir_core::pilot::CrashPoint;
type Fault = super::super::simulator::Fault;

/// One observed crash and recovery.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct CrashRow {
    /// Stable crash identity.
    pub id: &'static str,
    /// Injected crash point.
    pub point: String,
    /// Observed interruption label, if the stage reported one.
    pub interruption: Option<String>,
    /// Repository recovery decision, where a repository plan exists.
    pub repository_decision: Option<String>,
    /// Pilot recovery class.
    pub recovery: String,
    /// Whether the interrupted effect was allowed to execute again.
    pub is_effect_replay_allowed: bool,
    /// Whether memory returned to the prior admitted state.
    pub is_memory_restored: bool,
    /// Whether an outside-world effect preceded the crash.
    pub is_external_effect_observed: bool,
    /// Durable repository writes before and after recovery.
    pub write_counts: [u32; 2],
    /// Outside-world inference effects before and after recovery.
    pub inference_counts: [u32; 2],
    /// Observed resume result.
    pub resumed: String,
    /// Whether recovery matched the frozen expectation.
    pub passed: bool,
}

/// Facts observed at one crash, before recovery.
pub(super) struct Observed {
    pub(super) interruption: Option<String>,
    pub(super) repository: Option<neural_stream_memory_ir_store_core::store::RecoveryDecision>,
    pub(super) facts: neural_stream_memory_ir_core::pilot::CrashFacts,
    pub(super) counts: [u32; 2],
}

/// Prepare a positive run through `last`.
///
/// # Errors
///
/// Returns a composition or fixture failure.
pub(super) fn prepared(
    last: Stage,
) -> Result<(super::super::Root, super::super::stages::Run), super::super::Error> {
    let mut root = super::super::compose(&super::super::declaration())?;
    let run = super::super::run_until(&mut root, super::super::stages::Control::None, last)?;
    Ok((root, run))
}

/// Crash facts for one point without an outside-world effect.
pub(super) const fn facts(
    point: Point,
    is_commit_durable: bool,
) -> neural_stream_memory_ir_core::pilot::CrashFacts {
    neural_stream_memory_ir_core::pilot::CrashFacts {
        point,
        is_commit_durable,
        is_publication_observed: false,
        is_external_effect_observed: false,
        has_idempotency_record: false,
    }
}

/// Build one row from the observed crash and the resume observation.
pub(super) fn row(
    id: &'static str,
    observed: Observed,
    host: &super::super::simulator::Host,
    resumed: (String, bool),
) -> CrashRow {
    let decision = neural_stream_memory_ir_core::pilot::classify(&observed.facts);
    CrashRow {
        id,
        point: format!("{:?}", observed.facts.point),
        interruption: observed.interruption,
        repository_decision: observed.repository.map(|value| format!("{value:?}")),
        recovery: format!("{:?}", decision.recovery),
        is_effect_replay_allowed: decision.is_effect_replay_allowed,
        is_memory_restored: decision.is_memory_restored,
        is_external_effect_observed: observed.facts.is_external_effect_observed,
        write_counts: [observed.counts[0], host.effects.memory_write_count],
        inference_counts: [observed.counts[1], host.effects.inference_count],
        resumed: resumed.0,
        passed: resumed.1,
    }
}

/// Record the outcome a durable repository keeps for one commit request at
/// its last observed phase.
pub(super) fn retain(
    host: &mut super::super::simulator::Host,
    request: &neural_stream_memory_ir_store_core::store::TransactionRequest,
    phase: neural_stream_memory_ir_store_core::store::ObservedPhase,
) {
    debug_assert!(matches!(
        request.mode,
        neural_stream_memory_ir_store_core::store::TransactionMode::Commit
    ));
    host.state
        .prior_outcomes
        .push(neural_stream_memory_ir_store_core::store::PriorOutcome {
            transaction_identity: request.transaction_identity,
            idempotency_identity: request.idempotency_identity,
            request_identity: request.request_identity,
            expected_parent: request.expected_parent,
            transition_epoch: request.new_epoch_identity,
            publication_epoch: request.new_epoch_identity,
            phase,
        });
}

/// Recompute the repository recovery decision from the pre-crash snapshot,
/// under the current authority the restarted host observes.
pub(super) fn recovery_decision(
    host: &mut super::super::simulator::Host,
    snapshot: &neural_stream_memory_ir_store_core::store::RepositoryState,
    request: &neural_stream_memory_ir_store_core::store::TransactionRequest,
    phase: neural_stream_memory_ir_store_core::store::ObservedPhase,
) -> Option<neural_stream_memory_ir_store_core::store::RecoveryDecision> {
    debug_assert_eq!(request.expected_parent, snapshot.active_epoch.identity());
    debug_assert!(matches!(
        request.mode,
        neural_stream_memory_ir_store_core::store::TransactionMode::Commit
    ));
    let decision = neural_stream_memory_ir_store_core::store::decide_transaction(
        snapshot,
        request.clone(),
        super::super::simulator::persistence::repository_policy(),
    )
    .ok()?;
    let neural_stream_memory_ir_store_core::store::TransactionDecision::Plan(plan) = decision
    else {
        return None;
    };
    let authority = crate::commit::AuthorityPort::current_authority(host, &plan).ok()?;
    neural_stream_memory_ir_store_core::store::decide_recovery(
        neural_stream_memory_ir_store_core::store::RecoveryRequest {
            plan: &plan,
            observed_phase: phase,
            observed_transaction: plan.transaction_identity,
            observed_transition_epoch: plan.epoch.identity(),
            observed_publication_epoch: plan.publication.epoch,
            current_authority: authority.facts,
            current_time: Some(authority.current_time),
        },
    )
    .ok()
}

// r[impl memory_pilot.recovery]
/// Run every crash point and its recovery.
///
/// # Errors
///
/// Returns a fixture or encoding failure outside the gates.
pub fn run() -> Result<Vec<CrashRow>, super::super::Error> {
    let rows = vec![
        commit_crash("crash-before-commit", Fault::AtomicFails)?,
        commit_crash("crash-after-commit", Fault::PublicationAuthorityExpired)?,
        commit_crash("crash-during-publication", Fault::PublicationUncertain)?,
        super::recovery::acknowledgement()?,
        super::recovery::disablement()?,
        super::recovery::rollback()?,
        super::recovery::external_effect()?,
    ];
    debug_assert_eq!(rows.len(), 7);
    debug_assert!(rows.iter().all(|crash| !crash.id.is_empty()));
    Ok(rows)
}

/// Crash point and observed repository phase produced by one injected commit fault.
const fn fault_point(
    fault: Fault,
) -> (
    Point,
    neural_stream_memory_ir_store_core::store::ObservedPhase,
) {
    if matches!(fault, Fault::PublicationAuthorityExpired) {
        (
            Point::AfterCommit,
            neural_stream_memory_ir_store_core::store::ObservedPhase::Committed,
        )
    } else if matches!(fault, Fault::PublicationUncertain) {
        (
            Point::DuringPublication,
            neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationUncertain,
        )
    } else {
        (
            Point::BeforeCommit,
            neural_stream_memory_ir_store_core::store::ObservedPhase::FailedBeforeCommit,
        )
    }
}

fn commit_crash(id: &'static str, fault: Fault) -> Result<CrashRow, super::super::Error> {
    let (mut root, mut run, observed) = interrupt_commit(fault)?;
    let resumed = super::recovery::resume_commit(&mut root, &mut run, &observed)?;
    Ok(row(id, observed, &root.host, resumed))
}

/// Crash the commit stage under `fault`, then restart: the fault ends with
/// the crashed process, a commit last observed `Committed` (durable, its
/// publication not attempted) leaves that outcome in the repository, and the
/// restarted host observes the repository recovery decision.
///
/// # Errors
///
/// Returns a composition or fixture failure.
pub(super) fn interrupt_commit(
    fault: Fault,
) -> Result<(super::super::Root, super::super::stages::Run, Observed), super::super::Error> {
    debug_assert_ne!(fault, Fault::None);
    let (mut root, mut run) = prepared(Stage::Validation)?;
    let snapshot = root.host.state.clone();
    root.host.fault = fault;
    let _bound = run.step(&mut root.host, Stage::Commit)?;
    debug_assert!(run.denial.is_none());
    let request = run
        .context
        .commit_request
        .clone()
        .ok_or(super::super::Error::Fixture("commit request"))?;
    let (point, phase) = fault_point(fault);
    root.host.fault = Fault::None;
    if phase == neural_stream_memory_ir_store_core::store::ObservedPhase::Committed {
        retain(&mut root.host, &request, phase);
    }
    let observed = Observed {
        interruption: run.interruption.clone().map(|entry| entry.1),
        repository: recovery_decision(&mut root.host, &snapshot, &request, phase),
        facts: facts(point, fault != Fault::AtomicFails),
        counts: [
            root.host.effects.memory_write_count,
            root.host.effects.inference_count,
        ],
    };
    Ok((root, run, observed))
}
