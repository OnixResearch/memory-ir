mod support;

fn prior(
    command: &neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
) -> neural_stream_memory_ir_core::admission::PriorFacts {
    neural_stream_memory_ir_core::admission::PriorFacts {
        admission_identity: command.admission_identity,
        idempotency_identity: command.idempotency_identity,
        artifact_id: command.artifact_id.clone(),
        role: command.role,
        content_identity: command.content_identity,
        source_identity: command.source.source_identity,
        provenance_identity: command.provenance_identity,
        temporal_identity: command.time.temporal_identity,
        receipt_identity: support::identity(60),
        outcome: neural_stream_memory_ir_core::admission::PriorOutcome::Accepted,
    }
}

#[test]
fn exact_replay_returns_prior_result_without_an_effect_plan() -> support::TestResult {
    let mut command =
        support::command(neural_stream_memory_ir_core::admission::EvidenceInputRole::Execution)?;
    let prior = prior(&command);
    command.prior_admissions.push(prior);
    command.authority.valid_until = 101;
    let decision = neural_stream_memory_ir_core::admission::decide(command, support::policy());
    assert!(matches!(
        decision,
        neural_stream_memory_ir_core::admission::Decision::Replay(value)
            if value.outcome == neural_stream_memory_ir_core::admission::PriorOutcome::Accepted
                && value.receipt_identity == support::identity(60)
    ));
    Ok(())
}

#[test]
fn conflicting_and_relabelled_duplicates_fail_closed() -> support::TestResult {
    let mut conflict =
        support::command(neural_stream_memory_ir_core::admission::EvidenceInputRole::Assertion)?;
    let mut conflicting_prior = prior(&conflict);
    conflicting_prior.content_identity = support::identity(99);
    conflict.prior_admissions.push(conflicting_prior);
    let mut duplicate =
        support::command(neural_stream_memory_ir_core::admission::EvidenceInputRole::Assertion)?;
    let mut duplicate_prior = prior(&duplicate);
    duplicate_prior.idempotency_identity = support::identity(98);
    duplicate.prior_admissions.push(duplicate_prior);
    let decisions = [
        neural_stream_memory_ir_core::admission::decide(conflict, support::policy()),
        neural_stream_memory_ir_core::admission::decide(duplicate, support::policy()),
    ];
    assert!(matches!(
        decisions[0],
        neural_stream_memory_ir_core::admission::Decision::Reject(value) if value.reason == neural_stream_memory_ir_core::admission::Rejection::ConflictingReplay
    ));
    assert!(matches!(
        decisions[1],
        neural_stream_memory_ir_core::admission::Decision::Reject(value) if value.reason == neural_stream_memory_ir_core::admission::Rejection::DuplicateContent
    ));
    Ok(())
}

#[test]
fn equal_content_with_changed_provenance_remains_distinct() -> support::TestResult {
    let mut command =
        support::command(neural_stream_memory_ir_core::admission::EvidenceInputRole::Observation)?;
    let mut prior = prior(&command);
    prior.idempotency_identity = support::identity(98);
    prior.provenance_identity = support::identity(97);
    prior.artifact_id = neural_stream_memory_ir_contracts_core::ArtifactId::parse("prior-evidence")
        .map_err(|_error| "artifact identity must validate")?;
    command.prior_admissions.push(prior);
    let decision = neural_stream_memory_ir_core::admission::decide(command, support::policy());
    let neural_stream_memory_ir_core::admission::Decision::Accept(plan) = decision else {
        return Err("distinct duplicate must be accepted as a linked record");
    };
    assert_eq!(
        plan.duplicate_of
            .as_ref()
            .map(neural_stream_memory_ir_contracts_core::ArtifactId::as_str),
        Some("prior-evidence")
    );
    assert_eq!(plan.events.len(), 2);
    Ok(())
}

// Replay precedence and the duplicate link are deterministic: the smallest
// distinct artifact identity is linked, a same-context duplicate outranks a
// distinct one, and a conflicting retry outranks both.
#[test]
fn replay_precedence_and_duplicate_link_are_deterministic() -> support::TestResult {
    use neural_stream_memory_ir_core::admission::{decide, Decision, EvidenceInputRole, Rejection};
    let mut linked = support::command(EvidenceInputRole::Observation)?;
    let mut later = prior(&linked);
    later.admission_identity = support::identity(90);
    later.idempotency_identity = support::identity(98);
    later.provenance_identity = support::identity(97);
    later.artifact_id = neural_stream_memory_ir_contracts_core::ArtifactId::parse("zulu-evidence")
        .map_err(|_error| "artifact must validate")?;
    let mut earlier = prior(&linked);
    earlier.admission_identity = support::identity(89);
    earlier.idempotency_identity = support::identity(96);
    earlier.provenance_identity = support::identity(95);
    earlier.artifact_id =
        neural_stream_memory_ir_contracts_core::ArtifactId::parse("alpha-evidence")
            .map_err(|_error| "artifact must validate")?;
    linked.prior_admissions.push(later);
    linked.prior_admissions.push(earlier);
    let Decision::Accept(plan) = decide(linked, support::policy()) else {
        return Err("distinct duplicates must be accepted as linked records");
    };
    assert_eq!(
        plan.duplicate_of
            .as_ref()
            .map(neural_stream_memory_ir_contracts_core::ArtifactId::as_str),
        Some("alpha-evidence")
    );

    let mut duplicate = support::command(EvidenceInputRole::Observation)?;
    let mut same_context = prior(&duplicate);
    same_context.admission_identity = support::identity(88);
    same_context.idempotency_identity = support::identity(94);
    let mut distinct = prior(&duplicate);
    distinct.admission_identity = support::identity(87);
    distinct.idempotency_identity = support::identity(93);
    distinct.provenance_identity = support::identity(92);
    distinct.artifact_id =
        neural_stream_memory_ir_contracts_core::ArtifactId::parse("other-evidence")
            .map_err(|_error| "artifact must validate")?;
    duplicate.prior_admissions.push(same_context);
    duplicate.prior_admissions.push(distinct);
    assert!(matches!(
        decide(duplicate, support::policy()),
        Decision::Reject(value) if value.reason == Rejection::DuplicateContent
    ));

    let mut conflict = support::command(EvidenceInputRole::Observation)?;
    let mut retried = prior(&conflict);
    retried.admission_identity = support::identity(86);
    retried.content_identity = support::identity(91);
    let mut same_context = prior(&conflict);
    same_context.admission_identity = support::identity(85);
    same_context.idempotency_identity = support::identity(93);
    conflict.prior_admissions.push(retried);
    conflict.prior_admissions.push(same_context);
    assert!(matches!(
        decide(conflict, support::policy()),
        Decision::Reject(value) if value.reason == Rejection::ConflictingReplay
    ));
    Ok(())
}

// A prior that names the command's own artifact is never the duplicate link:
// the link goes to the smallest other distinct artifact, in any input order,
// and to none when the command's own artifact is the only candidate.
#[test]
fn duplicate_link_never_names_the_commands_own_artifact() -> support::TestResult {
    use neural_stream_memory_ir_core::admission::{decide, Decision, Event, EvidenceInputRole};

    let link = |command| -> Result<(Option<String>, Vec<Event>), &'static str> {
        let Decision::Accept(plan) = decide(command, support::policy()) else {
            return Err("distinct equal content must be accepted");
        };
        Ok((
            plan.duplicate_of
                .as_ref()
                .map(|artifact| artifact.as_str().to_string()),
            plan.events,
        ))
    };
    let distinct =
        |command: &neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
         byte: u8,
         artifact: &str|
         -> Result<neural_stream_memory_ir_core::admission::PriorFacts, &'static str> {
            let mut value = prior(command);
            value.admission_identity = support::identity(byte);
            value.idempotency_identity = support::identity(byte.wrapping_add(1));
            value.provenance_identity = support::identity(byte.wrapping_add(2));
            value.artifact_id = neural_stream_memory_ir_contracts_core::ArtifactId::parse(artifact)
                .map_err(|_error| "artifact must validate")?;
            Ok(value)
        };
    let linked = vec![Event::Accepted, Event::DuplicateContentDistinguished];

    let mut other = support::command(EvidenceInputRole::Observation)?;
    let other_prior = distinct(&other, 90, "prior-evidence")?;
    other.prior_admissions.push(other_prior);
    assert_eq!(
        link(other)?,
        (Some("prior-evidence".to_string()), linked.clone())
    );

    let mut own = support::command(EvidenceInputRole::Observation)?;
    let own_prior = distinct(&own, 90, "evidence-1")?;
    own.prior_admissions.push(own_prior);
    assert_eq!(link(own)?, (None, vec![Event::Accepted]));

    let mut both = support::command(EvidenceInputRole::Observation)?;
    let own_prior = distinct(&both, 90, "evidence-1")?;
    let later_prior = distinct(&both, 80, "zulu-evidence")?;
    both.prior_admissions.push(own_prior);
    both.prior_admissions.push(later_prior);
    let mut reversed = both.clone();
    reversed.prior_admissions.reverse();
    assert_eq!(
        link(both)?,
        (Some("zulu-evidence".to_string()), linked.clone())
    );
    assert_eq!(link(reversed)?, (Some("zulu-evidence".to_string()), linked));
    Ok(())
}

// Only an accepted prior produced an artifact, so only an accepted prior can
// be the duplicate link: rejected and quarantined priors are skipped, in any
// input order.
#[test]
fn duplicate_link_names_only_an_accepted_prior() -> support::TestResult {
    use neural_stream_memory_ir_core::admission::{
        decide, Decision, Event, EvidenceInputRole, PriorOutcome,
    };

    let link = |command| -> Result<(Option<String>, Vec<Event>), &'static str> {
        let Decision::Accept(plan) = decide(command, support::policy()) else {
            return Err("distinct equal content must be accepted");
        };
        Ok((
            plan.duplicate_of
                .as_ref()
                .map(|artifact| artifact.as_str().to_string()),
            plan.events,
        ))
    };
    let distinct =
        |command: &neural_stream_memory_ir_core::admission::AdmitEvidenceCommand,
         byte: u8,
         artifact: &str,
         outcome: PriorOutcome|
         -> Result<neural_stream_memory_ir_core::admission::PriorFacts, &'static str> {
            let mut value = prior(command);
            value.admission_identity = support::identity(byte);
            value.idempotency_identity = support::identity(byte.wrapping_add(1));
            value.provenance_identity = support::identity(byte.wrapping_add(2));
            value.artifact_id = neural_stream_memory_ir_contracts_core::ArtifactId::parse(artifact)
                .map_err(|_error| "artifact must validate")?;
            value.outcome = outcome;
            Ok(value)
        };
    let linked = vec![Event::Accepted, Event::DuplicateContentDistinguished];

    let mut accepted = support::command(EvidenceInputRole::Observation)?;
    let accepted_prior = distinct(&accepted, 90, "prior-evidence", PriorOutcome::Accepted)?;
    accepted.prior_admissions.push(accepted_prior);
    assert_eq!(
        link(accepted)?,
        (Some("prior-evidence".to_string()), linked.clone())
    );

    for outcome in [PriorOutcome::Rejected, PriorOutcome::Quarantined] {
        let mut unpublished = support::command(EvidenceInputRole::Observation)?;
        let unpublished_prior = distinct(&unpublished, 90, "prior-evidence", outcome)?;
        unpublished.prior_admissions.push(unpublished_prior);
        assert_eq!(
            link(unpublished)?,
            (None, vec![Event::Accepted]),
            "{outcome:?} prior must not be linked"
        );

        let mut mixed = support::command(EvidenceInputRole::Observation)?;
        let earlier_prior = distinct(&mixed, 90, "alpha-evidence", outcome)?;
        let later_prior = distinct(&mixed, 80, "zulu-evidence", PriorOutcome::Accepted)?;
        mixed.prior_admissions.push(earlier_prior);
        mixed.prior_admissions.push(later_prior);
        let mut reversed = mixed.clone();
        reversed.prior_admissions.reverse();
        assert_eq!(
            link(mixed)?,
            (Some("zulu-evidence".to_string()), linked.clone())
        );
        assert_eq!(
            link(reversed)?,
            (Some("zulu-evidence".to_string()), linked.clone())
        );
    }
    Ok(())
}

// Replay identity, artifact, role, source, and temporal bindings distinguish conflicts from duplicates.
#[test]
fn replay_compares_every_request_and_context_binding() -> support::TestResult {
    use neural_stream_memory_ir_core::admission::{decide, Decision, EvidenceInputRole, Rejection};

    let mut changed_admission = support::command(EvidenceInputRole::Assertion)?;
    let mut prior_admission = prior(&changed_admission);
    prior_admission.admission_identity = support::identity(90);
    changed_admission.prior_admissions.push(prior_admission);
    assert!(matches!(
        decide(changed_admission, support::policy()),
        Decision::Reject(value) if value.reason == Rejection::ConflictingReplay
    ));

    let mut changed_artifact = support::command(EvidenceInputRole::Assertion)?;
    let mut prior_artifact = prior(&changed_artifact);
    prior_artifact.artifact_id =
        neural_stream_memory_ir_contracts_core::ArtifactId::parse("prior-artifact")
            .map_err(|_error| "artifact identity must validate")?;
    changed_artifact.prior_admissions.push(prior_artifact);
    assert!(matches!(
        decide(changed_artifact, support::policy()),
        Decision::Reject(value) if value.reason == Rejection::ConflictingReplay
    ));

    let mut changed_role = support::command(EvidenceInputRole::Assertion)?;
    let mut prior_role = prior(&changed_role);
    prior_role.idempotency_identity = support::identity(98);
    prior_role.role = EvidenceInputRole::Observation;
    prior_role.artifact_id =
        neural_stream_memory_ir_contracts_core::ArtifactId::parse("role-context")
            .map_err(|_error| "artifact identity must validate")?;
    changed_role.prior_admissions.push(prior_role);
    assert!(matches!(
        decide(changed_role, support::policy()),
        Decision::Accept(plan)
            if plan.duplicate_of.as_ref().map(
                neural_stream_memory_ir_contracts_core::ArtifactId::as_str
            ) == Some("role-context")
    ));

    let mut changed_source = support::command(EvidenceInputRole::Assertion)?;
    let mut prior_source = prior(&changed_source);
    prior_source.idempotency_identity = support::identity(98);
    prior_source.source_identity = support::identity(99);
    prior_source.artifact_id =
        neural_stream_memory_ir_contracts_core::ArtifactId::parse("source-context")
            .map_err(|_error| "artifact identity must validate")?;
    changed_source.prior_admissions.push(prior_source);
    assert!(matches!(
        decide(changed_source, support::policy()),
        Decision::Accept(plan)
            if plan.duplicate_of.as_ref().map(
                neural_stream_memory_ir_contracts_core::ArtifactId::as_str
            ) == Some("source-context")
    ));

    let mut changed_time = support::command(EvidenceInputRole::Assertion)?;
    let mut prior_time = prior(&changed_time);
    prior_time.idempotency_identity = support::identity(98);
    prior_time.temporal_identity = support::identity(99);
    prior_time.artifact_id =
        neural_stream_memory_ir_contracts_core::ArtifactId::parse("time-context")
            .map_err(|_error| "artifact identity must validate")?;
    changed_time.prior_admissions.push(prior_time);
    assert!(matches!(
        decide(changed_time, support::policy()),
        Decision::Accept(plan)
            if plan.duplicate_of.as_ref().map(
                neural_stream_memory_ir_contracts_core::ArtifactId::as_str
            ) == Some("time-context")
    ));

    Ok(())
}
