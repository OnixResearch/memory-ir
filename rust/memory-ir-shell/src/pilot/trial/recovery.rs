//! Resume paths for every crash point.

type Stage = neural_stream_memory_ir_core::pilot::Stage;
type Point = neural_stream_memory_ir_core::pilot::CrashPoint;
type Decision = neural_stream_memory_ir_store_core::store::RecoveryDecision;
/// A crashed run after its restart, with the facts observed at the crash.
type Crashed = (
    super::super::Root,
    super::super::stages::Run,
    super::crashes::Observed,
);

fn counts(host: &super::super::simulator::Host) -> [u32; 2] {
    [
        host.effects.memory_write_count,
        host.effects.inference_count,
    ]
}

/// Resume a restarted commit-stage crash exactly as the recovery decision
/// allows. After a durable commit the resume first asks the pilot effect
/// ledger again for the Commit stage's current `repository-commit`
/// authority, where the interrupted commit's admission must replay. It then
/// goes through the repository, which re-observes its own current publication
/// authority before it publishes the retained commit and records the receipt.
///
/// # Errors
///
/// Returns a fixture failure outside the recovery decision.
pub(super) fn resume_commit(
    root: &mut super::super::Root,
    run: &mut super::super::stages::Run,
    observed: &super::crashes::Observed,
) -> Result<(String, bool), super::super::Error> {
    debug_assert!(matches!(
        observed.facts.point,
        Point::BeforeCommit | Point::AfterCommit | Point::DuringPublication
    ));
    debug_assert_eq!(root.host.effects.memory_write_count, observed.counts[0]);
    let decision = neural_stream_memory_ir_core::pilot::classify(&observed.facts);
    let writes = observed.counts[0];
    match observed.facts.point {
        Point::BeforeCommit => {
            run.context.is_resume_allowed = decision.is_effect_replay_allowed;
            run.interruption = None;
            let is_bound = run.step(&mut root.host, Stage::Commit)?;
            let is_one_write = root.host.effects.memory_write_count == writes.saturating_add(1);
            let is_passed = is_bound
                && is_one_write
                && decision.recovery == neural_stream_memory_ir_core::pilot::Recovery::Retry
                && observed.repository == Some(Decision::StopBeforeCommit);
            Ok((format!("retried-commit bound={is_bound}"), is_passed))
        }
        Point::AfterCommit => {
            let request = run
                .context
                .commit_request
                .clone()
                .ok_or(super::super::Error::Fixture("commit request"))?;
            let publication = neural_stream_memory_ir_store_core::store::PublicationRequest {
                epoch: request.new_epoch_identity,
                authority_decision_identity: request.authority.decision_identity,
            };
            match root.host.authorize("repository-commit") {
                Ok(neural_stream_memory_ir_core::pilot::Admission::Replay) => {}
                Ok(admission) => {
                    return Ok((format!("repository-commit:unadmitted:{admission:?}"), false));
                }
                Err(denial) => return Ok((format!("repository-commit:{denial:?}"), false)),
            }
            let (resumed, is_published) = publish_retained(&mut root.host, request);
            let is_passed = is_published
                && root.host.effects.memory_write_count == writes
                && observed.repository == Some(Decision::Publish(publication))
                && decision.recovery == neural_stream_memory_ir_core::pilot::Recovery::Retry
                && !decision.is_effect_replay_allowed;
            Ok((resumed, is_passed))
        }
        Point::DuringPublication => {
            let is_prior_active =
                Some(root.host.state.active_epoch.identity()) == run.context.parent_epoch;
            let is_passed = is_prior_active
                && root.host.effects.memory_write_count == writes
                && decision.recovery == neural_stream_memory_ir_core::pilot::Recovery::Fallback
                && observed.repository == Some(Decision::CommittedUnpublished);
            Ok((format!("served-prior-epoch={is_prior_active}"), is_passed))
        }
        Point::AfterAcknowledgement | Point::DuringDisablement | Point::DuringRollback => {
            Ok(("not-a-commit-crash".to_string(), false))
        }
    }
}

/// Re-run a durably committed request through the repository. Its retained
/// `Committed` outcome makes it publish only under the repository's current
/// publication authority, with a recorded receipt; return the resume label
/// and whether it published.
fn publish_retained(
    host: &mut super::super::simulator::Host,
    request: neural_stream_memory_ir_store_core::store::TransactionRequest,
) -> (String, bool) {
    match crate::commit::execute_transaction(
        host,
        request,
        super::super::simulator::persistence::repository_policy(),
        &[],
    ) {
        Ok(crate::commit::ExecutionOutcome::Observed(receipt)) => (
            format!("published-missing-phase:{:?}", receipt.status),
            receipt.status == crate::commit::ExecutionStatus::Published,
        ),
        Ok(crate::commit::ExecutionOutcome::Replay(prior)) => {
            (format!("retained-unpublished:{:?}", prior.phase), false)
        }
        Err(error) => (format!("resume-failed:{error:?}"), false),
    }
}

/// Crash after the published receipt and before the caller acknowledgement.
///
/// # Errors
///
/// Returns a fixture failure outside the recovery decision.
pub(super) fn acknowledgement() -> Result<super::CrashRow, super::super::Error> {
    let (mut root, mut run) = super::crashes::prepared(Stage::Validation)?;
    let snapshot = root.host.state.clone();
    let is_bound = run.step(&mut root.host, Stage::Commit)?;
    let request = run
        .context
        .commit_request
        .clone()
        .ok_or(super::super::Error::Fixture("commit request"))?;
    debug_assert_eq!(request.expected_parent, snapshot.active_epoch.identity());
    debug_assert!(matches!(
        request.mode,
        neural_stream_memory_ir_store_core::store::TransactionMode::Commit
    ));
    let published = neural_stream_memory_ir_store_core::store::ObservedPhase::Published;
    super::crashes::retain(&mut root.host, &request, published);
    let observed = super::crashes::Observed {
        interruption: Some("crashed-before-acknowledgement".to_string()),
        repository: super::crashes::recovery_decision(
            &mut root.host,
            &snapshot,
            &request,
            published,
        ),
        facts: super::crashes::facts(Point::AfterAcknowledgement, true),
        counts: counts(&root.host),
    };
    let publications = root.host.effects.publication_count;
    let outcome = crate::commit::execute_transaction(
        &mut root.host,
        request,
        super::super::simulator::persistence::repository_policy(),
        &[],
    );
    let is_replay = matches!(outcome, Ok(crate::commit::ExecutionOutcome::Replay(_)));
    let is_passed = is_bound
        && is_replay
        && observed.repository == Some(Decision::Acknowledge)
        && root.host.effects.memory_write_count == observed.counts[0]
        && root.host.effects.publication_count == publications;
    Ok(super::crashes::row(
        "crash-after-acknowledgement",
        observed,
        &root.host,
        (format!("replayed={is_replay}"), is_passed),
    ))
}

/// Crash after the route fence and before adapter disablement.
///
/// # Errors
///
/// Returns a fixture failure outside the recovery decision.
pub(super) fn disablement() -> Result<super::CrashRow, super::super::Error> {
    let (mut root, run) = super::crashes::prepared(Stage::Invalidation)?;
    let (observed, resumed) = resume_disablement(&mut root.host, &run)?;
    Ok(super::crashes::row(
        "crash-during-disablement",
        observed,
        &root.host,
        resumed,
    ))
}

/// Fence the adapter's routes, crash, then serve the fallback and finish
/// disablement. As in the Disablement stage, route quiescence and the
/// fallback inference are each admitted in that stage before they run, and
/// every quiescence step counts as a route change.
fn resume_disablement(
    host: &mut super::super::simulator::Host,
    run: &super::super::stages::Run,
) -> Result<(super::crashes::Observed, (String, bool)), super::super::Error> {
    let manifest = run
        .context
        .manifest
        .clone()
        .ok_or(super::super::Error::Fixture("adapter manifest"))?;
    let session = crate::materialization::fixture::study::quiescence_session(&manifest)
        .map_err(|_error| super::super::Error::Fixture("quiescence session"))?;
    debug_assert!(!session.is_complete());
    let facts = super::crashes::facts(Point::DuringDisablement, true);
    host.stage = Stage::Disablement;
    if let Some(denial) = super::super::stages::admit(run, host, "route-quiescence") {
        let observed = super::crashes::Observed {
            interruption: None,
            repository: None,
            facts,
            counts: counts(host),
        };
        return Ok((observed, (denial, false)));
    }
    let fenced = host.quiescence_step(&session);
    let observed = super::crashes::Observed {
        interruption: Some(format!("crashed-after-fence failure={:?}", fenced.failure)),
        repository: None,
        facts,
        counts: counts(host),
    };
    if let Some(denial) = super::super::stages::admit(run, host, "fallback-inference") {
        return Ok((observed, (denial, false)));
    }
    let scope = host
        .routing
        .as_ref()
        .map(|facts| facts.request.scope)
        .ok_or(super::super::Error::Fixture("routing facts"))?;
    let route = crate::materialization::routing::execute(host, &manifest, scope);
    let is_fallback = matches!(
        route.decision,
        Some(neural_stream_memory_ir_core::materialization::routing::Decision::Fallback { .. })
    ) && route.accepted.is_some();
    let mut state = fenced.state;
    while !state.is_complete() {
        let attempt = host.quiescence_step(&state);
        if attempt.failure.is_some() {
            break;
        }
        state = attempt.state;
    }
    let quiescence = &host.quiescence;
    debug_assert!(quiescence.writes().is_empty());
    let is_passed = is_fallback
        && state.is_complete()
        && quiescence.fenced() == 1
        && quiescence.disabled() == 1
        && neural_stream_memory_ir_core::pilot::classify(&observed.facts).recovery
            == neural_stream_memory_ir_core::pilot::Recovery::Fallback;
    let resumed = format!(
        "fallback={is_fallback} fenced={} disabled={}",
        quiescence.fenced(),
        quiescence.disabled()
    );
    Ok((observed, (resumed, is_passed)))
}

/// Crash inside the rollback transaction before its commit.
///
/// # Errors
///
/// Returns a fixture failure outside the recovery decision.
pub(super) fn rollback() -> Result<super::CrashRow, super::super::Error> {
    let (mut root, mut run, observed) = interrupted_rollback()?;
    let resumed = compensate(&mut root.host, &mut run, &observed)?;
    Ok(super::crashes::row(
        "crash-during-rollback",
        observed,
        &root.host,
        resumed,
    ))
}

/// Run every stage through Disablement, crash the rollback transaction before
/// its commit, and restart.
fn interrupted_rollback() -> Result<Crashed, super::super::Error> {
    let (mut root, mut run) = super::crashes::prepared(Stage::Disablement)?;
    debug_assert!(run.context.parent_epoch.is_some());
    root.host.fault = super::super::simulator::Fault::AtomicFails;
    let _interrupted = run.step(&mut root.host, Stage::Rollback)?;
    debug_assert!(run.context.rollback.is_none());
    let observed = super::crashes::Observed {
        interruption: run.interruption.clone().map(|entry| entry.1),
        repository: None,
        facts: super::crashes::facts(Point::DuringRollback, false),
        counts: counts(&root.host),
    };
    root.host.fault = super::super::simulator::Fault::None;
    Ok((root, run, observed))
}

/// Compensate the crashed rollback as the recovery decision requires. The
/// interrupted rollback is not replayed: a compensating rollback runs as its
/// own admitted effect and repository transaction, and the row fails when
/// the interrupted transaction was recorded more than once.
fn compensate(
    host: &mut super::super::simulator::Host,
    run: &mut super::super::stages::Run,
    observed: &super::crashes::Observed,
) -> Result<(String, bool), super::super::Error> {
    let decision = neural_stream_memory_ir_core::pilot::classify(&observed.facts);
    let is_compensation =
        decision.recovery == neural_stream_memory_ir_core::pilot::Recovery::Compensation;
    let interrupted = host
        .repository_receipts
        .last()
        .map(|receipt| receipt.transaction_blake3.clone());
    run.context.is_resume_allowed = decision.is_effect_replay_allowed;
    run.context.is_compensation = is_compensation;
    run.interruption = None;
    let is_bound = run.step(host, Stage::Rollback)?;
    let is_hidden = run
        .context
        .rollback
        .as_ref()
        .is_some_and(|row| !row.is_claim_visible);
    let is_unreplayed = interrupted.is_some_and(|transaction| {
        host.repository_receipts
            .iter()
            .filter(|receipt| receipt.transaction_blake3 == transaction)
            .count()
            == 1
    });
    let is_passed = is_bound
        && is_hidden
        && is_unreplayed
        && host.effects.inference_count == observed.counts[1]
        && is_compensation;
    Ok((format!("compensated={is_bound}"), is_passed))
}

/// Crash after an observed fallback inference, then memory rollback.
///
/// # Errors
///
/// Returns a fixture failure outside the recovery decision.
pub(super) fn external_effect() -> Result<super::CrashRow, super::super::Error> {
    let (mut root, mut run) = super::crashes::prepared(Stage::Disablement)?;
    debug_assert!(run.context.parent_epoch.is_some());
    debug_assert!(run.context.rollback.is_none());
    let mut facts = super::crashes::facts(Point::DuringDisablement, true);
    facts.is_external_effect_observed = root.host.effects.inference_count > 0;
    let observed = super::crashes::Observed {
        interruption: Some("crashed-after-fallback-inference".to_string()),
        repository: None,
        facts,
        counts: counts(&root.host),
    };
    let decision = neural_stream_memory_ir_core::pilot::classify(&observed.facts);
    let is_bound = run.step(&mut root.host, Stage::Rollback)?;
    let disclosure = run.context.rollback.clone();
    let is_passed = is_bound
        && decision.recovery
            == neural_stream_memory_ir_core::pilot::Recovery::IrreversibleExternalEffect
        && !decision.is_effect_replay_allowed
        && root.host.effects.inference_count == observed.counts[1]
        && disclosure
            .as_ref()
            .is_some_and(|row| row.irreversible_effect_count == observed.counts[1])
        && disclosure
            .as_ref()
            .is_some_and(|row| !row.is_external_effect_reversed);
    Ok(super::crashes::row(
        "crash-after-external-effect",
        observed,
        &root.host,
        (format!("rolled-back={is_bound}"), is_passed),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;
    type Observed = super::super::crashes::Observed;

    fn before_commit() -> Result<Crashed, super::super::super::Error> {
        super::super::crashes::interrupt_commit(super::super::super::Fault::AtomicFails)
    }

    fn after_commit() -> Result<Crashed, super::super::super::Error> {
        super::super::crashes::interrupt_commit(
            super::super::super::Fault::PublicationAuthorityExpired,
        )
    }

    fn during_publication() -> Result<Crashed, super::super::super::Error> {
        super::super::crashes::interrupt_commit(super::super::super::Fault::PublicationUncertain)
    }

    // A failed stage binding cannot be reported as a successful retry.
    #[test]
    fn unbound_commit_is_not_a_successful_recovery() -> TestResult {
        let (mut root, mut run, observed) = before_commit()?;
        run.chain = neural_stream_memory_ir_core::pilot::Chain::new();

        let (_, passed) = resume_commit(&mut root, &mut run, &observed)?;

        let expected_passed = false;
        assert_eq!(passed, expected_passed);
        Ok(())
    }

    // An observed outside effect makes a before-commit retry classification invalid.
    #[test]
    fn irreversible_before_commit_effect_is_not_a_retry() -> TestResult {
        let (mut root, mut run) = super::super::crashes::prepared(Stage::Validation)?;
        let mut facts = super::super::crashes::facts(Point::BeforeCommit, false);
        facts.is_external_effect_observed = true;
        let observed = Observed {
            interruption: Some("external effect observed before commit".to_string()),
            repository: Some(Decision::StopBeforeCommit),
            facts,
            counts: counts(&root.host),
        };

        let (_, passed) = resume_commit(&mut root, &mut run, &observed)?;

        let expected_passed = false;
        assert_eq!(passed, expected_passed);
        Ok(())
    }

    // A missing repository recovery decision cannot certify the retry.
    #[test]
    fn missing_before_commit_repository_decision_fails_recovery() -> TestResult {
        let (mut root, mut run, mut observed) = before_commit()?;
        observed.repository = None;

        let (_, passed) = resume_commit(&mut root, &mut run, &observed)?;

        let expected_passed = false;
        assert_eq!(passed, expected_passed);
        Ok(())
    }

    // A durable commit observed alongside an outside effect is not classified as retryable.
    #[test]
    fn irreversible_after_commit_effect_is_not_a_retry() -> TestResult {
        let (mut root, mut run, mut observed) = after_commit()?;
        observed.facts.is_external_effect_observed = true;

        let (_, passed) = resume_commit(&mut root, &mut run, &observed)?;

        let expected_passed = false;
        assert_eq!(passed, expected_passed);
        Ok(())
    }

    // The after-commit resume publishes the retained commit through the repository,
    // which records the published receipt.
    #[test]
    fn after_commit_resume_records_one_published_receipt() -> TestResult {
        let (mut root, mut run, observed) = after_commit()?;
        let request = run.context.commit_request.clone().ok_or("commit request")?;
        let receipts = root.host.repository_receipts.len();

        let (resumed, passed) = resume_commit(&mut root, &mut run, &observed)?;

        assert_eq!(
            (resumed.as_str(), passed),
            ("published-missing-phase:Published", true)
        );
        assert_eq!(root.host.repository_receipts.len(), receipts + 1);
        let receipt = root
            .host
            .repository_receipts
            .last()
            .ok_or("resumed receipt")?;
        assert_eq!(receipt.status, crate::commit::ExecutionStatus::Published);
        assert_eq!(
            receipt.transaction_blake3,
            super::super::super::hex(request.transaction_identity.content_identity())
        );
        assert_eq!(
            receipt.publication_epoch_blake3,
            super::super::super::hex(request.new_epoch_identity.content_identity())
        );
        assert_eq!(receipt.observed_phases, ["committed", "published"]);
        let published = root
            .host
            .repository_receipts
            .iter()
            .filter(|receipt| receipt.status == crate::commit::ExecutionStatus::Published)
            .count();
        assert_eq!(published, root.host.effects.publication_count as usize);
        Ok(())
    }

    // The resume rechecks current authority: lapsed again, nothing is published.
    #[test]
    fn after_commit_resume_rechecks_current_authority() -> TestResult {
        let (mut root, mut run, observed) = after_commit()?;
        let parent = root.host.state.active_epoch.identity();
        let receipts = root.host.repository_receipts.len();
        let publications = root.host.effects.publication_count;
        root.host.fault = super::super::super::Fault::PublicationAuthorityExpired;

        let (resumed, passed) = resume_commit(&mut root, &mut run, &observed)?;

        assert_eq!(
            (resumed.as_str(), passed),
            ("retained-unpublished:Committed", false)
        );
        assert_eq!(root.host.state.active_epoch.identity(), parent);
        assert_eq!(root.host.repository_receipts.len(), receipts);
        assert_eq!(root.host.effects.publication_count, publications);
        Ok(())
    }

    // Without the Commit stage's current authority in the effect ledger, the
    // retained commit is not published.
    #[test]
    fn after_commit_resume_requires_commit_stage_authority() -> TestResult {
        let (mut root, mut run, observed) = after_commit()?;
        withdraw(&mut root.host, "repository-commit");
        let parent = root.host.state.active_epoch.identity();
        let receipts = root.host.repository_receipts.len();
        let publications = root.host.effects.publication_count;

        let (resumed, passed) = resume_commit(&mut root, &mut run, &observed)?;

        assert_eq!(
            (resumed.as_str(), passed),
            ("repository-commit:AuthorityMissing", false)
        );
        assert_eq!(root.host.state.active_epoch.identity(), parent);
        assert_eq!(root.host.repository_receipts.len(), receipts);
        assert_eq!(root.host.effects.publication_count, publications);
        Ok(())
    }

    // A resume whose commit the effect ledger never admitted is not published.
    #[test]
    fn after_commit_resume_requires_the_admitted_commit() -> TestResult {
        let (mut root, mut run, observed) = after_commit()?;
        root.host.ledger = neural_stream_memory_ir_core::pilot::Ledger::new();
        let receipts = root.host.repository_receipts.len();
        let publications = root.host.effects.publication_count;

        let (resumed, passed) = resume_commit(&mut root, &mut run, &observed)?;

        assert_eq!(
            (resumed.as_str(), passed),
            ("repository-commit:unadmitted:Execute", false)
        );
        assert_eq!(root.host.repository_receipts.len(), receipts);
        assert_eq!(root.host.effects.publication_count, publications);
        Ok(())
    }

    // A resumed publication whose pointer is not observed durable is not a retry.
    #[test]
    fn after_commit_resume_requires_a_durable_publication() -> TestResult {
        let (mut root, mut run, observed) = after_commit()?;
        let parent = root.host.state.active_epoch.identity();
        root.host.fault = super::super::super::Fault::PublicationUncertain;

        let (resumed, passed) = resume_commit(&mut root, &mut run, &observed)?;

        assert_eq!(
            (resumed.as_str(), passed),
            ("published-missing-phase:PublicationUncertain", false)
        );
        assert_eq!(root.host.state.active_epoch.identity(), parent);
        Ok(())
    }

    // The repository decision is taken under the authority the restarted host observes.
    #[test]
    fn repository_decision_follows_the_observed_authority() -> TestResult {
        let (mut root, mut run) = super::super::crashes::prepared(Stage::Validation)?;
        let snapshot = root.host.state.clone();
        let _is_bound = run.step(&mut root.host, Stage::Commit)?;
        let request = run.context.commit_request.clone().ok_or("commit request")?;
        let committed = neural_stream_memory_ir_store_core::store::ObservedPhase::Committed;
        root.host.fault = super::super::super::Fault::PublicationAuthorityExpired;

        let lapsed = super::super::crashes::recovery_decision(
            &mut root.host,
            &snapshot,
            &request,
            committed,
        );
        root.host.fault = super::super::super::Fault::None;
        let current = super::super::crashes::recovery_decision(
            &mut root.host,
            &snapshot,
            &request,
            committed,
        );

        assert_eq!(lapsed, Some(Decision::CommittedUnpublished));
        assert_eq!(
            current,
            Some(Decision::Publish(
                neural_stream_memory_ir_store_core::store::PublicationRequest {
                    epoch: request.new_epoch_identity,
                    authority_decision_identity: request.authority.decision_identity,
                }
            ))
        );
        Ok(())
    }

    // A crash before commit retains no outcome, so its retry commits once.
    #[test]
    fn before_commit_crash_retains_no_outcome_for_the_retry() -> TestResult {
        let (mut root, mut run, observed) = before_commit()?;
        assert!(root.host.state.prior_outcomes.is_empty());

        let (resumed, passed) = resume_commit(&mut root, &mut run, &observed)?;

        assert_eq!(
            (resumed.as_str(), passed),
            ("retried-commit bound=true", true)
        );
        Ok(())
    }

    // Without the retained commit outcome, the resume neither publishes nor commits again.
    #[test]
    fn after_commit_resume_requires_the_retained_commit() -> TestResult {
        let (mut root, mut run, observed) = after_commit()?;
        root.host.state.prior_outcomes.clear();
        let parent = root.host.state.active_epoch.identity();
        let writes = root.host.effects.memory_write_count;
        let publications = root.host.effects.publication_count;

        let (resumed, passed) = resume_commit(&mut root, &mut run, &observed)?;

        assert_eq!(
            (resumed.as_str(), passed),
            ("resume-failed:Domain(EpochIdentityConflict)", false)
        );
        assert_eq!(root.host.state.active_epoch.identity(), parent);
        assert_eq!(root.host.effects.memory_write_count, writes);
        assert_eq!(root.host.effects.publication_count, publications);
        Ok(())
    }

    // A repository decision to publish another epoch cannot certify the resume,
    // which publishes the retained commit's epoch.
    #[test]
    fn publication_resume_rejects_a_decision_for_another_epoch() -> TestResult {
        let (mut root, mut run, mut observed) = after_commit()?;
        let mut request = match observed.repository.take() {
            Some(Decision::Publish(request)) => request,
            _ => return Err("missing publish decision".into()),
        };
        let committed = request.epoch;
        request.epoch = super::super::super::epoch(99);
        observed.repository = Some(Decision::Publish(request));

        let (_, passed) = resume_commit(&mut root, &mut run, &observed)?;

        let expected_passed = false;
        assert_eq!(passed, expected_passed);
        assert_eq!(root.host.state.active_epoch.identity(), committed);
        Ok(())
    }

    // A changed prior epoch cannot be reported as the serving fallback.
    #[test]
    fn publication_resume_requires_the_prior_active_epoch() -> TestResult {
        let (mut root, mut run, observed) = during_publication()?;
        run.context.parent_epoch = Some(super::super::super::epoch(99));

        let (_, passed) = resume_commit(&mut root, &mut run, &observed)?;

        let expected_passed = false;
        assert_eq!(passed, expected_passed);
        Ok(())
    }

    // An observed publication changes recovery from fallback to retry.
    #[test]
    fn observed_publication_is_not_classified_as_fallback() -> TestResult {
        let (mut root, mut run, mut observed) = during_publication()?;
        observed.facts.is_publication_observed = true;

        let (_, passed) = resume_commit(&mut root, &mut run, &observed)?;

        let expected_passed = false;
        assert_eq!(passed, expected_passed);
        Ok(())
    }

    // A missing repository decision cannot certify an unpublished transaction fallback.
    #[test]
    fn missing_publication_repository_decision_fails_recovery() -> TestResult {
        let (mut root, mut run, mut observed) = during_publication()?;
        observed.repository = None;

        let (_, passed) = resume_commit(&mut root, &mut run, &observed)?;

        let expected_passed = false;
        assert_eq!(passed, expected_passed);
        Ok(())
    }

    /// Withdraw the current authority for one declared effect.
    fn withdraw(host: &mut super::super::super::simulator::Host, label: &str) {
        let effect = super::super::super::simulator::effect_identity(label);
        host.grants.retain(|fact| fact.effect != effect);
    }

    // Disablement recovery admits quiescence and the fallback inference in the
    // Disablement stage and charges every route change and inference there.
    #[test]
    fn disablement_recovery_admits_and_charges_its_effects() -> TestResult {
        let (mut root, run) = super::super::crashes::prepared(Stage::Invalidation)?;
        let admitted = root.host.ledger.admitted_effect_count();

        let (_, (resumed, passed)) = resume_disablement(&mut root.host, &run)?;

        assert_eq!(
            (resumed.as_str(), passed),
            ("fallback=true fenced=1 disabled=1", true)
        );
        assert_eq!(root.host.ledger.admitted_effect_count(), admitted + 2);
        assert_eq!(root.host.effects.route_change_count, 3);
        let late = root
            .host
            .charges
            .iter()
            .copied()
            .filter(|entry| entry.0 >= Stage::Invalidation)
            .collect::<Vec<_>>();
        assert_eq!(late, [(Stage::Disablement, 4)]);
        Ok(())
    }

    // Without current quiescence authority, no route is fenced and nothing else runs.
    #[test]
    fn disablement_recovery_without_quiescence_authority_runs_no_effect() -> TestResult {
        let (mut root, run) = super::super::crashes::prepared(Stage::Invalidation)?;
        withdraw(&mut root.host, "route-quiescence");
        let effects = root.host.effects;

        let (_, (resumed, passed)) = resume_disablement(&mut root.host, &run)?;

        assert_eq!(
            (resumed.as_str(), passed),
            ("route-quiescence:AuthorityMissing", false)
        );
        assert_eq!(root.host.effects, effects);
        assert_eq!(root.host.quiescence.fenced(), 0);
        Ok(())
    }

    // Without current fallback-inference authority, no fallback inference runs.
    #[test]
    fn disablement_recovery_without_inference_authority_runs_no_inference() -> TestResult {
        let (mut root, run) = super::super::crashes::prepared(Stage::Invalidation)?;
        withdraw(&mut root.host, "fallback-inference");
        let inferences = root.host.effects.inference_count;

        let (_, (resumed, passed)) = resume_disablement(&mut root.host, &run)?;

        assert_eq!(
            (resumed.as_str(), passed),
            ("fallback-inference:AuthorityMissing", false)
        );
        assert_eq!(root.host.effects.inference_count, inferences);
        assert_eq!(root.host.quiescence.disabled(), 0);
        Ok(())
    }

    // The crashed rollback is not replayed: a compensating rollback runs as its own
    // admitted effect and repository transaction.
    #[test]
    fn rollback_crash_compensates_without_replaying_the_interrupted_rollback() -> TestResult {
        let (mut root, mut run, observed) = interrupted_rollback()?;
        let admitted = root.host.ledger.admitted_effect_count();
        let receipts = root.host.repository_receipts.len();

        let (resumed, passed) = compensate(&mut root.host, &mut run, &observed)?;

        assert_eq!((resumed.as_str(), passed), ("compensated=true", true));
        assert_eq!(root.host.ledger.admitted_effect_count(), admitted + 1);
        assert_eq!(root.host.repository_receipts.len(), receipts + 1);
        let interrupted = root
            .host
            .repository_receipts
            .get(receipts - 1)
            .ok_or("interrupted receipt")?;
        let compensating = root
            .host
            .repository_receipts
            .last()
            .ok_or("compensating receipt")?;
        assert_eq!(
            (interrupted.status, compensating.status),
            (
                crate::commit::ExecutionStatus::FailedBeforeCommit,
                crate::commit::ExecutionStatus::Published
            )
        );
        assert_ne!(
            compensating.transaction_blake3,
            interrupted.transaction_blake3
        );
        assert!(compensating.rollback_transition);
        Ok(())
    }

    // A recorded second run of the interrupted rollback is not a compensation.
    #[test]
    fn rollback_crash_with_a_replayed_rollback_is_not_compensated() -> TestResult {
        let (mut root, mut run, observed) = interrupted_rollback()?;
        let replayed = root
            .host
            .repository_receipts
            .last()
            .cloned()
            .ok_or("interrupted receipt")?;
        root.host.repository_receipts.push(replayed);

        let (resumed, passed) = compensate(&mut root.host, &mut run, &observed)?;

        assert_eq!((resumed.as_str(), passed), ("compensated=true", false));
        Ok(())
    }

    // The compensating rollback still needs current rollback authority.
    #[test]
    fn rollback_compensation_requires_current_rollback_authority() -> TestResult {
        let (mut root, mut run, observed) = interrupted_rollback()?;
        withdraw(&mut root.host, "repository-rollback");
        let writes = root.host.effects.memory_write_count;

        let (resumed, passed) = compensate(&mut root.host, &mut run, &observed)?;

        assert_eq!((resumed.as_str(), passed), ("compensated=false", false));
        assert_eq!(
            run.denial,
            Some((
                Stage::Rollback,
                "repository-rollback:AuthorityMissing".to_string()
            ))
        );
        assert_eq!(root.host.effects.memory_write_count, writes);
        Ok(())
    }
}
