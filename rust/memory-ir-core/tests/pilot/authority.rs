fn policy() -> neural_stream_memory_ir_core::pilot::EffectPolicy {
    neural_stream_memory_ir_core::pilot::EffectPolicy {
        declared: vec![
            (
                neural_stream_memory_ir_core::pilot::Stage::Commit,
                super::support::id(50),
            ),
            (
                neural_stream_memory_ir_core::pilot::Stage::Skill,
                super::support::id(51),
            ),
            (
                neural_stream_memory_ir_core::pilot::Stage::Rollback,
                super::support::id(52),
            ),
        ],
        authority_epoch: super::support::id(90),
        ceilings: super::support::CEILINGS,
    }
}

fn request(
    stage: neural_stream_memory_ir_core::pilot::Stage,
    effect_byte: u8,
) -> neural_stream_memory_ir_core::pilot::EffectRequest {
    neural_stream_memory_ir_core::pilot::EffectRequest {
        stage,
        effect: super::support::id(effect_byte),
        authority: Some(neural_stream_memory_ir_core::pilot::AuthorityFact {
            stage,
            effect: super::support::id(effect_byte),
            authority_epoch: super::support::id(90),
        }),
        idempotency: Some(super::support::id(effect_byte.wrapping_add(60))),
        resource_bytes: 512,
        tool_call_count: 1,
    }
}

// r[verify memory_pilot.authority]
#[test]
fn authorized_effects_execute_once_and_replay_by_idempotency() {
    let ledger = neural_stream_memory_ir_core::pilot::Ledger::new();
    let commit = request(neural_stream_memory_ir_core::pilot::Stage::Commit, 50);
    let (ledger, first) = ledger.admit(&policy(), &commit);
    assert_eq!(
        first,
        Ok(neural_stream_memory_ir_core::pilot::Admission::Execute)
    );
    let (ledger, second) = ledger.admit(&policy(), &commit);
    assert_eq!(
        second,
        Ok(neural_stream_memory_ir_core::pilot::Admission::Replay)
    );
    assert_eq!(ledger.admitted_effect_count(), 1);
    assert_eq!(ledger.tool_call_count(), 1);
}

// r[verify memory_pilot.authority]
#[test]
fn missing_trainer_grant_blocks_every_dependent_effect() {
    let ledger = neural_stream_memory_ir_core::pilot::Ledger::new();
    let mut skill = request(neural_stream_memory_ir_core::pilot::Stage::Skill, 51);
    skill.authority = None;
    let (ledger, skill_outcome) = ledger.admit(&policy(), &skill);
    assert_eq!(
        skill_outcome,
        Err(neural_stream_memory_ir_core::pilot::EffectDenial::AuthorityMissing)
    );
    let rollback = request(neural_stream_memory_ir_core::pilot::Stage::Rollback, 52);
    let (ledger, rollback_outcome) = ledger.admit(&policy(), &rollback);
    assert_eq!(
        rollback_outcome,
        Err(
            neural_stream_memory_ir_core::pilot::EffectDenial::DependentOfDenied(
                neural_stream_memory_ir_core::pilot::Stage::Skill
            )
        )
    );
    let commit = request(neural_stream_memory_ir_core::pilot::Stage::Commit, 50);
    let (ledger, commit_outcome) = ledger.admit(&policy(), &commit);
    assert_eq!(
        commit_outcome,
        Ok(neural_stream_memory_ir_core::pilot::Admission::Execute)
    );
    assert_eq!(ledger.admitted_effect_count(), 1);
}

// r[verify memory_pilot.controls]
#[test]
fn undeclared_stale_and_misbound_effects_are_denied() {
    let undeclared = request(neural_stream_memory_ir_core::pilot::Stage::Skill, 53);
    let mut stale = request(neural_stream_memory_ir_core::pilot::Stage::Skill, 51);
    stale.authority = stale.authority.map(|mut fact| {
        fact.authority_epoch = super::support::id(89);
        fact
    });
    let mut wrong_stage = request(neural_stream_memory_ir_core::pilot::Stage::Skill, 51);
    wrong_stage.authority =
        request(neural_stream_memory_ir_core::pilot::Stage::Commit, 51).authority;
    let mut unkeyed = request(neural_stream_memory_ir_core::pilot::Stage::Skill, 51);
    unkeyed.idempotency = None;
    assert!(neural_stream_memory_ir_core::pilot::Ledger::new()
        .admit(
            &policy(),
            &request(neural_stream_memory_ir_core::pilot::Stage::Skill, 51)
        )
        .1
        .is_ok());
    let denials = [undeclared, stale, wrong_stage, unkeyed].map(|offered| {
        neural_stream_memory_ir_core::pilot::Ledger::new()
            .admit(&policy(), &offered)
            .1
    });
    assert_eq!(
        denials,
        [
            Err(neural_stream_memory_ir_core::pilot::EffectDenial::UndeclaredEffect),
            Err(neural_stream_memory_ir_core::pilot::EffectDenial::AuthorityStale),
            Err(neural_stream_memory_ir_core::pilot::EffectDenial::AuthorityWrongStage),
            Err(neural_stream_memory_ir_core::pilot::EffectDenial::IdempotencyMissing),
        ]
    );
}

// r[verify memory_pilot.authority]
#[test]
fn ceilings_bound_tool_calls_and_resources() {
    let mut greedy = request(neural_stream_memory_ir_core::pilot::Stage::Commit, 50);
    greedy.tool_call_count = 7;
    let mut heavy = request(neural_stream_memory_ir_core::pilot::Stage::Commit, 50);
    heavy.resource_bytes = 4097;
    let (ledger, greedy_outcome) =
        neural_stream_memory_ir_core::pilot::Ledger::new().admit(&policy(), &greedy);
    assert_eq!(
        greedy_outcome,
        Err(neural_stream_memory_ir_core::pilot::EffectDenial::ToolCallCeiling)
    );
    assert_eq!(
        neural_stream_memory_ir_core::pilot::Ledger::new()
            .admit(&policy(), &heavy)
            .1,
        Err(neural_stream_memory_ir_core::pilot::EffectDenial::ResourceCeiling)
    );
    let mut exact = request(neural_stream_memory_ir_core::pilot::Stage::Commit, 50);
    exact.resource_bytes = 4096;
    assert_eq!(
        neural_stream_memory_ir_core::pilot::Ledger::new()
            .admit(&policy(), &exact)
            .1,
        Ok(neural_stream_memory_ir_core::pilot::Admission::Execute)
    );
    assert_eq!(
        ledger.blocked_from(),
        Some(neural_stream_memory_ir_core::pilot::Stage::Commit)
    );
}

// A denial blocks its own stage as well as later ones, and both ceilings admit
// the request that lands exactly on the bound.
#[test]
fn a_denied_stage_blocks_itself_and_ceilings_are_inclusive() {
    let mut skill = request(neural_stream_memory_ir_core::pilot::Stage::Skill, 51);
    skill.authority = None;
    let (ledger, _) = neural_stream_memory_ir_core::pilot::Ledger::new().admit(&policy(), &skill);
    let retry = request(neural_stream_memory_ir_core::pilot::Stage::Skill, 51);
    assert_eq!(
        ledger.admit(&policy(), &retry).1,
        Err(
            neural_stream_memory_ir_core::pilot::EffectDenial::DependentOfDenied(
                neural_stream_memory_ir_core::pilot::Stage::Skill
            )
        )
    );

    let single_effect = neural_stream_memory_ir_core::pilot::EffectPolicy {
        ceilings: neural_stream_memory_ir_core::pilot::Ceilings {
            protected_effect_count: 1,
            tool_call_count: 6,
            resource_bytes: 4096,
        },
        ..policy()
    };
    let commit = request(neural_stream_memory_ir_core::pilot::Stage::Commit, 50);
    let (ledger, first) =
        neural_stream_memory_ir_core::pilot::Ledger::new().admit(&single_effect, &commit);
    assert_eq!(
        first,
        Ok(neural_stream_memory_ir_core::pilot::Admission::Execute)
    );
    let second = request(neural_stream_memory_ir_core::pilot::Stage::Skill, 51);
    assert_eq!(
        ledger.admit(&single_effect, &second).1,
        Err(neural_stream_memory_ir_core::pilot::EffectDenial::EffectCeiling)
    );

    let single_tool = neural_stream_memory_ir_core::pilot::EffectPolicy {
        ceilings: neural_stream_memory_ir_core::pilot::Ceilings {
            protected_effect_count: 4,
            tool_call_count: 1,
            resource_bytes: 4096,
        },
        ..policy()
    };
    let (ledger, first) =
        neural_stream_memory_ir_core::pilot::Ledger::new().admit(&single_tool, &commit);
    assert_eq!(
        first,
        Ok(neural_stream_memory_ir_core::pilot::Admission::Execute)
    );
    assert_eq!(
        ledger.admit(&single_tool, &second).1,
        Err(neural_stream_memory_ir_core::pilot::EffectDenial::ToolCallCeiling)
    );
}

// One idempotency identity may not be reused for a different effect.
#[test]
fn reusing_an_idempotency_identity_for_another_effect_is_a_conflict() {
    let ledger = neural_stream_memory_ir_core::pilot::Ledger::new();
    let first = request(neural_stream_memory_ir_core::pilot::Stage::Commit, 50);
    let (ledger, admitted) = ledger.admit(&policy(), &first);
    assert_eq!(
        admitted,
        Ok(neural_stream_memory_ir_core::pilot::Admission::Execute)
    );
    let mut second = request(neural_stream_memory_ir_core::pilot::Stage::Skill, 51);
    second.idempotency = first.idempotency;
    assert_eq!(
        ledger.admit(&policy(), &second).1,
        Err(neural_stream_memory_ir_core::pilot::EffectDenial::IdempotencyConflict)
    );
}

// The ledger keeps the earliest denied stage, so dependents of it stay blocked.
#[test]
fn the_earliest_denied_stage_remains_the_block() {
    use neural_stream_memory_ir_core::pilot::{EffectDenial, Ledger, Stage};

    let ledger = Ledger::new()
        .deny_stage(Stage::Admission)
        .deny_stage(Stage::Skill);
    let early = request(Stage::Admission, 50);
    assert_eq!(
        ledger.clone().admit(&policy(), &early).1,
        Err(EffectDenial::DependentOfDenied(Stage::Admission))
    );
    let later = request(Stage::Skill, 51);
    assert_eq!(
        ledger.admit(&policy(), &later).1,
        Err(EffectDenial::DependentOfDenied(Stage::Admission))
    );
}

// The authority fact must name the requested effect and a bound epoch.
#[test]
fn wrong_effect_and_unbound_epoch_are_denied() {
    use neural_stream_memory_ir_core::pilot::{EffectDenial, Ledger, Stage};

    let mut wrong_effect = request(Stage::Skill, 51);
    if let Some(fact) = wrong_effect.authority.as_mut() {
        fact.effect = super::support::id(52);
    }
    assert_eq!(
        Ledger::new().admit(&policy(), &wrong_effect).1,
        Err(EffectDenial::AuthorityWrongEffect)
    );

    let mut unbound_policy = policy();
    unbound_policy.authority_epoch = super::support::id(0);
    let mut unbound_request = request(Stage::Skill, 51);
    if let Some(fact) = unbound_request.authority.as_mut() {
        fact.authority_epoch = super::support::id(0);
    }
    assert_eq!(
        Ledger::new().admit(&unbound_policy, &unbound_request).1,
        Err(EffectDenial::AuthorityStale)
    );
}

// The all-zero idempotency identity is the absent placeholder. It keys no
// effect, so a request offered under it is unkeyed: it is not executed once
// and then replayed, nor held against another effect offered under it.
#[test]
fn an_unbound_idempotency_identity_is_missing() {
    use neural_stream_memory_ir_core::pilot::{Admission, EffectDenial, Ledger, Stage};

    let bound = request(Stage::Commit, 50);
    assert_eq!(
        Ledger::new().admit(&policy(), &bound).1,
        Ok(Admission::Execute)
    );
    let mut unbound = bound;
    unbound.idempotency = Some(super::support::id(0));
    assert_eq!(
        Ledger::new().admit(&policy(), &unbound).1,
        Err(EffectDenial::IdempotencyMissing)
    );
}

// The all-zero effect identity is the absent placeholder and names no effect,
// so it is undeclared even when the policy lists it for the stage.
#[test]
fn an_unbound_effect_identity_is_undeclared() {
    use neural_stream_memory_ir_core::pilot::{Admission, EffectDenial, Ledger, Stage};

    let mut listed = policy();
    listed.declared.push((Stage::Commit, super::support::id(0)));
    assert_eq!(
        Ledger::new().admit(&listed, &request(Stage::Commit, 50)).1,
        Ok(Admission::Execute)
    );
    assert_eq!(
        Ledger::new().admit(&listed, &request(Stage::Commit, 0)).1,
        Err(EffectDenial::UndeclaredEffect)
    );
}
