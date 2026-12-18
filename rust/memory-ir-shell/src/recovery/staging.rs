//! Staged restore application flow.
//!
//! Restore always stages into isolation and publishes only through a current
//! authority binding. Neither a plan nor an observation grants publish
//! authority, and a staged copy is never reported as a published restore.

/// Complete isolated-restore application request.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RestoreRequest {
    /// Exact retry identities.
    pub retry: super::flow::Retry,
    /// Identity of this restore attempt.
    pub restore_identity: neural_stream_memory_ir_core::recovery::RestoreIdentity,
    /// Backup whose payload is staged.
    pub backup_identity: neural_stream_memory_ir_core::recovery::BackupIdentity,
    /// Exact epoch and canonical identities the backup binds.
    pub binding: neural_stream_memory_ir_core::recovery::EpochBinding,
    /// Reviewed repository policy identity bound by the backup.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current external authority observation, when one was obtained.
    pub authority: Option<neural_stream_memory_ir_core::recovery::AuthorityFacts>,
    /// Explicit current time. The shell never invents one.
    pub current_time: Option<i64>,
    /// Bounded measurements supplied by the drill.
    pub observation: neural_stream_memory_ir_core::recovery::RestoreObservation,
    /// Exact adapter identity retained in the receipt.
    pub adapter_identity: String,
    /// Injected fault label, when this is a bounded drill.
    pub fault: Option<&'static str>,
}

/// Stage, admit, and record one isolated restore.
///
/// A request the core rejects on its own facts, or whose recovery point or
/// clock window cannot be measured, is rejected before anything is staged.
/// A staged copy that reports a hold with the all-zero identity is refused
/// after staging ("staged-hold-absent"), and an active-pointer port that
/// fails after staging leaves a recorded stopped publication
/// ("publication-unobserved"); an exact retry replays either.
///
/// After [`super::Failure::Unrecorded`] the restore may already be published,
/// and the active-pointer port cannot tell whether another epoch was
/// published since. Running the restore again would publish its epoch over
/// that one, so record the carried receipt with [`super::record_unrecorded`].
pub fn execute_restore<Host>(
    host: &mut Host,
    request: RestoreRequest,
) -> Result<super::flow::Outcome, super::Failure>
where
    Host: crate::commit::ActivePointerPort + super::ports::RestorePort + super::ports::ReceiptPort,
{
    let header = super::flow::header_of(
        &request.retry,
        super::flow::HeaderSpec {
            operation: "restore",
            adapter_identity: &request.adapter_identity,
        },
    );
    if let Some(outcome) = super::flow::prior_outcome(host, &header)? {
        return Ok(outcome);
    }
    let mut receipt = super::evidence::blank(header);
    receipt.fault = request.fault;
    debug_assert!(!receipt.write_authority_claimed);
    debug_assert!(!receipt.availability_claimed);
    // A request rejected on its own facts, or on a recovery point or clock
    // window no measurement accepts, is rejected before staging, so it stages
    // nothing that no receipt records.
    neural_stream_memory_ir_core::recovery::check_restore_request(
        request.restore_identity,
        request.backup_identity,
        &request.binding,
        request.policy_identity,
        request.authority,
    )?;
    neural_stream_memory_ir_core::recovery::measure(
        request.observation.point,
        request.observation.clock,
    )?;
    // Every receipt from here on, refused or admitted, names the authority
    // the request supplied and the window it was observed valid for.
    super::evidence::binding::bind_authority(&mut receipt, request.authority);
    let staging = host
        .stage_restore(&super::ports::RestoreStageRequest {
            backup_identity: request.backup_identity,
            epoch: request.binding.epoch,
            adapter_identity: request.adapter_identity.clone(),
            policy_identity: request.policy_identity,
        })
        .map_err(|_failure| super::Failure::PortAdapter)?;
    if !staging.is_complete {
        return refuse_staged(
            host,
            receipt,
            &request,
            &staging.staged,
            "staging-interrupted",
        );
    }
    // A staged copy held under the all-zero hold identity names no hold. It
    // was staged already, so it is refused with a receipt rather than
    // rejected as malformed input, and an exact retry replays the refusal
    // instead of staging again.
    if matches!(
        staging.staged.retention,
        neural_stream_memory_ir_core::recovery::RetentionClass::Held { hold_identity }
            if hold_identity.digest_bytes() == [0; 32]
    ) {
        return refuse_staged(
            host,
            receipt,
            &request,
            &staging.staged,
            "staged-hold-absent",
        );
    }
    let facts = neural_stream_memory_ir_core::recovery::RestoreRequest {
        restore_identity: request.restore_identity,
        backup_identity: request.backup_identity,
        binding: request.binding,
        policy_identity: request.policy_identity,
        staged: staging.staged,
        authority: request.authority,
        current_time: request.current_time,
    };
    match neural_stream_memory_ir_core::recovery::decide_restore(&facts, request.observation)? {
        neural_stream_memory_ir_core::recovery::RestoreDecision::Refuse(refusal) => {
            receipt.decision = "refuse";
            receipt.refusal = Some(super::labels::restore_refusal_label(refusal));
            super::evidence::binding::bind_restore_request(
                &mut receipt,
                &request,
                &staging.staged,
            )?;
        }
        neural_stream_memory_ir_core::recovery::RestoreDecision::Stage(plan) => {
            record_staged(
                &mut receipt,
                &plan,
                &staging.staged,
                &request.adapter_identity,
            );
        }
        neural_stream_memory_ir_core::recovery::RestoreDecision::Publish(plan) => {
            let publication = publish(host, &plan)?;
            record_staged(
                &mut receipt,
                &plan,
                &staging.staged,
                &request.adapter_identity,
            );
            record_publication(&mut receipt, publication);
        }
    }
    super::flow::finish(host, request.retry, receipt)
}

/// Record a refusal reached after staging, binding the request and the
/// staged facts.
fn refuse_staged<Host>(
    host: &mut Host,
    mut receipt: super::evidence::Receipt,
    request: &RestoreRequest,
    staged: &neural_stream_memory_ir_core::recovery::StagedRestore,
    refusal: &'static str,
) -> Result<super::flow::Outcome, super::Failure>
where
    Host: super::ports::ReceiptPort,
{
    receipt.decision = "refuse";
    receipt.refusal = Some(refusal);
    super::evidence::binding::bind_restore_request(&mut receipt, request, staged)?;
    super::flow::finish(host, request.retry, receipt)
}

/// What the active-pointer port reported for one admitted restore.
enum Publication {
    /// The plan requested no publication.
    NotPlanned,
    /// The port failed for the requested epoch, so whether the active pointer
    /// moved is unknown.
    Unobserved(neural_stream_memory_ir_store_core::store::EpochIdentity),
    /// The port observed the requested epoch.
    Observed(crate::commit::PointerObservation),
}

/// Publish one admitted restore epoch through the active-pointer port.
///
/// A port failure is not an error: the restore is already staged and the
/// pointer may have moved, so it is recorded as a stopped publication and an
/// exact retry replays that receipt instead of publishing again.
fn publish<Host>(
    host: &mut Host,
    plan: &neural_stream_memory_ir_core::recovery::RestorePlan,
) -> Result<Publication, super::Failure>
where
    Host: crate::commit::ActivePointerPort,
{
    let Some(publication) = plan.publication else {
        debug_assert!(plan.publication.is_none());
        return Ok(Publication::NotPlanned);
    };
    let Ok(observation) = host.publish_active(publication) else {
        return Ok(Publication::Unobserved(publication.epoch));
    };
    if observation.epoch != publication.epoch {
        return Err(super::Failure::ObservationMismatch);
    }
    Ok(Publication::Observed(observation))
}

/// Record one admitted staging result with its bounded measurements and the
/// identity of the restore adapter that staged it.
fn record_staged(
    receipt: &mut super::evidence::Receipt,
    plan: &neural_stream_memory_ir_core::recovery::RestorePlan,
    staged: &neural_stream_memory_ir_core::recovery::StagedRestore,
    adapter_identity: &str,
) {
    receipt.status = super::evidence::Status::Staged;
    receipt.decision = "stage";
    super::evidence::binding::bind_restore(receipt, plan, staged);
    receipt.effects.push(super::evidence::Effect {
        class: "restore",
        subject: format!(
            "restore:{}",
            super::evidence::identity_hex(plan.restore_identity.content_identity())
        ),
        action: "stage",
        adapter_identity: Some(adapter_identity.to_string()),
        outcome: "staged",
        is_observed: true,
    });
    debug_assert!(receipt.is_staging_isolated == Some(true));
}

/// Record the observed active-pointer publication, when it happened.
fn record_publication(receipt: &mut super::evidence::Receipt, publication: Publication) {
    let observed = match publication {
        Publication::NotPlanned => {
            receipt.status = super::evidence::Status::PublicationStopped;
            return;
        }
        Publication::Unobserved(epoch) => {
            receipt.status = super::evidence::Status::PublicationStopped;
            receipt.refusal = Some("publication-unobserved");
            receipt.publication_epoch_blake3 =
                Some(super::evidence::identity_hex(epoch.content_identity()));
            return;
        }
        Publication::Observed(observed) => observed,
    };
    bind_publication_observation(receipt, &observed);
    match (observed.phase, observed.durability_observed) {
        (neural_stream_memory_ir_store_core::store::ObservedPhase::Published, true) => {
            receipt.status = super::evidence::Status::RestorePublished;
            receipt.decision = "publish";
            receipt.is_observed = true;
        }
        _ => {
            receipt.status = super::evidence::Status::PublicationStopped;
            receipt.refusal = Some("publication-not-published");
        }
    }
}

/// Bind the adapter's observed epoch and phase even when durability was not observed.
fn bind_publication_observation(
    receipt: &mut super::evidence::Receipt,
    observed: &crate::commit::PointerObservation,
) {
    receipt.publication_epoch_blake3 = Some(super::evidence::identity_hex(
        observed.epoch.content_identity(),
    ));
    receipt.publication_phase = Some(super::labels::phase_label(observed.phase));
}

#[cfg(test)]
mod tests {
    #[test]
    fn published_phase_without_durability_cannot_claim_restoration() {
        let mut receipt = super::super::evidence::blank(super::super::evidence::Header {
            operation: "restore",
            request_identity: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                [1; 32],
            ),
            idempotency_identity:
                neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([2; 32]),
            adapter_identity: "fixture.active-pointer",
        });
        super::record_publication(
            &mut receipt,
            super::Publication::Observed(crate::commit::PointerObservation {
                epoch: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
                    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([3; 32]),
                ),
                phase: neural_stream_memory_ir_store_core::store::ObservedPhase::Published,
                adapter_identity: "fixture.active-pointer".to_string(),
                durability_observed: false,
            }),
        );
        assert_eq!(
            receipt.status,
            super::super::evidence::Status::PublicationStopped
        );
        assert_eq!(receipt.refusal, Some("publication-not-published"));
        assert!(!receipt.is_observed);
    }

    // A publication the plan never requested is recorded as a stopped publication.
    #[test]
    fn missing_publication_observation_records_stopped_status() {
        let mut receipt = super::super::evidence::blank(super::super::evidence::Header {
            operation: "restore",
            request_identity: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                [1; 32],
            ),
            idempotency_identity:
                neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([2; 32]),
            adapter_identity: "fixture.active-pointer",
        });

        super::record_publication(&mut receipt, super::Publication::NotPlanned);

        assert_eq!(
            receipt.status,
            super::super::evidence::Status::PublicationStopped
        );
        assert_eq!(receipt.decision, "deny");
        assert!(!receipt.is_observed);
    }
}
