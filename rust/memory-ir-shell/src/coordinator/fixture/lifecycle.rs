type Arm = neural_stream_memory_ir_core::coordinator::ArmKind;
type Route = neural_stream_memory_ir_core::coordinator::Route;
type State = neural_stream_memory_ir_core::coordinator::MemoryState;

/// Decoder layers used by the synthetic recurrent traces.
pub const TRACE_LAYERS: u16 = 24;

/// Buffer notes in one batch, reject early consolidation, and consolidate at the boundary.
pub fn epochs() -> Result<super::rows::EpochRow, super::super::Error> {
    let tasks = super::sample::tasks();
    let note_task = tasks
        .iter()
        .find(|task| task.name == "failure-note")
        .ok_or(super::super::Error::Decision("note task missing"))?;
    let run = super::arms::run_task(
        Arm::Deterministic,
        note_task,
        State::Valid,
        super::sample::bounds(None),
    )?;
    let buffer = run.episode.buffer;
    let early = neural_stream_memory_ir_core::coordinator::close_batch(
        buffer.clone(),
        super::sample::BOUNDARY_TIME - 1,
    );
    let closed = neural_stream_memory_ir_core::coordinator::close_batch(
        buffer,
        super::sample::BOUNDARY_TIME,
    )
    .map_err(super::super::Error::Epoch)?;
    let mut input = crate::patch::fixture::sample::compile_input();
    input.closed_epoch = closed.closed_epoch;
    input.boundary_closed_at = closed.boundary_closed_at;
    input.current_time = super::sample::BOUNDARY_TIME;
    input.notes.clone_from(&closed.notes);
    debug_assert!(input.boundary_closed_at <= input.current_time);
    let mut draft = crate::patch::fixture::sample::proposal();
    draft.input_notes = closed.notes.iter().map(|note| note.identity).collect();
    debug_assert!(draft.input_notes.len() == closed.notes.len());
    draft.operations = crate::patch::fixture::sample::operations()
        .into_iter()
        .filter(|operation| {
            operation.kind == neural_stream_memory_ir_core::patch::OperationKind::Supersede
        })
        .collect();
    let mut proposer = crate::patch::fixture::Proposer::new(draft);
    let plan = crate::patch::compile(&mut proposer, input)
        .map_err(|_error| super::super::Error::Decision("boundary consolidation rejected"))?;
    let (drift_outcome, drift_read_count) = drift_probe()?;
    Ok(super::rows::EpochRow {
        notes: closed
            .notes
            .iter()
            .map(|note| super::super::hex(note.identity))
            .collect(),
        closed_epoch: super::super::hex(closed.closed_epoch.content_identity()),
        boundary_closed_at: closed.boundary_closed_at,
        early_close: format!("{:?}", early.map(|batch| batch.notes.len())),
        candidate_operations: plan
            .candidate
            .operations
            .iter()
            .map(|operation| format!("{:?}", operation.kind))
            .collect(),
        transaction_begun: plan.transaction_begun,
        has_promotion_authority: plan.candidate.has_promotion_authority(),
        drift_outcome,
        drift_read_count,
    })
}

/// Run one episode against drifting memory; report its first outcome and read count.
fn drift_probe() -> Result<(String, u32), super::super::Error> {
    let mut drifting = super::super::fake::Memory::drifting();
    let mut policy = super::arms::adapter(Arm::Deterministic);
    let episode = super::sample::episode(
        super::sample::bounds(None),
        super::sample::RENDER_LIMIT_BYTES,
    )?;
    let drifted = super::super::run(&mut policy, &mut drifting, episode, 1)?;
    let outcome = drifted
        .outcomes
        .first()
        .map_or_else(String::new, |outcome| format!("{outcome:?}"));
    Ok((outcome, drifting.read_count()))
}

/// Route the trained coordinator under current, drifted, tainted, and blocked facts.
pub fn routing(
    published: &super::super::PublishedDecision,
) -> Result<Vec<super::rows::CaseRow>, super::super::Error> {
    let manifest = crate::materialization::fixture::study::manifest()
        .map_err(|_error| super::super::Error::Decision("coordinator manifest rejected"))?;
    let cases = route_cases(&manifest, published)?;
    let mut rows: Vec<super::rows::CaseRow> = cases
        .iter()
        .map(|(case, trained, facts)| super::rows::CaseRow {
            case,
            outcome: route_label(neural_stream_memory_ir_core::coordinator::route_trained(
                trained, *facts,
            )),
            read_count: 0,
        })
        .collect();
    let mut incomplete = manifest.bindings().clone();
    let neural_stream_memory_ir_core::materialization::Derivation::Trained(training) =
        &mut incomplete.derivation
    else {
        return Err(super::super::Error::Decision(
            "coordinator manifest is not trained",
        ));
    };
    training.optimizer = super::sample::id(0);
    rows.push(super::rows::CaseRow {
        case: "incomplete-manifest",
        outcome: format!(
            "{:?}",
            neural_stream_memory_ir_core::materialization::admit_manifest(incomplete).map(|_| ())
        ),
        read_count: 0,
    });
    debug_assert!(rows.len() == cases.len().saturating_add(1));
    debug_assert!(rows.iter().all(|row| row.read_count == 0));
    Ok(rows)
}

type RouteCase = (
    &'static str,
    neural_stream_memory_ir_core::coordinator::TrainedCandidate,
    neural_stream_memory_ir_core::coordinator::RouteFacts,
);

fn route_cases(
    manifest: &neural_stream_memory_ir_core::materialization::AdapterManifest,
    published: &super::super::PublishedDecision,
) -> Result<[RouteCase; 7], super::super::Error> {
    let facts = bound_facts(manifest)?;
    let admitted = neural_stream_memory_ir_core::coordinator::SourceAdmission {
        decision_identity: super::sample::id(0x70),
        decision: neural_stream_memory_ir_core::looped::Decision::Admitted,
    };
    let ouro = neural_stream_memory_ir_core::coordinator::SourceAdmission {
        decision_identity: published.identity,
        decision: published.decision,
    };
    let standard = neural_stream_memory_ir_core::coordinator::Architecture::Standard;
    let candidate =
        |source, architecture| neural_stream_memory_ir_core::coordinator::TrainedCandidate {
            manifest: manifest.clone(),
            source,
            architecture,
        };
    let is_tainted = is_drift_tainted(manifest)?;
    let current_protocol = super::sample::protocol()?.identity;
    debug_assert!(current_protocol != facts.protocol_identity);
    debug_assert!(facts.is_fallback_admitted);
    debug_assert!(!facts.is_tainted);
    Ok([
        ("current-protocol", candidate(admitted, standard), facts),
        (
            "protocol-drift",
            candidate(admitted, standard),
            neural_stream_memory_ir_core::coordinator::RouteFacts {
                protocol_identity: current_protocol,
                ..facts
            },
        ),
        (
            "epoch-drift",
            candidate(admitted, standard),
            neural_stream_memory_ir_core::coordinator::RouteFacts {
                repository_epoch: super::sample::id(0x72),
                ..facts
            },
        ),
        (
            "tainted-dependency",
            candidate(admitted, standard),
            neural_stream_memory_ir_core::coordinator::RouteFacts {
                is_tainted,
                ..facts
            },
        ),
        ("ouro-not-adopted", candidate(ouro, recurrent(4)), facts),
        (
            "recurrent-depth-unbound",
            candidate(admitted, recurrent(2)),
            facts,
        ),
        (
            "fallback-unavailable",
            candidate(admitted, standard),
            neural_stream_memory_ir_core::coordinator::RouteFacts {
                is_tainted,
                is_fallback_admitted: false,
                ..facts
            },
        ),
    ])
}

fn bound_facts(
    manifest: &neural_stream_memory_ir_core::materialization::AdapterManifest,
) -> Result<neural_stream_memory_ir_core::coordinator::RouteFacts, super::super::Error> {
    let bound = manifest
        .bindings()
        .coordinator
        .ok_or(super::super::Error::Decision("coordinator binding missing"))?;
    Ok(neural_stream_memory_ir_core::coordinator::RouteFacts {
        protocol_identity: bound.action_protocol,
        repository_epoch: bound.repository_epoch,
        is_tainted: false,
        is_fallback_admitted: true,
    })
}

const fn recurrent(executed_steps: u8) -> neural_stream_memory_ir_core::coordinator::Architecture {
    neural_stream_memory_ir_core::coordinator::Architecture::Recurrent(
        neural_stream_memory_ir_core::coordinator::RecurrentBinding {
            invocation: invocation(neural_stream_memory_ir_core::looped::ExitPolicy::FixedDepth),
            executed_steps,
        },
    )
}

fn is_drift_tainted(
    manifest: &neural_stream_memory_ir_core::materialization::AdapterManifest,
) -> Result<bool, super::super::Error> {
    let lifecycle = crate::materialization::fixture::study::Lifecycle {
        status: neural_stream_memory_ir_core::materialization::AdapterStatus::Promoted,
        is_fenced: false,
        is_exact_memory: false,
    };
    let case = crate::materialization::fixture::study::routing_case(manifest.clone(), lifecycle);
    let mut current = case.request.current;
    debug_assert!(manifest.bindings().coordinator.is_some());
    current.coordinator = current.coordinator.map(|binding| {
        neural_stream_memory_ir_core::materialization::CoordinatorBinding {
            action_protocol: super::sample::id(0x71),
            ..binding
        }
    });
    debug_assert!(
        current.coordinator.map(|binding| binding.action_protocol) == Some(super::sample::id(0x71))
    );
    let decision =
        neural_stream_memory_ir_core::materialization::plan_remediation(manifest, &current)
            .map_err(|_error| super::super::Error::Decision("remediation context rejected"))?;
    Ok(matches!(
        decision,
        neural_stream_memory_ir_core::materialization::RemediationDecision::Tainted(_)
    ))
}

/// Stable routing label without identity bytes.
#[must_use]
pub fn route_label(route: Route) -> String {
    match route {
        Route::Learned { .. } => "learned".to_owned(),
        Route::Fallback { reason, .. } => format!("fallback:{reason:?}"),
        Route::Denied(reason) => format!("denied:{reason:?}"),
    }
}

/// Record the consumed looped-model decision and the cohort's use.
#[must_use]
pub fn cohort(
    published: &super::super::PublishedDecision,
    is_other_family_routable: bool,
) -> super::rows::CohortRow {
    let cohort_use = match neural_stream_memory_ir_core::coordinator::cohort_use(published.decision)
    {
        neural_stream_memory_ir_core::coordinator::CohortUse::Admitted => "admitted".to_owned(),
        neural_stream_memory_ir_core::coordinator::CohortUse::Excluded(_) => "excluded".to_owned(),
    };
    super::rows::CohortRow {
        cohort: "ouro-looped-pilot",
        published_decision: published.label.clone(),
        report_blake3: published.report_blake3.clone(),
        report_file_blake3: super::super::hex(published.identity),
        cohort_use,
        blocks_other_families: !is_other_family_routable,
    }
}

pub(super) const fn invocation(
    exit: neural_stream_memory_ir_core::looped::ExitPolicy,
) -> neural_stream_memory_ir_core::looped::Invocation {
    neural_stream_memory_ir_core::looped::Invocation {
        requested_steps: 4,
        exit,
        cache: neural_stream_memory_ir_core::looped::CachePolicy::FullPerStep,
    }
}
