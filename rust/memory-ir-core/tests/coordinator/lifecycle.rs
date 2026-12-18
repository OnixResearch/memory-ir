type EpochError = neural_stream_memory_ir_core::coordinator::EpochError;

const fn epoch(byte: u8) -> neural_stream_memory_ir_store_core::store::EpochIdentity {
    neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(crate::support::id(byte))
}

const fn fence() -> neural_stream_memory_ir_core::coordinator::EpochFence {
    neural_stream_memory_ir_core::coordinator::EpochFence {
        batch_identity: crate::support::id(70),
        repository_epoch: epoch(71),
        policy_epoch: crate::support::id(72),
        opened_at: 100,
        closes_at: 200,
    }
}

fn note_plan(subject: u8) -> neural_stream_memory_ir_core::coordinator::ActionPlan {
    neural_stream_memory_ir_core::coordinator::ActionPlan {
        proposal: crate::support::proposal(crate::support::Kind::ProposeMemoryNote, subject),
        authority_decision: crate::support::id(6),
        charged_access_count: 2,
        remaining_access_count: 3,
        is_repository_write: false,
    }
}

#[test]
fn reads_inside_a_batch_see_one_frozen_epoch_pair() {
    let check = neural_stream_memory_ir_core::coordinator::check_read;
    let frozen = neural_stream_memory_ir_core::coordinator::EpochObservation {
        repository_epoch: epoch(71),
        policy_epoch: crate::support::id(72),
        observed_at: 150,
    };
    assert_eq!(check(&fence(), &frozen), Ok(()));
    let opening = neural_stream_memory_ir_core::coordinator::EpochObservation {
        observed_at: 100,
        ..frozen
    };
    assert_eq!(check(&fence(), &opening), Ok(()));
    let before_open = neural_stream_memory_ir_core::coordinator::EpochObservation {
        observed_at: 99,
        ..frozen
    };
    assert_eq!(check(&fence(), &before_open), Err(EpochError::OutsideBatch));
    let published = neural_stream_memory_ir_core::coordinator::EpochObservation {
        repository_epoch: epoch(73),
        ..frozen
    };
    assert_eq!(
        check(&fence(), &published),
        Err(EpochError::RepositoryDrift)
    );
    let promoted = neural_stream_memory_ir_core::coordinator::EpochObservation {
        policy_epoch: crate::support::id(74),
        ..frozen
    };
    assert_eq!(check(&fence(), &promoted), Err(EpochError::PolicyDrift));
    let late = neural_stream_memory_ir_core::coordinator::EpochObservation {
        observed_at: 200,
        ..frozen
    };
    assert_eq!(check(&fence(), &late), Err(EpochError::OutsideBatch));
}

#[test]
fn notes_buffer_until_the_boundary_and_leave_the_repository_untouched() -> Result<(), EpochError> {
    let buffer = neural_stream_memory_ir_core::coordinator::open_batch(fence())?;
    assert!(neural_stream_memory_ir_core::coordinator::buffer_note(
        buffer.clone(),
        &note_plan(59),
        100
    )
    .is_ok());
    let buffer =
        neural_stream_memory_ir_core::coordinator::buffer_note(buffer, &note_plan(60), 120)?;
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::buffer_note(buffer.clone(), &note_plan(60), 130),
        Err(EpochError::DuplicateNote)
    );
    let mut recall = note_plan(30);
    recall.proposal.kind = crate::support::Kind::RecallExperience;
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::buffer_note(buffer.clone(), &recall, 130),
        Err(EpochError::WrongAction)
    );
    let mut writing = note_plan(31);
    writing.is_repository_write = true;
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::buffer_note(buffer.clone(), &writing, 130),
        Err(EpochError::WrongAction)
    );
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::close_batch(buffer.clone(), 199),
        Err(EpochError::BoundaryOpen)
    );
    let closed = neural_stream_memory_ir_core::coordinator::close_batch(buffer, 200)?;
    assert_eq!(closed.closed_epoch, epoch(71));
    assert_eq!(closed.boundary_closed_at, 200);
    assert_eq!(
        closed.notes,
        [neural_stream_memory_ir_core::patch::BufferedNote {
            identity: crate::support::id(60),
            epoch: epoch(71),
            recorded_at: 120,
        }]
    );
    Ok(())
}

#[test]
fn empty_or_invalid_batches_are_rejected() -> Result<(), EpochError> {
    let empty = neural_stream_memory_ir_core::coordinator::open_batch(fence())?;
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::close_batch(empty, 250),
        Err(EpochError::EmptyBuffer)
    );
    let inverted = neural_stream_memory_ir_core::coordinator::EpochFence {
        closes_at: 100,
        ..fence()
    };
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::open_batch(inverted),
        Err(EpochError::InvalidFence)
    );
    Ok(())
}

type Reason = neural_stream_memory_ir_core::coordinator::InactiveReason;
type Route = neural_stream_memory_ir_core::coordinator::Route;
type Decision = neural_stream_memory_ir_core::looped::Decision;

fn candidate(
    decision: Decision,
) -> Result<neural_stream_memory_ir_core::coordinator::TrainedCandidate, &'static str> {
    candidate_with_coordinator(
        decision,
        Some(
            neural_stream_memory_ir_core::materialization::CoordinatorBinding {
                action_protocol: crate::support::id(1),
                repository_epoch: crate::support::id(71),
            },
        ),
    )
}

fn candidate_with_coordinator(
    decision: Decision,
    coordinator: Option<neural_stream_memory_ir_core::materialization::CoordinatorBinding>,
) -> Result<neural_stream_memory_ir_core::coordinator::TrainedCandidate, &'static str> {
    let id = crate::support::id;
    let draft = neural_stream_memory_ir_core::materialization::ManifestDraft {
        identity: id(80),
        base_model: neural_stream_memory_ir_core::patch::ModelIdentity::from_content(id(81)),
        evidence_set: neural_stream_memory_ir_core::patch::CorpusIdentity::from_content(id(82)),
        sources: vec![
            neural_stream_memory_ir_core::materialization::SourceDependency {
                artifact: neural_stream_memory_ir_contracts_core::ArtifactId::parse(
                    "coordinator-examples",
                )
                .map_err(|_error| "artifact identity must validate")?,
                content: id(82),
                role: neural_stream_memory_ir_core::materialization::SourceRole::Internalized,
            },
        ],
        derivation: neural_stream_memory_ir_core::materialization::Derivation::Trained(
            neural_stream_memory_ir_core::materialization::TrainingBinding {
                semantic_inputs: id(83),
                code: id(84),
                optimizer: id(85),
                seed_policy: id(86),
            },
        ),
        tensor: neural_stream_memory_ir_core::materialization::TensorBinding {
            delta: id(87),
            format: id(88),
            bytes: 64,
        },
        compiler: neural_stream_memory_ir_core::patch::CompilerIdentity::from_content(id(89)),
        policy: id(90),
        verification_report: id(91),
        task_scope: id(92),
        fallback: neural_stream_memory_ir_core::materialization::FallbackBinding {
            kind: neural_stream_memory_ir_core::materialization::FallbackKind::ExplicitMemory,
            identity: id(93),
            disable_verification: id(94),
        },
        coordinator,
    };
    assert_eq!(draft.sources.len(), 1);
    let manifest = neural_stream_memory_ir_core::materialization::admit_manifest(draft)
        .map_err(|_error| "manifest must admit")?;
    assert_eq!(manifest.bindings().identity, id(80));
    Ok(
        neural_stream_memory_ir_core::coordinator::TrainedCandidate {
            manifest,
            source: neural_stream_memory_ir_core::coordinator::SourceAdmission {
                decision_identity: id(95),
                decision,
            },
            architecture: neural_stream_memory_ir_core::coordinator::Architecture::Standard,
        },
    )
}

const fn facts() -> neural_stream_memory_ir_core::coordinator::RouteFacts {
    neural_stream_memory_ir_core::coordinator::RouteFacts {
        protocol_identity: crate::support::id(1),
        repository_epoch: crate::support::id(71),
        is_tainted: false,
        is_fallback_admitted: true,
    }
}

#[test]
fn admitted_coordinator_routes_and_protocol_drift_falls_back() -> crate::support::TestResult {
    let admitted = candidate(Decision::Admitted)?;
    let route = neural_stream_memory_ir_core::coordinator::route_trained;
    assert_eq!(
        route(&admitted, facts()),
        Route::Learned {
            manifest: crate::support::id(80),
            source_decision: crate::support::id(95),
        }
    );
    let drifted = neural_stream_memory_ir_core::coordinator::RouteFacts {
        protocol_identity: crate::support::id(2),
        ..facts()
    };
    let Route::Fallback { binding, reason } = route(&admitted, drifted) else {
        return Err("protocol drift must fall back");
    };
    assert_eq!(reason, Reason::ProtocolDrift);
    assert_eq!(binding.identity, crate::support::id(93));
    let no_fallback = neural_stream_memory_ir_core::coordinator::RouteFacts {
        is_fallback_admitted: false,
        is_tainted: true,
        ..facts()
    };
    assert_eq!(
        route(&admitted, no_fallback),
        Route::Denied(Reason::Tainted)
    );
    Ok(())
}

// A manifest without a coordinator binding reports NotCoordinator, not protocol drift.
#[test]
fn missing_coordinator_binding_has_its_own_inactive_reason() -> crate::support::TestResult {
    let candidate = candidate_with_coordinator(Decision::Admitted, None)?;
    let fallback = candidate.manifest.bindings().fallback;
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::route_trained(&candidate, facts()),
        Route::Fallback {
            binding: fallback,
            reason: Reason::NotCoordinator,
        }
    );
    Ok(())
}

#[test]
fn blocked_source_and_unbound_recurrence_stay_inactive() -> crate::support::TestResult {
    let blocked =
        Decision::Blocked(neural_stream_memory_ir_core::looped::BlockReason::SourceNotAdmitted);
    let route = neural_stream_memory_ir_core::coordinator::route_trained;
    assert!(matches!(
        route(&candidate(blocked)?, facts()),
        Route::Fallback {
            reason: Reason::SourceNotAdmitted,
            ..
        }
    ));
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::cohort_use(blocked),
        neural_stream_memory_ir_core::coordinator::CohortUse::Excluded(blocked)
    );
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::cohort_use(Decision::Admitted),
        neural_stream_memory_ir_core::coordinator::CohortUse::Admitted
    );
    let mut recurrent = candidate(Decision::Admitted)?;
    let binding = neural_stream_memory_ir_core::coordinator::RecurrentBinding {
        invocation: neural_stream_memory_ir_core::looped::Invocation {
            requested_steps: 4,
            exit: neural_stream_memory_ir_core::looped::ExitPolicy::FixedDepth,
            cache: neural_stream_memory_ir_core::looped::CachePolicy::FullPerStep,
        },
        executed_steps: 2,
    };
    recurrent.architecture =
        neural_stream_memory_ir_core::coordinator::Architecture::Recurrent(binding);
    assert!(matches!(
        route(&recurrent, facts()),
        Route::Fallback {
            reason: Reason::RecurrentUnbound,
            ..
        }
    ));
    let complete = neural_stream_memory_ir_core::coordinator::RecurrentBinding {
        executed_steps: 4,
        ..binding
    };
    recurrent.architecture =
        neural_stream_memory_ir_core::coordinator::Architecture::Recurrent(complete);
    assert!(matches!(route(&recurrent, facts()), Route::Learned { .. }));
    Ok(())
}

// A coordinator bound to another repository epoch is inactive, and a recurrent
// binding may never execute more steps than it requested.
#[test]
fn repository_epoch_drift_and_overexecuted_recurrence_stay_inactive() -> crate::support::TestResult
{
    let admitted = candidate(Decision::Admitted)?;
    let drifted = neural_stream_memory_ir_core::coordinator::RouteFacts {
        repository_epoch: crate::support::id(72),
        ..facts()
    };
    let Route::Fallback { reason, .. } =
        neural_stream_memory_ir_core::coordinator::route_trained(&admitted, drifted)
    else {
        unreachable!("epoch drift must fall back");
    };
    assert_eq!(reason, Reason::EpochDrift);

    let mut recurrent = admitted;
    let overexecuted = neural_stream_memory_ir_core::coordinator::RecurrentBinding {
        invocation: neural_stream_memory_ir_core::looped::Invocation {
            requested_steps: 2,
            exit: neural_stream_memory_ir_core::looped::ExitPolicy::LearnedThreshold(500_000),
            cache: neural_stream_memory_ir_core::looped::CachePolicy::FullPerStep,
        },
        executed_steps: 3,
    };
    recurrent.architecture =
        neural_stream_memory_ir_core::coordinator::Architecture::Recurrent(overexecuted);
    assert!(matches!(
        neural_stream_memory_ir_core::coordinator::route_trained(&recurrent, facts()),
        Route::Fallback {
            reason: Reason::RecurrentUnbound,
            ..
        }
    ));
    Ok(())
}

// An absent fence identity names no batch, so no buffer may open.
#[test]
fn fence_identities_and_epochs_must_be_present() {
    let open = neural_stream_memory_ir_core::coordinator::open_batch;
    let absent_batch = neural_stream_memory_ir_core::coordinator::EpochFence {
        batch_identity: crate::support::id(0),
        ..fence()
    };
    assert_eq!(open(absent_batch), Err(EpochError::InvalidFence));
    let absent_repository = neural_stream_memory_ir_core::coordinator::EpochFence {
        repository_epoch: epoch(0),
        ..fence()
    };
    assert_eq!(open(absent_repository), Err(EpochError::InvalidFence));
    let absent_policy = neural_stream_memory_ir_core::coordinator::EpochFence {
        policy_epoch: crate::support::id(0),
        ..fence()
    };
    assert_eq!(open(absent_policy), Err(EpochError::InvalidFence));
}

// A note recorded outside the open window is not buffered.
#[test]
fn notes_recorded_outside_the_window_are_refused() -> Result<(), EpochError> {
    let buffer = neural_stream_memory_ir_core::coordinator::open_batch(fence())?;
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::buffer_note(buffer.clone(), &note_plan(61), 99),
        Err(EpochError::OutsideBatch)
    );
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::buffer_note(buffer, &note_plan(61), 200),
        Err(EpochError::OutsideBatch)
    );
    Ok(())
}

// The buffer stops at its declared capacity of 128 notes instead of growing.
#[test]
fn the_buffer_refuses_a_note_past_its_capacity() -> Result<(), EpochError> {
    let mut buffer = neural_stream_memory_ir_core::coordinator::open_batch(fence())?;
    let capacity = 128;
    for index in 1..=capacity {
        let subject = u8::try_from(index).map_err(|_error| EpochError::BufferFull)?;
        buffer = neural_stream_memory_ir_core::coordinator::buffer_note(
            buffer,
            &note_plan(subject),
            120,
        )?;
    }
    assert_eq!(buffer.notes.len(), capacity);
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::buffer_note(
            buffer,
            &note_plan(u8::try_from(capacity + 1).map_err(|_error| EpochError::BufferFull)?),
            120
        ),
        Err(EpochError::BufferFull)
    );
    Ok(())
}

// An admitted decision with an absent identity names no admission.
#[test]
fn an_absent_admission_identity_stays_inactive() -> crate::support::TestResult {
    let mut anonymous = candidate(Decision::Admitted)?;
    anonymous.source.decision_identity = crate::support::id(0);
    assert!(matches!(
        neural_stream_memory_ir_core::coordinator::route_trained(&anonymous, facts()),
        Route::Fallback {
            reason: Reason::SourceNotAdmitted,
            ..
        }
    ));
    Ok(())
}

// Requested depth outside 1..=TRAINED_DEPTH is not a trained recurrent binding.
#[test]
fn requested_depth_outside_the_trained_range_stays_inactive() -> crate::support::TestResult {
    let mut recurrent = candidate(Decision::Admitted)?;
    let exit = neural_stream_memory_ir_core::looped::ExitPolicy::LearnedThreshold(500_000);
    let mut binding = neural_stream_memory_ir_core::coordinator::RecurrentBinding {
        invocation: neural_stream_memory_ir_core::looped::Invocation {
            requested_steps: 0,
            exit,
            cache: neural_stream_memory_ir_core::looped::CachePolicy::FullPerStep,
        },
        executed_steps: 1,
    };
    recurrent.architecture =
        neural_stream_memory_ir_core::coordinator::Architecture::Recurrent(binding);
    assert!(matches!(
        neural_stream_memory_ir_core::coordinator::route_trained(&recurrent, facts()),
        Route::Fallback {
            reason: Reason::RecurrentUnbound,
            ..
        }
    ));
    binding.invocation.requested_steps = neural_stream_memory_ir_core::looped::TRAINED_DEPTH + 1;
    binding.executed_steps = 1;
    assert!(!neural_stream_memory_ir_core::coordinator::is_recurrent_bound(binding));
    Ok(())
}

// The minimum trained request and one executed step are valid inclusive bounds.
#[test]
fn one_requested_and_executed_step_is_a_bound_recurrence() {
    let binding = neural_stream_memory_ir_core::coordinator::RecurrentBinding {
        invocation: neural_stream_memory_ir_core::looped::Invocation {
            requested_steps: 1,
            exit: neural_stream_memory_ir_core::looped::ExitPolicy::LearnedThreshold(500_000),
            cache: neural_stream_memory_ir_core::looped::CachePolicy::FullPerStep,
        },
        executed_steps: 1,
    };
    assert!(neural_stream_memory_ir_core::coordinator::is_recurrent_bound(binding));
    // An adaptive exit may stop early, but never before its first step.
    let unexecuted = neural_stream_memory_ir_core::coordinator::RecurrentBinding {
        executed_steps: 0,
        ..binding
    };
    assert!(!neural_stream_memory_ir_core::coordinator::is_recurrent_bound(unexecuted));
}

fn note(identity: u8, recorded_at: i64) -> neural_stream_memory_ir_core::patch::BufferedNote {
    neural_stream_memory_ir_core::patch::BufferedNote {
        identity: crate::support::id(identity),
        epoch: epoch(71),
        recorded_at,
    }
}

fn buffer(
    notes: Vec<neural_stream_memory_ir_core::patch::BufferedNote>,
) -> neural_stream_memory_ir_core::coordinator::NoteBuffer {
    neural_stream_memory_ir_core::coordinator::NoteBuffer {
        fence: fence(),
        notes,
    }
}

// A buffer's fields are public, so closing rechecks every note: each must be
// one buffer_note could have recorded under this fence, with a present and
// unrepeated identity, the fence's repository epoch, a time inside
// [opened_at, closes_at), and at most 128 of them.
#[test]
fn closing_rechecks_every_buffered_note() -> Result<(), EpochError> {
    use neural_stream_memory_ir_core::coordinator::close_batch;

    let closed = close_batch(buffer(vec![note(60, 120)]), 200)?;
    assert_eq!(closed.notes, [note(60, 120)]);
    let edges = close_batch(buffer(vec![note(60, 100), note(61, 199)]), 200)?;
    assert_eq!(edges.notes.len(), 2);
    let drifted = neural_stream_memory_ir_core::patch::BufferedNote {
        epoch: epoch(99),
        ..note(60, 120)
    };
    assert_eq!(
        close_batch(buffer(vec![drifted]), 200),
        Err(EpochError::RepositoryDrift)
    );
    assert_eq!(
        close_batch(buffer(vec![note(60, 200)]), 200),
        Err(EpochError::OutsideBatch)
    );
    assert_eq!(
        close_batch(buffer(vec![note(60, 250)]), 250),
        Err(EpochError::OutsideBatch)
    );
    assert_eq!(
        close_batch(buffer(vec![note(60, 99)]), 200),
        Err(EpochError::OutsideBatch)
    );
    assert_eq!(
        close_batch(buffer(vec![note(0, 120)]), 200),
        Err(EpochError::WrongAction)
    );
    assert_eq!(
        close_batch(buffer(vec![note(60, 120), note(60, 120)]), 200),
        Err(EpochError::DuplicateNote)
    );
    assert_eq!(
        close_batch(buffer(vec![note(60, 120), note(60, 130)]), 200),
        Err(EpochError::DuplicateNote)
    );
    let mut full: Vec<_> = (1..=128).map(|identity| note(identity, 120)).collect();
    assert_eq!(close_batch(buffer(full.clone()), 200)?.notes.len(), 128);
    full.push(note(129, 120));
    assert_eq!(close_batch(buffer(full), 200), Err(EpochError::BufferFull));
    Ok(())
}

// Closing never trusts a fence open_batch refuses: an absent batch, repository
// epoch, or policy epoch, or a window that is empty or runs backwards.
#[test]
fn closing_rechecks_the_fence() {
    use neural_stream_memory_ir_core::coordinator::{close_batch, EpochFence, NoteBuffer};

    let close = |fence: EpochFence, notes| close_batch(NoteBuffer { fence, notes }, 200);
    let absent_batch = EpochFence {
        batch_identity: crate::support::id(0),
        ..fence()
    };
    assert_eq!(
        close(absent_batch, vec![note(60, 120)]),
        Err(EpochError::InvalidFence)
    );
    let absent_repository = EpochFence {
        repository_epoch: epoch(0),
        ..fence()
    };
    let absent_epoch_note = neural_stream_memory_ir_core::patch::BufferedNote {
        epoch: epoch(0),
        ..note(60, 120)
    };
    assert_eq!(
        close(absent_repository, vec![absent_epoch_note]),
        Err(EpochError::InvalidFence)
    );
    let absent_policy = EpochFence {
        policy_epoch: crate::support::id(0),
        ..fence()
    };
    assert_eq!(
        close(absent_policy, vec![note(60, 120)]),
        Err(EpochError::InvalidFence)
    );
    let backwards = EpochFence {
        opened_at: 200,
        closes_at: 100,
        ..fence()
    };
    assert_eq!(
        close_batch(
            NoteBuffer {
                fence: backwards,
                notes: vec![note(60, 99)]
            },
            150
        ),
        Err(EpochError::InvalidFence)
    );
    let empty_window = EpochFence {
        opened_at: 200,
        ..fence()
    };
    assert_eq!(
        close(empty_window, vec![note(60, 120)]),
        Err(EpochError::InvalidFence)
    );
    // An invalid fence is reported before the boundary it cannot define.
    assert_eq!(
        close_batch(
            NoteBuffer {
                fence: absent_batch,
                notes: vec![note(60, 120)]
            },
            199
        ),
        Err(EpochError::InvalidFence)
    );
    assert!(close(fence(), vec![note(60, 120)]).is_ok());
}

// Only a plan admission could produce enters the buffer: a memory note whose
// subject, protocol and authority decision are all present.
#[test]
fn plans_naming_an_absent_identity_buffer_nothing() -> Result<(), EpochError> {
    use neural_stream_memory_ir_core::coordinator::{buffer_note, open_batch};

    let buffer = open_batch(fence())?;
    let unnamed = note_plan(0);
    assert_eq!(
        buffer_note(buffer.clone(), &unnamed, 120),
        Err(EpochError::WrongAction)
    );
    let mut unauthorized = note_plan(60);
    unauthorized.authority_decision = crate::support::id(0);
    assert_eq!(
        buffer_note(buffer.clone(), &unauthorized, 120),
        Err(EpochError::WrongAction)
    );
    let mut unbound = note_plan(60);
    unbound.proposal.protocol = crate::support::id(0);
    assert_eq!(
        buffer_note(buffer.clone(), &unbound, 120),
        Err(EpochError::WrongAction)
    );
    let buffered = buffer_note(buffer, &note_plan(60), 120)?;
    assert_eq!(buffered.notes, [note(60, 120)]);
    Ok(())
}

// Buffering and reads never trust a fence open_batch refuses: an absent batch,
// repository epoch or policy epoch, or a window that is empty or runs
// backwards. The fence is reported before the time it cannot bound.
#[test]
fn notes_and_reads_under_a_refused_fence_are_refused() {
    use neural_stream_memory_ir_core::coordinator::{
        buffer_note, check_read, EpochFence, EpochObservation, NoteBuffer,
    };

    let refused = [
        EpochFence {
            batch_identity: crate::support::id(0),
            ..fence()
        },
        EpochFence {
            repository_epoch: epoch(0),
            ..fence()
        },
        EpochFence {
            policy_epoch: crate::support::id(0),
            ..fence()
        },
        EpochFence {
            opened_at: 200,
            closes_at: 100,
            ..fence()
        },
        EpochFence {
            opened_at: 200,
            ..fence()
        },
    ];
    let observe = |fence: EpochFence| EpochObservation {
        repository_epoch: fence.repository_epoch,
        policy_epoch: fence.policy_epoch,
        observed_at: 150,
    };
    for fence in refused {
        let empty = NoteBuffer {
            fence,
            notes: Vec::new(),
        };
        assert_eq!(
            buffer_note(empty, &note_plan(60), 150),
            Err(EpochError::InvalidFence),
            "{fence:?}"
        );
        assert_eq!(
            check_read(&fence, &observe(fence)),
            Err(EpochError::InvalidFence),
            "{fence:?}"
        );
    }
    let open = NoteBuffer {
        fence: fence(),
        notes: Vec::new(),
    };
    assert!(buffer_note(open, &note_plan(60), 150).is_ok());
    assert_eq!(check_read(&fence(), &observe(fence())), Ok(()));
}

// A learned exit threshold is a gate probability in parts per million: one
// above one million can never be reached, so it binds no recurrent exit.
#[test]
fn a_learned_threshold_above_one_million_ppm_binds_no_recurrence() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::coordinator::{is_recurrent_bound, route_trained};
    use neural_stream_memory_ir_core::looped::ExitPolicy;

    let binding = |threshold_ppm| neural_stream_memory_ir_core::coordinator::RecurrentBinding {
        invocation: neural_stream_memory_ir_core::looped::Invocation {
            requested_steps: 4,
            exit: ExitPolicy::LearnedThreshold(threshold_ppm),
            cache: neural_stream_memory_ir_core::looped::CachePolicy::FullPerStep,
        },
        executed_steps: 2,
    };
    let mut recurrent = candidate(Decision::Admitted)?;
    for threshold_ppm in [1_000_001, u32::MAX] {
        assert!(!is_recurrent_bound(binding(threshold_ppm)));
        recurrent.architecture = neural_stream_memory_ir_core::coordinator::Architecture::Recurrent(
            binding(threshold_ppm),
        );
        assert_eq!(
            route_trained(&recurrent, facts()),
            Route::Fallback {
                binding: recurrent.manifest.bindings().fallback,
                reason: Reason::RecurrentUnbound,
            }
        );
    }
    assert!(is_recurrent_bound(binding(1_000_000)));
    recurrent.architecture =
        neural_stream_memory_ir_core::coordinator::Architecture::Recurrent(binding(1_000_000));
    assert!(matches!(
        route_trained(&recurrent, facts()),
        Route::Learned { .. }
    ));
    Ok(())
}
