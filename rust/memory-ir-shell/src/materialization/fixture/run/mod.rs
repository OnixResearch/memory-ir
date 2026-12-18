//! Deterministic execution of the frozen scalar-pilot campaign.

use super::super::ports::{DatasetPort, TensorStorePort};

mod gates;
mod phases;
mod reporting;
#[cfg(test)]
mod tests;

type Partition = neural_stream_memory_ir_core::materialization::evaluation::Partition;
type Scored = neural_stream_memory_ir_core::materialization::evaluation::Scored;
type Verdict = neural_stream_memory_ir_core::materialization::evaluation::Verdict;
type CohortRow = neural_stream_memory_ir_core::materialization::evaluation::CohortRow;
type Retained = neural_stream_memory_ir_core::materialization::evaluation::Retained;
type Cohorts = super::inputs::Cohorts;
type Identity = neural_stream_memory_ir_contracts_core::ContentIdentity;
type Parameters = super::super::ports::TensorParameters;

/// Explicit non-claims for this campaign.
pub const NON_CLAIMS: [&str; 6] = [
    "the pilot composes the frozen in-process corpus and authenticates no native execution",
    "the adapter arm is the fixture evaluator's binary64 sigmoid, not an authenticated prediction",
    "nearest-retained lookup is not differential privacy, safe forgetting, or extraction resistance",
    "wall time is excluded from the frozen receipt because it is not reproducible",
    "the campaign establishes no production routing, rebuild, deployment, or promotion",
    "the synthetic cohort establishes no useful production memory or general capability",
];

/// Complete observations of one full campaign execution.
#[derive(Clone, Debug, PartialEq)]
struct Outcome {
    dataset: super::DatasetRow,
    products: Vec<super::ProductRow>,
    training: super::TrainingRow,
    arms: Vec<super::ArmRow>,
    benefit: Vec<super::BenefitRow>,
    base_regression: Vec<super::BaseRow>,
    interference: super::InterferenceRow,
    privacy: super::PrivacyRow,
    cost: super::CostRow,
    fallback: super::FallbackRow,
    corruption: Vec<super::Control>,
    controls: Vec<super::Control>,
    verdict: Verdict,
}

/// Everything read once from the injected ports.
struct Loaded {
    corpus: Vec<Retained>,
    cohorts: Cohorts,
    observation: super::super::ports::DatasetObservation,
    tensor: Vec<u8>,
    transcript: Vec<u8>,
    training: super::TrainingRow,
}

/// Everything measured once over the admitted partitions.
struct Measured {
    arms: Vec<super::ArmRow>,
    benefit: Vec<super::BenefitRow>,
    base_regression: Vec<super::BaseRow>,
    final_scored: Scored,
    final_rows: Vec<CohortRow>,
}

/// Run the complete bounded campaign twice. The second run replays the first
/// only when every observed row is identical, and every control of both runs
/// must pass.
pub fn evaluate(artifacts: super::Artifacts) -> Result<super::Campaign, super::Failure> {
    // PilotHost::new cannot refuse a path, so an empty pilot or output path,
    // which names nothing, is refused here before any port runs.
    if artifacts.pilot.as_os_str().is_empty() || artifacts.output.as_os_str().is_empty() {
        return Err(super::Failure::Input);
    }
    let first = build(&artifacts)?;
    let second = build(&artifacts)?;
    Ok(report(first, &second))
}

/// Report the first execution against its replay. The replay holds only when
/// the second execution observed every row identically, and every corruption
/// and control row of both executions must pass.
fn report(first: Outcome, second: &Outcome) -> super::Campaign {
    let is_repeatable = first == *second;
    let is_ordered = first.arms.len()
        == super::report::PARTITIONS
            .len()
            .saturating_mul(super::report::ARMS.len())
        && first.arms[0].partition == "development"
        && first.arms[super::report::ARMS.len()].partition == "selection"
        && first.arms[super::report::ARMS.len().saturating_mul(2)].partition == "final";
    let mut controls = first.controls;
    controls.push(super::control(
        "selection-measured-before-final",
        is_ordered,
    ));
    let is_all_passed = first
        .corruption
        .iter()
        .chain(&controls)
        .chain(&second.corruption)
        .chain(&second.controls)
        .all(|row| row.is_passed);
    assert_eq!(first.products.len(), 2);
    debug_assert!(controls.len() >= 20);
    super::Campaign {
        schema: "neural-stream.parametric-memory-materialization-campaign.v1",
        dimensions: super::DIMENSIONS.to_vec(),
        dataset: first.dataset,
        products: first.products,
        training: first.training,
        arms: first.arms,
        benefit: first.benefit,
        base_regression: first.base_regression,
        interference: first.interference,
        privacy: first.privacy,
        cost: first.cost,
        replay: super::ReplayRow {
            is_repeatable,
            partitions_replayed: super::PARTITION_COUNT,
        },
        fallback: first.fallback,
        reuse: crate::materialization::reuse::decisions(),
        verdict: reporting::verdict_label(first.verdict),
        corruption: first.corruption,
        controls,
        all_passed: is_all_passed,
        non_claims: NON_CLAIMS.to_vec(),
    }
}

fn load(host: &mut super::PilotHost) -> Result<Loaded, super::Failure> {
    let observation = host.observe().map_err(|_error| super::Failure::Dataset)?;
    let corpus = neural_stream_memory_ir_core::materialization::evaluation::admit_dataset(
        &observation.training,
    )
    .map_err(|_error| super::Failure::Dataset)?;
    let cohorts = super::report::admitted_cohorts(&observation.cohorts)?;
    let expected_tensor = host
        .reported_tensor_bytes()
        .ok_or(super::Failure::Product)?;
    let expected_transcript = host
        .reported_transcript_bytes()
        .ok_or(super::Failure::Product)?;
    let tensor = host
        .serve(super::super::ports::ProductRole::Tensor, expected_tensor)
        .map_err(|_error| super::Failure::Product)?;
    let transcript = host
        .serve(
            super::super::ports::ProductRole::Transcript,
            expected_transcript,
        )
        .map_err(|_error| super::Failure::Product)?;
    let decoded = crate::materialization::scalar::decode(&tensor.bytes, &transcript.bytes, 200)
        .map_err(|_error| super::Failure::Product)?;
    let parameters = Parameters {
        weight: decoded.parameters()[0],
        bias: decoded.parameters()[1],
    };
    let loaded = Loaded {
        corpus,
        cohorts,
        observation,
        tensor: tensor.bytes,
        transcript: transcript.bytes,
        training: reporting::training_row(&decoded, parameters),
    };
    assert_eq!(loaded.training.steps, 200);
    debug_assert_eq!(loaded.corpus.len(), 32);
    Ok(loaded)
}

fn measure(host: &mut super::PilotHost, loaded: &Loaded) -> Result<Measured, super::Failure> {
    let parameters = loaded.training.parameters;
    let mut arms = Vec::with_capacity(
        super::report::PARTITIONS
            .len()
            .saturating_mul(super::report::ARMS.len()),
    );
    let mut benefit = Vec::with_capacity(super::report::PARTITIONS.len());
    let mut base_regression = Vec::with_capacity(super::report::PARTITIONS.len());
    let mut final_scored = None;
    let mut final_rows = None;
    for (label, partition) in super::report::PARTITIONS {
        let rows = super::report::cohort_rows(&loaded.cohorts, partition)?;
        let scored =
            super::report::measure_partition(host, partition, &rows, &loaded.corpus, parameters)?;
        arms.extend(reporting::arm_rows(label, &scored));
        benefit.push(reporting::benefit_row(label, &scored));
        base_regression.push(reporting::base_row(label, &scored));
        if partition == Partition::Final {
            final_scored = Some(scored);
            final_rows = Some(rows);
        }
    }
    let measured = Measured {
        arms,
        benefit,
        base_regression,
        final_scored: final_scored.ok_or(super::Failure::Control)?,
        final_rows: final_rows.ok_or(super::Failure::Control)?,
    };
    assert_eq!(measured.base_regression.len(), 3);
    debug_assert_eq!(measured.final_rows.len(), 16);
    Ok(measured)
}

fn build(artifacts: &super::Artifacts) -> Result<Outcome, super::Failure> {
    let manifest = super::study::manifest()?;
    let mut host = super::PilotHost::new(artifacts.clone());
    let loaded = load(&mut host)?;
    let measured = measure(&mut host, &loaded)?;
    phases::finalize(&manifest, artifacts, &mut host, &loaded, measured)
}
