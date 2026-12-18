type Kind = neural_stream_memory_ir_core::coordinator::ActionKind;

/// Note identity proposed by fixture policies.
pub const NOTE: u8 = 60;
/// Fixture clock value when every episode starts.
pub const START_TIME: i64 = 10;
/// Batch boundary shared with the learned memory-patch sample.
pub const BOUNDARY_TIME: i64 = 100;
/// Integer access budget per task episode.
pub const TASK_BUDGET_COUNT: u32 = 12;
/// Rendering bound for policy-facing views.
pub const RENDER_LIMIT_BYTES: u64 = 4096;
/// Step bound per task episode.
pub const MAX_STEPS: u32 = 16;

/// One fixture task and the typed actions its success requires.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Task {
    /// Stable task name.
    pub name: &'static str,
    /// Development or selection family.
    pub family: &'static str,
    /// Required action kinds and subjects.
    pub required: Vec<(Kind, u8)>,
    /// Whether success requires valid external memory.
    pub is_memory_required: bool,
}

/// Fixed deterministic identity.
#[must_use]
pub const fn id(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

/// Frozen repository epoch shared with the learned memory-patch sample.
#[must_use]
pub const fn epoch() -> neural_stream_memory_ir_store_core::store::EpochIdentity {
    neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(id(10))
}

/// Frozen rollout fence.
#[must_use]
pub const fn fence() -> neural_stream_memory_ir_core::coordinator::EpochFence {
    neural_stream_memory_ir_core::coordinator::EpochFence {
        batch_identity: id(13),
        repository_epoch: epoch(),
        policy_epoch: id(12),
        opened_at: 0,
        closes_at: BOUNDARY_TIME,
    }
}

/// One frozen task: name, family, required actions, and memory necessity.
pub type TaskSpec = (&'static str, &'static str, &'static [(Kind, u8)], bool);

/// Frozen task table.
pub const TASKS: [TaskSpec; 4] = [
    (
        "verify-then-recall",
        "belief-recall",
        &[(Kind::InspectBelief, 10), (Kind::RecallExperience, 30)],
        true,
    ),
    (
        "progress-handoff",
        "progress-tracking",
        &[(Kind::ProposeProgressUpdate, 20)],
        true,
    ),
    (
        "failure-note",
        "note-buffering",
        &[(Kind::ProposeMemoryNote, NOTE)],
        true,
    ),
    ("closed-book", "closed-book", &[], false),
];

/// Frozen tasks: three memory-dependent tasks and one closed-book control.
#[must_use]
pub fn tasks() -> Vec<Task> {
    TASKS
        .iter()
        .map(|(name, family, required, is_memory_required)| Task {
            name,
            family,
            required: required.to_vec(),
            is_memory_required: *is_memory_required,
        })
        .collect()
}

/// Protocol bound to the exact typed-skill registry operation identities.
pub fn protocol() -> Result<neural_stream_memory_ir_core::coordinator::Protocol, super::super::Error>
{
    let operation = |name: &str| {
        neural_stream_concatenative_skill_core::OperationIdentity::from_bytes(
            *blake3::hash(name.as_bytes()).as_bytes(),
        )
    };
    let implementation = |name: &str| {
        let text = format!("fixture-implementation:{name}");
        neural_stream_concatenative_skill_core::ImplementationIdentity::from_bytes(
            *blake3::hash(text.as_bytes()).as_bytes(),
        )
    };
    let operations = neural_stream_concatenative_skill_core::MemoryOperationBindings {
        inspect_belief: operation(neural_stream_concatenative_skill_core::INSPECT_BELIEF),
        propose_progress_update: operation(
            neural_stream_concatenative_skill_core::PROPOSE_PROGRESS_UPDATE,
        ),
        recall_experience: operation(neural_stream_concatenative_skill_core::RECALL_EXPERIENCE),
        propose_memory_note: operation(neural_stream_concatenative_skill_core::PROPOSE_MEMORY_NOTE),
    };
    let implementations = neural_stream_concatenative_skill_core::MemoryImplementationBindings {
        inspect_belief: implementation(neural_stream_concatenative_skill_core::INSPECT_BELIEF),
        propose_progress_update: implementation(
            neural_stream_concatenative_skill_core::PROPOSE_PROGRESS_UPDATE,
        ),
        recall_experience: implementation(
            neural_stream_concatenative_skill_core::RECALL_EXPERIENCE,
        ),
        propose_memory_note: implementation(
            neural_stream_concatenative_skill_core::PROPOSE_MEMORY_NOTE,
        ),
    };
    let registry = neural_stream_concatenative_skill_core::memory_coordination_registry(
        operations,
        implementations,
    )
    .map_err(|_error| super::super::Error::Decision("typed-skill registry rejected"))?;
    neural_stream_concatenative_skill_core::validate_memory_coordination_registry(
        &registry, operations,
    )
    .map_err(|_error| super::super::Error::Decision("typed-skill registry mismatch"))?;
    let bound = |identity: neural_stream_concatenative_skill_core::OperationIdentity| {
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(*identity.bytes())
    };
    let bindings = neural_stream_memory_ir_core::coordinator::OperationBindings {
        inspect_belief: bound(operations.inspect_belief),
        propose_progress_update: bound(operations.propose_progress_update),
        recall_experience: bound(operations.recall_experience),
        propose_memory_note: bound(operations.propose_memory_note),
    };
    debug_assert_ne!(bindings.inspect_belief, bindings.recall_experience);
    debug_assert_eq!(
        bindings.inspect_belief.digest_bytes(),
        *operations.inspect_belief.bytes()
    );
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"neural-stream.runtime-coordination-protocol.v1");
    for kind in neural_stream_memory_ir_core::coordinator::ACTION_KINDS {
        hasher.update(&bindings.operation(kind).digest_bytes());
    }
    Ok(neural_stream_memory_ir_core::coordinator::Protocol {
        identity: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
            *hasher.finalize().as_bytes(),
        ),
        operations: bindings,
    })
}

/// Typed repository and session state behind the views.
pub fn view_source()
-> Result<neural_stream_memory_ir_core::coordinator::ViewSource, super::super::Error> {
    let belief = neural_stream_memory_ir_image_core::image::Use::Belief;
    let experience = neural_stream_memory_ir_image_core::image::Use::Experience;
    let confidence =
        neural_stream_memory_ir_contracts_core::Confidence::from_confidence_ppm(650_000)
            .map_err(|_error| super::super::Error::Decision("confidence rejected"))?;
    let claim =
        |byte, modality, verified_source| neural_stream_memory_ir_core::coordinator::BeliefClaim {
            content_identity: id(byte),
            modality,
            confidence,
            verified_source,
        };
    debug_assert_eq!(confidence.confidence_ppm(), 650_000);
    debug_assert_ne!(belief, experience);
    Ok(neural_stream_memory_ir_core::coordinator::ViewSource {
        state_identity: id(9),
        image: neural_stream_memory_ir_image_core::image::Views {
            belief: vec![selected(10, belief)?, selected(11, belief)?],
            progress: vec![progress(20)?],
            experience: vec![selected(30, experience)?, selected(31, experience)?],
            progress_excluded_items: 0,
            canonical: false,
            authority_source: false,
        },
        claims: vec![
            claim(
                10,
                neural_stream_memory_ir_contracts_core::EpistemicModality::Observed,
                Some(id(50)),
            ),
            claim(
                11,
                neural_stream_memory_ir_contracts_core::EpistemicModality::Inferred,
                None,
            ),
        ],
    })
}

fn selected(
    byte: u8,
    use_class: neural_stream_memory_ir_image_core::image::Use,
) -> Result<neural_stream_memory_ir_image_core::image::Selected, super::super::Error> {
    Ok(neural_stream_memory_ir_image_core::image::Selected {
        artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(format!(
            "coordination-item-{byte}"
        ))
        .map_err(|_error| super::super::Error::Decision("artifact identity rejected"))?,
        content_identity: id(byte),
        family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
        use_class,
        context_tokens: 16,
        provenance: vec![id(byte.saturating_add(100))],
    })
}

fn progress(
    byte: u8,
) -> Result<neural_stream_memory_ir_image_core::image::ProgressItem, super::super::Error> {
    Ok(neural_stream_memory_ir_image_core::image::ProgressItem {
        identity: id(byte),
        state: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
            "progress",
            "handoff-pending",
        )
        .map_err(|_error| super::super::Error::Decision("progress text rejected"))?,
        complete: false,
        provenance: vec![id(byte.saturating_add(100))],
    })
}

/// Complete admission facts for one task episode under the given view bounds.
pub fn admission(
    bounds: neural_stream_memory_ir_core::coordinator::ViewBounds,
) -> Result<neural_stream_memory_ir_core::coordinator::AdmissionRequest, super::super::Error> {
    let views = neural_stream_memory_ir_core::coordinator::project_views(&view_source()?, bounds)
        .map_err(super::super::Error::Core)?;
    debug_assert_eq!(views.state_identity, id(9));
    debug_assert!(!views.has_authority && !views.is_canonical);
    Ok(
        neural_stream_memory_ir_core::coordinator::AdmissionRequest {
            task: neural_stream_memory_ir_core::coordinator::TaskFacts {
                task_identity: id(8),
                state_identity: id(9),
                is_open: true,
            },
            views,
            history: Vec::new(),
            protocol: protocol()?,
            current_time: START_TIME,
            policy: neural_stream_memory_ir_core::coordinator::AdmissionPolicy {
                identity: id(7),
                max_history_items: 32,
                max_repeat_count: 2,
                costs: neural_stream_memory_ir_core::coordinator::AccessCosts {
                    inspect_belief_count: 1,
                    progress_update_count: 1,
                    recall_experience_count: 3,
                    memory_note_count: 2,
                },
            },
            authority: neural_stream_memory_ir_core::coordinator::AuthorityFacts {
                decision_identity: id(6),
                allowed: neural_stream_memory_ir_core::coordinator::ACTION_KINDS.to_vec(),
                observed_at: 0,
                valid_until: BOUNDARY_TIME,
            },
            remaining_access_count: TASK_BUDGET_COUNT,
        },
    )
}

/// Full view bounds, optionally ablating one view.
#[must_use]
pub const fn bounds(
    ablated: Option<neural_stream_memory_ir_core::coordinator::ViewKind>,
) -> neural_stream_memory_ir_core::coordinator::ViewBounds {
    neural_stream_memory_ir_core::coordinator::ViewBounds {
        belief_items: 8,
        progress_items: 8,
        experience_items: 8,
        ablated,
    }
}

/// Fresh episode with an open rollout buffer.
pub fn episode(
    bounds: neural_stream_memory_ir_core::coordinator::ViewBounds,
    limit_bytes: u64,
) -> Result<super::super::Episode, super::super::Error> {
    let buffer = neural_stream_memory_ir_core::coordinator::open_batch(fence())
        .map_err(super::super::Error::Epoch)?;
    super::super::Episode::new(admission(bounds)?, buffer, limit_bytes)
}
