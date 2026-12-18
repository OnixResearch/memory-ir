// r[verify parametric_memory.invalidation]
#[test]
fn retraction_and_invalidation_require_disablement_before_rebuild() -> super::fixtures::TestResult {
    let manifest = super::fixtures::manifest()?;
    let retained = manifest.clone();
    for status in [
        super::fixtures::Status::Retracted,
        super::fixtures::Status::Invalidated,
    ] {
        let mut input = super::fixtures::context(&manifest);
        input.dependencies[0].status = status;
        let plan = super::fixtures::taint(&manifest, &input)?;
        assert_eq!(plan.manifest(), manifest.bindings().identity);
        assert_eq!(
            plan.causes(),
            &[super::fixtures::Cause::SourceNotAdmitted(
                super::fixtures::source("evidence-a", 4)?.artifact
            )]
        );
        assert_eq!(
            plan.actions(),
            [
                super::fixtures::Action::BlockNewRoutes,
                super::fixtures::Action::DisableAdapter,
                super::fixtures::Action::ReevaluateEvidence,
                super::fixtures::Action::Rebuild
            ]
        );
    }
    assert_eq!(manifest, retained);
    Ok(())
}

// r[verify parametric_memory.invalidation]
#[test]
fn missing_sources_and_identity_drift_never_count_as_healthy() -> super::fixtures::TestResult {
    let manifest = super::fixtures::manifest()?;
    let mut input = super::fixtures::context(&manifest);
    input.dependencies.clear();
    assert_eq!(super::fixtures::taint(&manifest, &input)?.causes().len(), 2);
    input = super::fixtures::context(&manifest);
    input.dependencies[0].content = super::fixtures::identity(99);
    assert_eq!(
        super::fixtures::taint(&manifest, &input)?.causes(),
        &[super::fixtures::Cause::SourceIdentityDrift(
            super::fixtures::source("evidence-a", 4)?.artifact
        )]
    );
    Ok(())
}

// r[verify parametric_memory.invalidation]
#[test]
fn independent_context_changes_have_stable_separate_causes() -> super::fixtures::TestResult {
    let manifest = super::fixtures::manifest()?;
    for index in 0..6 {
        let mut input = super::fixtures::context(&manifest);
        let changed = super::fixtures::identity(99);
        let expected = match index {
            0 => {
                input.base_model =
                    neural_stream_memory_ir_core::patch::ModelIdentity::from_content(changed);
                super::fixtures::Cause::BaseModelDrift
            }
            1 => {
                input.evidence_set =
                    neural_stream_memory_ir_core::patch::CorpusIdentity::from_content(changed);
                super::fixtures::Cause::EvidenceSetDrift
            }
            2 => {
                input.compiler =
                    neural_stream_memory_ir_core::patch::CompilerIdentity::from_content(changed);
                super::fixtures::Cause::CompilerDrift
            }
            3 => {
                input.policy = changed;
                super::fixtures::Cause::PolicyDrift
            }
            4 => {
                input.coordinator = Some(
                    neural_stream_memory_ir_core::materialization::CoordinatorBinding {
                        action_protocol: changed,
                        repository_epoch: super::fixtures::identity(19),
                    },
                );
                super::fixtures::Cause::CoordinatorDrift
            }
            _ => {
                input.coordinator = Some(
                    neural_stream_memory_ir_core::materialization::CoordinatorBinding {
                        action_protocol: super::fixtures::identity(18),
                        repository_epoch: changed,
                    },
                );
                super::fixtures::Cause::CoordinatorDrift
            }
        };
        let plan = super::fixtures::taint(&manifest, &input)?;
        assert_eq!(plan.causes(), &[expected]);
        assert_eq!(plan.manifest(), manifest.bindings().identity);
    }
    Ok(())
}

// r[verify parametric_memory.invalidation]
#[test]
fn reordered_snapshots_and_sources_produce_the_same_plan() -> super::fixtures::TestResult {
    let original = super::fixtures::draft()?;
    let manifest = super::fixtures::admit(original.clone())?;
    let mut input = super::fixtures::context(&manifest);
    input.dependencies[0].status = super::fixtures::Status::Retracted;
    input.dependencies[1].content = super::fixtures::identity(99);
    let expected = super::fixtures::taint(&manifest, &input)?;
    input.dependencies.reverse();
    assert_eq!(super::fixtures::taint(&manifest, &input)?, expected);
    let mut reordered = original;
    reordered.sources.reverse();
    assert_eq!(
        super::fixtures::taint(&super::fixtures::admit(reordered)?, &input)?,
        expected
    );
    Ok(())
}

// r[verify parametric_memory.invalidation]
#[test]
fn malformed_snapshots_fail_closed_without_a_plan() -> super::fixtures::TestResult {
    let manifest = super::fixtures::manifest()?;
    let mut input = super::fixtures::context(&manifest);
    input.dependencies.push(input.dependencies[0].clone());
    assert_eq!(
        neural_stream_memory_ir_core::materialization::plan_remediation(&manifest, &input),
        Err(super::fixtures::Failure::InvalidObservationSet)
    );
    input = super::fixtures::context(&manifest);
    input.dependencies[0].artifact = super::fixtures::source("unexpected", 4)?.artifact;
    assert_eq!(
        neural_stream_memory_ir_core::materialization::plan_remediation(&manifest, &input),
        Err(super::fixtures::Failure::UnexpectedObservation)
    );
    input = super::fixtures::context(&manifest);
    input.dependencies[0].content = super::fixtures::identity(0);
    assert_eq!(
        neural_stream_memory_ir_core::materialization::plan_remediation(&manifest, &input),
        Err(super::fixtures::Failure::MissingIdentity(
            "observation.content"
        ))
    );
    input.dependencies = vec![input.dependencies[0].clone(); 129];
    assert_eq!(
        neural_stream_memory_ir_core::materialization::plan_remediation(&manifest, &input),
        Err(super::fixtures::Failure::InvalidObservationSet)
    );
    Ok(())
}

// An all-zero current identity is absent, not drift: each context identity, and
// each coordinator field when a coordinator is reported, is refused before any
// plan. An unreported coordinator still counts as coordinator drift.
// r[verify parametric_memory.invalidation]
#[test]
fn absent_current_identities_fail_closed_without_a_plan() -> super::fixtures::TestResult {
    let manifest = super::fixtures::manifest()?;
    let zero = super::fixtures::identity(0);
    for index in 0..6 {
        let mut input = super::fixtures::context(&manifest);
        let field = match index {
            0 => {
                input.base_model =
                    neural_stream_memory_ir_core::patch::ModelIdentity::from_content(zero);
                "current.base_model"
            }
            1 => {
                input.evidence_set =
                    neural_stream_memory_ir_core::patch::CorpusIdentity::from_content(zero);
                "current.evidence_set"
            }
            2 => {
                input.compiler =
                    neural_stream_memory_ir_core::patch::CompilerIdentity::from_content(zero);
                "current.compiler"
            }
            3 => {
                input.policy = zero;
                "current.policy"
            }
            4 => {
                input.coordinator = Some(
                    neural_stream_memory_ir_core::materialization::CoordinatorBinding {
                        action_protocol: zero,
                        repository_epoch: super::fixtures::identity(19),
                    },
                );
                "current.coordinator.action_protocol"
            }
            _ => {
                input.coordinator = Some(
                    neural_stream_memory_ir_core::materialization::CoordinatorBinding {
                        action_protocol: super::fixtures::identity(18),
                        repository_epoch: zero,
                    },
                );
                "current.coordinator.repository_epoch"
            }
        };
        assert_eq!(
            neural_stream_memory_ir_core::materialization::plan_remediation(&manifest, &input),
            Err(super::fixtures::Failure::MissingIdentity(field))
        );
    }
    let mut unreported = super::fixtures::context(&manifest);
    unreported.coordinator = None;
    assert_eq!(
        super::fixtures::taint(&manifest, &unreported)?.causes(),
        &[super::fixtures::Cause::CoordinatorDrift]
    );
    Ok(())
}

#[test]
fn remediation_accepts_maximum_sources_and_refuses_the_first_excess() -> super::fixtures::TestResult
{
    let mut draft = super::fixtures::draft()?;
    draft.sources = (0..128)
        .map(|index| super::fixtures::source(&format!("evidence-{index}"), (index % 200 + 1) as u8))
        .collect::<super::fixtures::TestResult<Vec<_>>>()?;
    let manifest = super::fixtures::admit(draft)?;
    let input = super::fixtures::context(&manifest);
    assert_eq!(
        neural_stream_memory_ir_core::materialization::plan_remediation(&manifest, &input),
        Ok(neural_stream_memory_ir_core::materialization::RemediationDecision::Unchanged)
    );
    let mut excessive = input;
    let extra = super::fixtures::source("unexpected-extra", 201)?;
    excessive.dependencies.push(
        neural_stream_memory_ir_core::materialization::DependencyObservation {
            artifact: extra.artifact,
            content: extra.content,
            status: super::fixtures::Status::Admitted,
        },
    );
    assert_eq!(
        neural_stream_memory_ir_core::materialization::plan_remediation(&manifest, &excessive),
        Err(super::fixtures::Failure::InvalidObservationSet)
    );
    Ok(())
}

const FULL_REMEDIATION: [super::fixtures::Action; 4] = [
    super::fixtures::Action::BlockNewRoutes,
    super::fixtures::Action::DisableAdapter,
    super::fixtures::Action::ReevaluateEvidence,
    super::fixtures::Action::Rebuild,
];

/// An internalized `evidence-a` and a read-at-inference `notes-b`, in that order.
fn mixed_roles() -> super::fixtures::TestResult<super::fixtures::Manifest> {
    let mut draft = super::fixtures::draft()?;
    draft.sources = vec![
        super::fixtures::source("evidence-a", 4)?,
        super::fixtures::read_at_inference("notes-b", 5)?,
    ];
    super::fixtures::admit(draft)
}

fn receipt(
    plan: &neural_stream_memory_ir_core::materialization::ReevaluationPlan,
) -> neural_stream_memory_ir_core::materialization::ReevaluationReceipt {
    neural_stream_memory_ir_core::materialization::ReevaluationReceipt {
        identity: super::fixtures::identity(40),
        manifest: plan.manifest(),
        sources: plan.sources().to_vec(),
        baseline: neural_stream_memory_ir_core::materialization::FallbackKind::ExplicitMemory,
        baseline_identity: super::fixtures::identity(41),
        relation: neural_stream_memory_ir_core::materialization::BaselineRelation::AtLeastAsGood,
    }
}

// (a) Content drift on an internalized source still plans the full rebuild.
// r[verify parametric_memory.invalidation]
#[test]
fn internalized_content_drift_still_requires_disablement_and_rebuild() -> super::fixtures::TestResult
{
    let manifest = mixed_roles()?;
    let mut input = super::fixtures::context(&manifest);
    input.dependencies[0].content = super::fixtures::identity(99);
    let plan = super::fixtures::taint(&manifest, &input)?;
    assert_eq!(
        plan.causes(),
        &[super::fixtures::Cause::SourceIdentityDrift(
            super::fixtures::source("evidence-a", 4)?.artifact
        )]
    );
    assert_eq!(plan.actions(), FULL_REMEDIATION);
    Ok(())
}

// (b) Content drift on a read-at-inference source asks only for re-evaluation,
// over every source at its current content.
// r[verify parametric_memory.invalidation]
#[test]
fn read_at_inference_content_drift_asks_only_for_reevaluation() -> super::fixtures::TestResult {
    let manifest = mixed_roles()?;
    let mut input = super::fixtures::context(&manifest);
    input.dependencies[1].content = super::fixtures::identity(99);
    let plan = super::fixtures::reevaluate(&manifest, &input)?;
    assert_eq!(plan.manifest(), manifest.bindings().identity);
    assert_eq!(
        plan.causes(),
        &[super::fixtures::Cause::SourceIdentityDrift(
            super::fixtures::source("notes-b", 5)?.artifact
        )]
    );
    assert_eq!(
        plan.actions(),
        [
            super::fixtures::Action::BlockNewRoutes,
            super::fixtures::Action::ReevaluateEvidence
        ]
    );
    assert_eq!(
        plan.sources(),
        &[
            super::fixtures::source("evidence-a", 4)?,
            super::fixtures::read_at_inference("notes-b", 99)?
        ]
    );
    let mut reordered = super::fixtures::draft()?;
    reordered.sources = manifest.bindings().sources.iter().rev().cloned().collect();
    let mut reversed = input.clone();
    reversed.dependencies.reverse();
    assert_eq!(
        super::fixtures::reevaluate(&super::fixtures::admit(reordered)?, &reversed)?,
        plan
    );
    Ok(())
}

// (c) With mixed roles, re-evaluation applies only when nothing but the
// read-at-inference source drifted; drift on both taints fully.
// r[verify parametric_memory.invalidation]
#[test]
fn drift_on_both_roles_taints_fully() -> super::fixtures::TestResult {
    let manifest = mixed_roles()?;
    let mut input = super::fixtures::context(&manifest);
    input.dependencies[0].content = super::fixtures::identity(98);
    input.dependencies[1].content = super::fixtures::identity(99);
    let plan = super::fixtures::taint(&manifest, &input)?;
    assert_eq!(
        plan.causes(),
        &[
            super::fixtures::Cause::SourceIdentityDrift(
                super::fixtures::source("evidence-a", 4)?.artifact
            ),
            super::fixtures::Cause::SourceIdentityDrift(
                super::fixtures::source("notes-b", 5)?.artifact
            )
        ]
    );
    assert_eq!(plan.actions(), FULL_REMEDIATION);
    let mut rebased = super::fixtures::context(&manifest);
    rebased.dependencies[1].content = super::fixtures::identity(99);
    rebased.base_model = neural_stream_memory_ir_core::patch::ModelIdentity::from_content(
        super::fixtures::identity(97),
    );
    let plan = super::fixtures::taint(&manifest, &rebased)?;
    assert_eq!(
        plan.causes(),
        &[
            super::fixtures::Cause::BaseModelDrift,
            super::fixtures::Cause::SourceIdentityDrift(
                super::fixtures::source("notes-b", 5)?.artifact
            )
        ]
    );
    assert_eq!(plan.actions(), FULL_REMEDIATION);
    Ok(())
}

// (d) A missing or unadmitted read-at-inference source taints fully.
// r[verify parametric_memory.invalidation]
#[test]
fn missing_or_unadmitted_read_at_inference_sources_taint_fully() -> super::fixtures::TestResult {
    let manifest = mixed_roles()?;
    let notes = super::fixtures::source("notes-b", 5)?.artifact;
    let mut missing = super::fixtures::context(&manifest);
    missing.dependencies.pop();
    let plan = super::fixtures::taint(&manifest, &missing)?;
    assert_eq!(
        plan.causes(),
        &[super::fixtures::Cause::MissingSource(notes.clone())]
    );
    assert_eq!(plan.actions(), FULL_REMEDIATION);
    let mut retracted = super::fixtures::context(&manifest);
    retracted.dependencies[1].status = super::fixtures::Status::Retracted;
    retracted.dependencies[1].content = super::fixtures::identity(99);
    let plan = super::fixtures::taint(&manifest, &retracted)?;
    assert_eq!(
        plan.causes(),
        &[
            super::fixtures::Cause::SourceIdentityDrift(notes.clone()),
            super::fixtures::Cause::SourceNotAdmitted(notes)
        ]
    );
    assert_eq!(plan.actions(), FULL_REMEDIATION);
    Ok(())
}

// A receipt that read every current source and lost nothing against explicit
// memory lifts the re-evaluation block, whatever its source order.
// r[verify parametric_memory.invalidation]
#[test]
fn a_current_receipt_no_worse_than_explicit_memory_lifts_reevaluation(
) -> super::fixtures::TestResult {
    let manifest = mixed_roles()?;
    let mut input = super::fixtures::context(&manifest);
    input.dependencies[1].content = super::fixtures::identity(99);
    let plan = super::fixtures::reevaluate(&manifest, &input)?;
    let accepted = receipt(&plan);
    assert_eq!(
        neural_stream_memory_ir_core::materialization::admit_reevaluation(&plan, &accepted),
        Ok(())
    );
    let mut reordered = accepted;
    reordered.sources.reverse();
    assert_eq!(
        neural_stream_memory_ir_core::materialization::admit_reevaluation(&plan, &reordered),
        Ok(())
    );
    Ok(())
}

// Each unbound or losing receipt fact keeps the derivative blocked.
// r[verify parametric_memory.invalidation]
#[test]
fn reevaluation_receipts_refuse_each_unbound_or_losing_fact() -> super::fixtures::TestResult {
    use neural_stream_memory_ir_core::materialization::{
        admit_reevaluation, BaselineRelation, FallbackKind, ReevaluationRefusal, SourceRole,
    };

    let manifest = mixed_roles()?;
    let mut input = super::fixtures::context(&manifest);
    input.dependencies[1].content = super::fixtures::identity(99);
    let plan = super::fixtures::reevaluate(&manifest, &input)?;
    let accepted = receipt(&plan);
    let mut unidentified = accepted.clone();
    unidentified.identity = super::fixtures::identity(0);
    let mut unbased = accepted.clone();
    unbased.baseline_identity = super::fixtures::identity(0);
    let mut foreign = accepted.clone();
    foreign.manifest = super::fixtures::identity(98);
    let mut stale = accepted.clone();
    stale.sources = manifest.bindings().sources.clone();
    let mut partial = accepted.clone();
    partial.sources.remove(0);
    let mut relabelled = accepted.clone();
    relabelled.sources[1].role = SourceRole::Internalized;
    let mut base_only = accepted.clone();
    base_only.baseline = FallbackKind::ImmutableBase;
    let mut worse = accepted;
    worse.relation = BaselineRelation::Worse;
    let cases = [
        (
            unidentified,
            ReevaluationRefusal::MissingIdentity("receipt"),
        ),
        (
            unbased,
            ReevaluationRefusal::MissingIdentity("receipt.baseline"),
        ),
        (foreign, ReevaluationRefusal::ManifestMismatch),
        (stale, ReevaluationRefusal::SourceMismatch),
        (partial, ReevaluationRefusal::SourceMismatch),
        (relabelled, ReevaluationRefusal::SourceMismatch),
        (base_only, ReevaluationRefusal::BaselineMismatch),
        (worse, ReevaluationRefusal::Regression),
    ];
    for (refused, expected) in cases {
        assert_eq!(admit_reevaluation(&plan, &refused), Err(expected));
    }
    Ok(())
}

// A direct edit cannot be re-run: base-model drift, a missing source and source
// drift all disable it, and no plan ends in Rebuild. Base-model drift disables
// it even when a read-at-inference source drifted too.
// r[verify parametric_memory.invalidation]
#[test]
fn direct_edit_remediation_disables_without_rebuild() -> super::fixtures::TestResult {
    let retire = [
        super::fixtures::Action::BlockNewRoutes,
        super::fixtures::Action::DisableAdapter,
        super::fixtures::Action::ReevaluateEvidence,
    ];
    let mut input = super::fixtures::edit_draft()?;
    input.sources[1].role =
        neural_stream_memory_ir_core::materialization::SourceRole::ReadAtInference;
    let manifest = super::fixtures::admit(input)?;
    let probe = super::fixtures::source("evidence-a", 4)?.artifact;
    let notes = super::fixtures::source("evidence-b", 5)?.artifact;
    let other_base = neural_stream_memory_ir_core::patch::ModelIdentity::from_content(
        super::fixtures::identity(97),
    );

    let mut rebased = super::fixtures::context(&manifest);
    rebased.base_model = other_base;
    let mut missing = super::fixtures::context(&manifest);
    missing.dependencies.remove(0);
    let mut drifted = super::fixtures::context(&manifest);
    drifted.dependencies[0].content = super::fixtures::identity(99);
    let mut rebased_notes = super::fixtures::context(&manifest);
    rebased_notes.base_model = other_base;
    rebased_notes.dependencies[1].content = super::fixtures::identity(96);
    let cases = [
        (rebased, vec![super::fixtures::Cause::BaseModelDrift]),
        (
            missing,
            vec![super::fixtures::Cause::MissingSource(probe.clone())],
        ),
        (
            drifted,
            vec![super::fixtures::Cause::SourceIdentityDrift(probe)],
        ),
        (
            rebased_notes,
            vec![
                super::fixtures::Cause::BaseModelDrift,
                super::fixtures::Cause::SourceIdentityDrift(notes.clone()),
            ],
        ),
    ];
    for (snapshot, causes) in cases {
        let plan = super::fixtures::taint(&manifest, &snapshot)?;
        assert_eq!(plan.causes(), causes.as_slice());
        assert_eq!(plan.actions(), retire);
    }
    let mut noted = super::fixtures::context(&manifest);
    noted.dependencies[1].content = super::fixtures::identity(96);
    assert_eq!(
        super::fixtures::reevaluate(&manifest, &noted)?.causes(),
        &[super::fixtures::Cause::SourceIdentityDrift(notes)]
    );
    Ok(())
}
