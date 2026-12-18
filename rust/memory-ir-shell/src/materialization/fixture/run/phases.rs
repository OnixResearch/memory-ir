//! Frozen control assembly and outcome reporting for one campaign execution.

type AdapterManifest = neural_stream_memory_ir_core::materialization::AdapterManifest;
type Verdict = neural_stream_memory_ir_core::materialization::evaluation::Verdict;

/// Everything observed through routing, effects, and corruption controls.
struct Observed {
    interference: super::super::InterferenceRow,
    privacy: super::super::PrivacyRow,
    fallback: super::super::FallbackRow,
    corruption: Vec<super::super::Control>,
    controls: Vec<super::super::Control>,
    verdict: Verdict,
}

/// Observe routing, effect, and corruption controls for one execution.
pub(super) fn finalize(
    manifest: &AdapterManifest,
    artifacts: &super::super::Artifacts,
    host: &mut super::super::PilotHost,
    loaded: &super::Loaded,
    measured: super::Measured,
) -> Result<super::Outcome, super::super::Failure> {
    let (interference, privacy, routing, promotion_denied, fenced_denied) =
        super::super::report::routing_controls(manifest, &loaded.corpus, &loaded.cohorts)?;
    let fallback = super::super::effects::fallback_sequence(
        super::super::effects::FallbackInput {
            manifest,
            promotion_denied,
            fenced_denied,
        },
        artifacts,
    )?;
    let corruption = super::super::inputs::corruption_controls(
        host,
        &loaded.tensor,
        &loaded.transcript,
        &loaded.corpus,
        &measured.final_rows,
    );
    let mut controls = routing;
    controls.extend(super::super::effects::fallback_controls(&fallback));
    for (name, is_passed) in super::gates::verdict_rows(host, loaded, &measured) {
        controls.push(super::super::control(name, is_passed));
    }
    controls.push(super::super::control(
        "product-write-port-bounded",
        super::super::inputs::write_control(&artifacts.output),
    ));
    assert!(fallback.is_complete);
    assert!(controls.len() >= 19);
    let observed = Observed {
        interference,
        privacy,
        fallback,
        corruption,
        controls,
        verdict: super::reporting::campaign_verdict(&measured.final_scored),
    };
    Ok(report_outcome(
        measured,
        loaded,
        super::reporting::cost_row(host, loaded),
        observed,
    ))
}

/// Report one complete bounded campaign from its observed phases.
fn report_outcome(
    measured: super::Measured,
    loaded: &super::Loaded,
    cost: super::super::CostRow,
    observed: Observed,
) -> super::Outcome {
    let outcome = super::Outcome {
        dataset: super::reporting::dataset_row(
            &loaded.observation,
            &loaded.corpus,
            &loaded.cohorts,
        ),
        products: super::reporting::product_rows(loaded),
        training: super::reporting::training_copy(loaded),
        arms: measured.arms,
        benefit: measured.benefit,
        base_regression: measured.base_regression,
        interference: observed.interference,
        privacy: observed.privacy,
        cost,
        fallback: observed.fallback,
        corruption: observed.corruption,
        controls: observed.controls,
        verdict: observed.verdict,
    };
    assert_eq!(outcome.products.len(), 2);
    debug_assert_eq!(outcome.arms.len(), super::gates::expected_arm_rows());
    outcome
}
