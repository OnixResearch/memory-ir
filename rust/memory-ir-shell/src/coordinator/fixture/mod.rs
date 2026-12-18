//! Deterministic runtime-coordination campaign over fixture adapters.
//!
//! Every policy here is a fixture: no model weights are loaded and no
//! inference runs. The campaign exercises the pure core through the shell
//! flow and records typed outcomes for the evidence runner.

mod accounting;
mod arms;
mod checks;
mod gates;
mod lifecycle;
mod rows;
/// Frozen protocol, views, tasks, and episodes.
pub mod sample;

pub use checks::INVALID_ACTIONS;
pub use rows::{
    AblationRow, ArmRow, BeliefRow, Campaign, CaseRow, CohortRow, Control, CostRow, EpochRow,
    ExclusionRow, IneligibleRow, NecessityRow, OperationRow, ProgressRow, ProtocolRow, RankedRow,
    RecurrentRow, SelectionRow, TallyRow, TaskRow, ViewRow,
};

/// Evidence rows gathered before controls are evaluated.
pub(super) struct Rows {
    arms: Vec<ArmRow>,
    selection: SelectionRow,
    ablations: Vec<AblationRow>,
    invalid_actions: Vec<CaseRow>,
    necessity: Vec<NecessityRow>,
    progress: Vec<ProgressRow>,
    epochs: EpochRow,
    routes: Vec<CaseRow>,
    cohort: CohortRow,
    recurrent: Vec<RecurrentRow>,
}

/// Run the campaign, consuming the published looped-model report at `report`.
pub fn evaluate(report: &std::path::Path) -> Result<Campaign, super::Error> {
    let published = super::read_published(report)?;
    let protocol = sample::protocol()?;
    let selection_protocol = selection_protocol(&protocol);
    let (rows, results) = gather(&published, &selection_protocol)?;
    let views = view_row()?;
    let mut controls = gates::view_controls(&protocol, &views);
    controls.extend(gates::selection_controls(
        &rows,
        &selection_protocol,
        &results,
    )?);
    controls.extend(gates::progress_controls(&rows));
    controls.extend(gates::action_controls(&rows));
    controls.extend(gates::route_controls(&rows));
    Ok(campaign(&protocol, views, rows, controls))
}

fn gather(
    published: &super::PublishedDecision,
    selection_protocol: &neural_stream_memory_ir_core::coordinator::SelectionProtocol,
) -> Result<
    (
        Rows,
        Vec<neural_stream_memory_ir_core::coordinator::ArmResult>,
    ),
    super::Error,
> {
    let mut runs = Vec::with_capacity(neural_stream_memory_ir_core::coordinator::ARM_KINDS.len());
    for arm in neural_stream_memory_ir_core::coordinator::ARM_KINDS {
        runs.push(arms::run_arm(arm, selection_protocol.contract)?);
    }
    let results: Vec<_> = runs.iter().map(|run| run.result).collect();
    debug_assert!(runs.len() == neural_stream_memory_ir_core::coordinator::ARM_KINDS.len());
    debug_assert!(results.len() == runs.len());
    let selection =
        neural_stream_memory_ir_core::coordinator::select_arm(selection_protocol, &results)
            .map_err(super::Error::Core)?;
    let routes = lifecycle::routing(published)?;
    let is_other_routable = routes.first().is_some_and(|row| row.outcome == "learned");
    let rows = Rows {
        arms: runs.into_iter().map(|run| run.row).collect(),
        selection: selection_row(selection_protocol, &selection),
        ablations: checks::ablations()?,
        invalid_actions: checks::invalid_actions()?,
        necessity: checks::necessity()?,
        progress: checks::progress(),
        epochs: lifecycle::epochs()?,
        cohort: lifecycle::cohort(published, is_other_routable),
        routes,
        recurrent: accounting::recurrent()?,
    };
    Ok((rows, results))
}

pub(super) fn campaign(
    protocol: &neural_stream_memory_ir_core::coordinator::Protocol,
    views: ViewRow,
    rows: Rows,
    controls: Vec<Control>,
) -> Campaign {
    let is_all_passed = controls.iter().all(|control| control.is_passed);
    debug_assert!(!controls.is_empty());
    debug_assert!(gates::has_unique_names(&controls));
    Campaign {
        schema: "neural-stream.runtime-coordination-campaign.v1",
        protocol: ProtocolRow {
            identity: super::hex(protocol.identity),
            operations: neural_stream_memory_ir_core::coordinator::ACTION_KINDS
                .iter()
                .map(|kind| OperationRow {
                    name: kind.operation_name(),
                    identity: super::hex(protocol.operations.operation(*kind)),
                })
                .collect(),
        },
        tasks: sample::tasks()
            .iter()
            .map(|task| TaskRow {
                name: task.name,
                family: task.family,
                is_memory_required: task.is_memory_required,
            })
            .collect(),
        views,
        arms: rows.arms,
        selection: rows.selection,
        ablations: rows.ablations,
        invalid_actions: rows.invalid_actions,
        necessity: rows.necessity,
        progress: rows.progress,
        epochs: rows.epochs,
        materialization: rows.routes,
        cohort: rows.cohort,
        recurrent: rows.recurrent,
        controls,
        is_all_passed,
        non_claims: vec![
            "fixture policies execute no model weights and make no inference claim",
            "arm results are mechanism fixtures, not a benefit or generalization measurement",
            "no recurrent model is admitted; executed-work rows use synthetic traces",
            "views, actions, and admitted plans grant no memory or effect authority",
        ],
    }
}

fn selection_protocol(
    protocol: &neural_stream_memory_ir_core::coordinator::Protocol,
) -> neural_stream_memory_ir_core::coordinator::SelectionProtocol {
    let mut tasks = blake3::Hasher::new();
    for task in sample::tasks() {
        tasks.update(task.name.as_bytes());
    }
    neural_stream_memory_ir_core::coordinator::SelectionProtocol {
        contract: neural_stream_memory_ir_core::coordinator::MatchedContract {
            tasks: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                *tasks.finalize().as_bytes(),
            ),
            authority: sample::id(6),
            tools: protocol.identity,
            budget: sample::id(14),
            seed_policy: sample::id(15),
        },
        terminal_selector: sample::id(0x81),
        exploration_priority: sample::id(0x82),
    }
}

fn selection_row(
    protocol: &neural_stream_memory_ir_core::coordinator::SelectionProtocol,
    selection: &neural_stream_memory_ir_core::coordinator::Selection,
) -> SelectionRow {
    SelectionRow {
        terminal_selector: super::hex(protocol.terminal_selector),
        exploration_priority: super::hex(protocol.exploration_priority),
        ineligible: selection
            .ineligible
            .iter()
            .map(|item| IneligibleRow {
                arm: arms::label(item.kind),
                reason: format!("{:?}", item.reason),
            })
            .collect(),
        unknown_cost: selection
            .unknown_cost
            .iter()
            .map(|arm| arms::label(*arm))
            .collect(),
        ranked: selection
            .ranked
            .iter()
            .map(|item| RankedRow {
                arm: arms::label(item.kind),
                total_cost_count: item.total_cost_count,
                rank: item.rank,
            })
            .collect(),
        selected: selection.selected.map(arms::label),
    }
}

fn view_row() -> Result<ViewRow, super::Error> {
    let source = sample::view_source()?;
    let views =
        neural_stream_memory_ir_core::coordinator::project_views(&source, sample::bounds(None))
            .map_err(super::Error::Core)?;
    let tight = neural_stream_memory_ir_core::coordinator::ViewBounds {
        experience_items: 1,
        ..sample::bounds(None)
    };
    let bounded = neural_stream_memory_ir_core::coordinator::project_views(&source, tight)
        .map_err(super::Error::Core)?;
    debug_assert!(bounded.experience.len() <= 1);
    let mut belief = Vec::with_capacity(views.belief.len());
    for entry in &views.belief {
        belief.push(BeliefRow {
            identity: super::hex(entry.content_identity),
            standing: format!("{:?}", entry.standing),
            confidence_ppm: entry.confidence.confidence_ppm(),
            provenance_count: super::flow::count_u32(entry.provenance.len())?,
        });
    }
    debug_assert!(belief.len() == views.belief.len());
    Ok(ViewRow {
        belief,
        progress_count: super::flow::count_u32(views.progress.len())?,
        experience_count: super::flow::count_u32(views.experience.len())?,
        bounded_exclusions: bounded
            .exclusions
            .iter()
            .map(|item| ExclusionRow {
                view: format!("{:?}", item.view),
                reason: format!("{:?}", item.reason),
            })
            .collect(),
        rendered_bytes: super::render(&views, sample::RENDER_LIMIT_BYTES)?.byte_count,
        is_small_bound_truncated: super::render(&views, 96)?.is_truncated,
        is_canonical: views.is_canonical,
        has_authority: views.has_authority,
    })
}
