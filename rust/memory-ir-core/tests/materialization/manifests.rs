// r[verify parametric_memory.manifest]
#[test]
fn complete_manifest_preserves_every_binding_without_a_lifecycle_claim(
) -> super::fixtures::TestResult {
    let input = super::fixtures::draft()?;
    let manifest = super::fixtures::admit(input.clone())?;
    assert_eq!(manifest.bindings(), &input);
    assert_eq!(
        neural_stream_memory_ir_core::materialization::plan_remediation(
            &manifest,
            &super::fixtures::context(&manifest)
        ),
        Ok(neural_stream_memory_ir_core::materialization::RemediationDecision::Unchanged)
    );
    let mut base_fallback = input;
    base_fallback.fallback.kind =
        neural_stream_memory_ir_core::materialization::FallbackKind::ImmutableBase;
    base_fallback.coordinator = None;
    assert!(neural_stream_memory_ir_core::materialization::admit_manifest(base_fallback).is_ok());
    Ok(())
}

// r[verify parametric_memory.manifest]
#[test]
fn every_required_identity_is_checked_before_a_candidate_is_admitted() -> super::fixtures::TestResult
{
    for index in 0..15 {
        let (input, field) = super::fixtures::clear_identity(super::fixtures::draft()?, index)?;
        assert_eq!(
            neural_stream_memory_ir_core::materialization::admit_manifest(input),
            Err(super::fixtures::Failure::MissingIdentity(field))
        );
    }
    let mut input = super::fixtures::draft()?;
    input.sources[0].content = super::fixtures::identity(0);
    assert_eq!(
        neural_stream_memory_ir_core::materialization::admit_manifest(input),
        Err(super::fixtures::Failure::MissingIdentity("source.content"))
    );
    Ok(())
}

// r[verify parametric_memory.manifest]
#[test]
fn sources_and_tensor_have_explicit_positive_and_negative_bounds() -> super::fixtures::TestResult {
    let mut input = super::fixtures::draft()?;
    input.sources.clear();
    assert_eq!(
        neural_stream_memory_ir_core::materialization::admit_manifest(input.clone()),
        Err(super::fixtures::Failure::InvalidSourceCount)
    );
    input.sources = (0..128)
        .map(|index| super::fixtures::source(&format!("source-{index}"), 4))
        .collect::<super::fixtures::TestResult<Vec<_>>>()?;
    assert!(neural_stream_memory_ir_core::materialization::admit_manifest(input.clone()).is_ok());
    input
        .sources
        .push(super::fixtures::source("source-over-bound", 4)?);
    assert_eq!(
        neural_stream_memory_ir_core::materialization::admit_manifest(input),
        Err(super::fixtures::Failure::InvalidSourceCount)
    );
    let mut duplicate = super::fixtures::draft()?;
    duplicate.sources.push(duplicate.sources[0].clone());
    assert_eq!(
        neural_stream_memory_ir_core::materialization::admit_manifest(duplicate),
        Err(super::fixtures::Failure::DuplicateSource)
    );
    let mut empty_tensor = super::fixtures::draft()?;
    empty_tensor.tensor.bytes = 0;
    assert_eq!(
        neural_stream_memory_ir_core::materialization::admit_manifest(empty_tensor),
        Err(super::fixtures::Failure::EmptyTensor)
    );
    Ok(())
}

// r[verify parametric_memory.coordinator]
#[test]
fn coordinator_requires_both_protocol_and_repository_epoch() -> super::fixtures::TestResult {
    let mut input = super::fixtures::draft()?;
    input.coordinator = Some(
        neural_stream_memory_ir_core::materialization::CoordinatorBinding {
            action_protocol: super::fixtures::identity(0),
            repository_epoch: super::fixtures::identity(19),
        },
    );
    assert_eq!(
        neural_stream_memory_ir_core::materialization::admit_manifest(input.clone()),
        Err(super::fixtures::Failure::MissingIdentity(
            "coordinator.action_protocol"
        ))
    );
    input.coordinator = Some(
        neural_stream_memory_ir_core::materialization::CoordinatorBinding {
            action_protocol: super::fixtures::identity(18),
            repository_epoch: super::fixtures::identity(0),
        },
    );
    assert_eq!(
        neural_stream_memory_ir_core::materialization::admit_manifest(input),
        Err(super::fixtures::Failure::MissingIdentity(
            "coordinator.repository_epoch"
        ))
    );
    Ok(())
}

const RETIRE: [super::fixtures::Action; 3] = [
    super::fixtures::Action::BlockNewRoutes,
    super::fixtures::Action::DisableAdapter,
    super::fixtures::Action::ReevaluateEvidence,
];

fn admitted(
    input: super::fixtures::Draft,
) -> Result<super::fixtures::Draft, super::fixtures::Failure> {
    neural_stream_memory_ir_core::materialization::admit_manifest(input)
        .map(|manifest| manifest.bindings().clone())
}

/// A labelled revision of `parent`: its own identity, transcript and label source.
fn revision_draft(
    parent: &super::fixtures::Manifest,
) -> super::fixtures::TestResult<super::fixtures::Draft> {
    let mut input = parent.bindings().clone();
    input.identity = super::fixtures::identity(23);
    input.sources.push(super::fixtures::source("labels", 6)?);
    let binding = super::fixtures::edit(&mut input)?;
    binding.transcript = super::fixtures::identity(24);
    binding.label_inputs = Some(super::fixtures::source("labels", 6)?.artifact);
    binding.edited_coordinates.nonzero_count = 3_828;
    binding.parent = Some(parent.bindings().identity);
    Ok(input)
}

// A direct edit with every binding present is admitted unchanged, with no
// optimizer or seed to invent, at both sparsity extremes.
// r[verify parametric_memory.manifest]
#[test]
fn a_complete_direct_edit_is_admitted_without_a_training_recipe() -> super::fixtures::TestResult {
    let input = super::fixtures::edit_draft()?;
    assert_eq!(admitted(input.clone()), Ok(input));
    for nonzero in [0, 107_745] {
        let mut boundary = super::fixtures::edit_draft()?;
        super::fixtures::edit(&mut boundary)?
            .edited_coordinates
            .nonzero_count = nonzero;
        assert_eq!(admitted(boundary.clone()), Ok(boundary));
    }
    Ok(())
}

// Each missing or empty direct-edit binding has its own refusal.
// r[verify parametric_memory.manifest]
#[test]
fn each_missing_direct_edit_binding_is_refused_distinctly() -> super::fixtures::TestResult {
    let zero = super::fixtures::identity(0);
    let mut cases = Vec::new();
    for index in 0..8 {
        let mut input = super::fixtures::edit_draft()?;
        let binding = super::fixtures::edit(&mut input)?;
        let expected = match index {
            0 => {
                binding.editor = zero;
                super::fixtures::Failure::MissingIdentity("edit.editor")
            }
            1 => {
                binding.transcript = zero;
                super::fixtures::Failure::MissingIdentity("edit.transcript")
            }
            2 => {
                binding.edited_coordinates.identity = zero;
                super::fixtures::Failure::MissingIdentity("edit.edited_coordinates")
            }
            3 => {
                binding.probe_set = super::fixtures::source("practice-set", 4)?.artifact;
                super::fixtures::Failure::UnboundProbeSet
            }
            4 => {
                binding.probe_budget.forward_passes = 0;
                super::fixtures::Failure::EmptyProbeBudget
            }
            5 => {
                binding.probe_budget.code_runs = 0;
                super::fixtures::Failure::EmptyProbeBudget
            }
            6 => {
                binding.edited_coordinates.total_count = 0;
                binding.edited_coordinates.nonzero_count = 0;
                super::fixtures::Failure::InvalidCoordinateCounts
            }
            _ => {
                binding.edited_coordinates.nonzero_count = 107_746;
                super::fixtures::Failure::InvalidCoordinateCounts
            }
        };
        cases.push((input, expected));
    }
    for (input, expected) in cases {
        assert_eq!(admitted(input), Err(expected));
    }
    Ok(())
}

// Labels the editor saw are their own internalized source, never the probe set.
// r[verify parametric_memory.manifest]
#[test]
fn label_inputs_are_a_separate_internalized_source() -> super::fixtures::TestResult {
    let mut labelled = super::fixtures::edit_draft()?;
    labelled.sources.push(super::fixtures::source("labels", 6)?);
    super::fixtures::edit(&mut labelled)?.label_inputs =
        Some(super::fixtures::source("labels", 6)?.artifact);
    assert_eq!(admitted(labelled.clone()), Ok(labelled.clone()));

    let mut unbound = labelled.clone();
    super::fixtures::edit(&mut unbound)?.label_inputs =
        Some(super::fixtures::source("absent-labels", 6)?.artifact);
    let mut shared = labelled.clone();
    super::fixtures::edit(&mut shared)?.label_inputs =
        Some(super::fixtures::source("evidence-a", 4)?.artifact);
    let mut read_labels = labelled.clone();
    read_labels.sources[2].role =
        neural_stream_memory_ir_core::materialization::SourceRole::ReadAtInference;
    let mut read_probes = labelled;
    read_probes.sources[0].role =
        neural_stream_memory_ir_core::materialization::SourceRole::ReadAtInference;
    let cases = [
        (unbound, super::fixtures::Failure::UnboundLabelInputs),
        (shared, super::fixtures::Failure::LabelsShareProbeSet),
        (
            read_labels,
            super::fixtures::Failure::EditInputReadAtInference,
        ),
        (
            read_probes,
            super::fixtures::Failure::EditInputReadAtInference,
        ),
    ];
    for (input, expected) in cases {
        assert_eq!(admitted(input), Err(expected));
    }
    Ok(())
}

// A revision is admitted only against its direct-edit parent: same base model,
// its own transcript, and every parent source kept.
// r[verify parametric_memory.manifest]
#[test]
fn revisions_extend_an_admitted_direct_edit_parent() -> super::fixtures::TestResult {
    use neural_stream_memory_ir_core::materialization::{admit_revision, RevisionError};

    let parent = super::fixtures::admit(super::fixtures::edit_draft()?)?;
    let revision = revision_draft(&parent)?;
    assert_eq!(
        admit_revision(&parent, revision.clone()).map(|manifest| manifest.bindings().clone()),
        Ok(revision.clone())
    );
    assert_eq!(
        admitted(revision.clone()),
        Err(super::fixtures::Failure::UnverifiedRevision)
    );
    assert_eq!(
        admit_revision(&super::fixtures::manifest()?, revision.clone()).map(|_| ()),
        Err(super::fixtures::Failure::Revision(
            RevisionError::ParentNotEdit
        ))
    );

    let mut trained = super::fixtures::draft()?;
    trained.identity = super::fixtures::identity(23);
    let mut unparented = revision.clone();
    super::fixtures::edit(&mut unparented)?.parent = None;
    let mut foreign = revision.clone();
    super::fixtures::edit(&mut foreign)?.parent = Some(super::fixtures::identity(99));
    let mut itself = revision.clone();
    itself.identity = parent.bindings().identity;
    let mut rebased = revision.clone();
    rebased.base_model = neural_stream_memory_ir_core::patch::ModelIdentity::from_content(
        super::fixtures::identity(98),
    );
    let mut replayed = revision.clone();
    super::fixtures::edit(&mut replayed)?.transcript = super::fixtures::identity(21);
    let mut dropped = revision.clone();
    dropped.sources.remove(1);
    let mut changed = revision.clone();
    changed.sources[1].content = super::fixtures::identity(97);
    let mut zero_parent = revision;
    super::fixtures::edit(&mut zero_parent)?.parent = Some(super::fixtures::identity(0));
    let cases = [
        (
            trained,
            super::fixtures::Failure::Revision(RevisionError::ParentMismatch),
        ),
        (
            unparented,
            super::fixtures::Failure::Revision(RevisionError::ParentMismatch),
        ),
        (
            foreign,
            super::fixtures::Failure::Revision(RevisionError::ParentMismatch),
        ),
        (
            itself,
            super::fixtures::Failure::Revision(RevisionError::ParentMismatch),
        ),
        (
            rebased,
            super::fixtures::Failure::Revision(RevisionError::BaseModelMismatch),
        ),
        (
            replayed,
            super::fixtures::Failure::Revision(RevisionError::TranscriptReused),
        ),
        (
            dropped,
            super::fixtures::Failure::Revision(RevisionError::ParentSourceDropped),
        ),
        (
            changed,
            super::fixtures::Failure::Revision(RevisionError::ParentSourceDropped),
        ),
        (
            zero_parent,
            super::fixtures::Failure::MissingIdentity("edit.parent"),
        ),
    ];
    for (input, expected) in cases {
        assert_eq!(admit_revision(&parent, input).map(|_| ()), Err(expected));
    }
    Ok(())
}

// Missing or drifted labels disable the revision that saw them, without a
// rebuild, and leave its zero-label parent admissible. Drift in the shared probe
// set taints both.
// r[verify parametric_memory.invalidation]
#[test]
fn label_drift_disables_the_revision_but_not_its_zero_label_parent() -> super::fixtures::TestResult
{
    let parent = super::fixtures::admit(super::fixtures::edit_draft()?)?;
    let revision = neural_stream_memory_ir_core::materialization::admit_revision(
        &parent,
        revision_draft(&parent)?,
    )
    .map_err(|error| format!("{error:?}"))?;
    let labels = super::fixtures::source("labels", 6)?.artifact;

    let mut missing = super::fixtures::context(&revision);
    missing
        .dependencies
        .retain(|observed| observed.artifact != labels);
    let plan = super::fixtures::taint(&revision, &missing)?;
    assert_eq!(
        plan.causes(),
        &[super::fixtures::Cause::MissingSource(labels.clone())]
    );
    assert_eq!(plan.actions(), RETIRE);
    let mut drifted = super::fixtures::context(&revision);
    drifted.dependencies[2].content = super::fixtures::identity(99);
    let plan = super::fixtures::taint(&revision, &drifted)?;
    assert_eq!(
        plan.causes(),
        &[super::fixtures::Cause::SourceIdentityDrift(labels)]
    );
    assert_eq!(plan.actions(), RETIRE);
    assert_eq!(
        neural_stream_memory_ir_core::materialization::plan_remediation(
            &parent,
            &super::fixtures::context(&parent)
        ),
        Ok(neural_stream_memory_ir_core::materialization::RemediationDecision::Unchanged)
    );

    let probe = super::fixtures::source("evidence-a", 4)?.artifact;
    for manifest in [&parent, &revision] {
        let mut probed = super::fixtures::context(manifest);
        probed.dependencies[0].content = super::fixtures::identity(98);
        let plan = super::fixtures::taint(manifest, &probed)?;
        assert_eq!(
            plan.causes(),
            &[super::fixtures::Cause::SourceIdentityDrift(probe.clone())]
        );
        assert_eq!(plan.actions(), RETIRE);
    }
    Ok(())
}

// A fallback runs with the adapter omitted, so a manifest never names itself as
// its fallback, and a revision never names the parent edit it revises: trained
// and direct-edit drafts naming themselves, and a revision naming itself or its
// parent, each with either fallback kind, are refused, while their fixture
// fallbacks are admitted.
// r[verify parametric_memory.manifest]
#[test]
fn a_manifest_cannot_name_itself_or_its_parent_as_its_fallback() -> super::fixtures::TestResult {
    let trained = super::fixtures::draft()?;
    let edit = super::fixtures::edit_draft()?;
    for input in [trained, edit] {
        assert_ne!(input.fallback.identity, input.identity);
        assert_eq!(admitted(input.clone()), Ok(input.clone()));
        for kind in [
            neural_stream_memory_ir_core::materialization::FallbackKind::ExplicitMemory,
            neural_stream_memory_ir_core::materialization::FallbackKind::ImmutableBase,
        ] {
            let mut itself = input.clone();
            itself.fallback.kind = kind;
            itself.fallback.identity = itself.identity;
            assert_eq!(
                admitted(itself),
                Err(super::fixtures::Failure::FallbackIsManifest)
            );
        }
    }
    let parent = super::fixtures::admit(super::fixtures::edit_draft()?)?;
    let revision = revision_draft(&parent)?;
    assert_eq!(
        neural_stream_memory_ir_core::materialization::admit_revision(&parent, revision.clone())
            .map(|manifest| manifest.bindings().clone()),
        Ok(revision.clone())
    );
    for kind in [
        neural_stream_memory_ir_core::materialization::FallbackKind::ExplicitMemory,
        neural_stream_memory_ir_core::materialization::FallbackKind::ImmutableBase,
    ] {
        for named in [revision.identity, parent.bindings().identity] {
            let mut changed = revision.clone();
            changed.fallback.kind = kind;
            changed.fallback.identity = named;
            assert_eq!(
                neural_stream_memory_ir_core::materialization::admit_revision(&parent, changed)
                    .map(|_| ()),
                Err(super::fixtures::Failure::FallbackIsManifest),
                "{kind:?}"
            );
        }
    }
    Ok(())
}
