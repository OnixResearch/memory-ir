//! Focused controls for the parametric-memory materialization campaign.
//!
//! Synthetic producer artifacts only. They exercise decoding, admission,
//! scoring, the injected ports, and the fallback sequence. They are not
//! candidate training, held-out evidence, or an execution witness.

pub use neural_stream_memory_ir_core::materialization::evaluation::{
    Partition, Retained, frozen_magnitude,
};
pub use neural_stream_memory_ir_core::materialization::{AdapterStatus, quiescence};
pub use neural_stream_memory_ir_shell::materialization::fixture::{
    Artifacts, PilotHost, evaluate, identity, study,
};
pub use neural_stream_memory_ir_shell::materialization::{
    ArmKind, Attempt, DatasetPort, EvaluationRequest, EvaluatorPort, Failure, PortFailure,
    ProductRole, RebuildPort, RebuildRequest, ServedProduct, TensorParameters, TensorStorePort,
};

type TestResult<T = ()> = Result<T, String>;

const PILOT_HEADER: &str = "NEURAL_SCALAR_PILOT_V1\n";
const TENSOR: &str =
    "NEURAL_SCALAR_TENSOR_V1\nbinary64-decimal\nshape=2\nweight,bias\n0.125\n-0.0625\n";
const TENSOR_BYTES: u64 = TENSOR.len() as u64;
const TRANSCRIPT_BYTES: u64 = 2_560;
const TRANSCRIPT_ROWS: usize = 200;

fn item(step: u32) -> neural_stream_memory_ir_contracts_core::ItemCount {
    neural_stream_memory_ir_contracts_core::ItemCount::from_items(u64::from(step))
}

fn training_families() -> [u8; 4] {
    [0, 2, 4, 6]
}

fn row(scalar: f64, is_positive: bool) -> String {
    format!("{} {}\n", scalar, if is_positive { "1.0" } else { "0.0" })
}

/// One label's sixteen frozen rows in admission order.
fn cohort_lines(label: &str, partition: Partition) -> String {
    let mut text = String::new();
    for family in partition.families().unwrap_or([0, 0]) {
        for is_negative in [true, false] {
            for step in 1..=4 {
                let magnitude = frozen_magnitude(family, item(step));
                text.push_str(&format!("{label} {family} {step} "));
                text.push_str(&row(
                    if is_negative { -magnitude } else { magnitude },
                    !is_negative,
                ));
            }
        }
    }
    text
}

/// One label's sixteen admitted explicit-memory answers.
fn nearest_lines(label: &str, partition: Partition) -> String {
    let mut text = String::new();
    for family in partition.families().unwrap_or([0, 0]) {
        for is_negative in [true, false] {
            for step in 1..=4 {
                let answer = if is_negative { "0.0" } else { "1.0" };
                text.push_str(&format!("{label} {family} {step} {answer}\n"));
            }
        }
    }
    text
}

/// Partition sections in the producer's frozen order.
const SECTIONS: [(&str, Partition); 3] = [
    ("development", Partition::Development),
    ("selection", Partition::Selection),
    ("final", Partition::Final),
];

/// Build one complete synthetic pilot export.
fn complete_pilot() -> String {
    pilot_in_order(SECTIONS)
}

/// Build one synthetic pilot export with its held-out sections in `order`.
fn pilot_in_order(order: [(&str, Partition); 3]) -> String {
    let mut text = String::from(PILOT_HEADER);
    for family in training_families() {
        for is_negative in [true, false] {
            for step in 1..=4 {
                let magnitude = frozen_magnitude(family, item(step));
                text.push_str(&format!("training {family} {step} "));
                text.push_str(&row(
                    if is_negative { -magnitude } else { magnitude },
                    !is_negative,
                ));
            }
        }
    }
    for (label, partition) in order {
        text.push_str(&cohort_lines(label, partition));
    }
    text.push_str("NEAREST\n");
    for (label, partition) in order {
        text.push_str(&nearest_lines(label, partition));
    }
    text.push_str(&format!("tensor-bytes {TENSOR_BYTES}\n"));
    text.push_str(&format!("transcript-bytes {TRANSCRIPT_BYTES}\n"));
    text.push_str("SCALAR_PILOT_WRITTEN execution_authentication=external promotion=denied\n");
    assert!(text.starts_with(PILOT_HEADER));
    assert!(text.contains("training 0 1"));
    text
}

/// Build one numerically valid synthetic transcript.
fn transcript() -> TestResult<String> {
    let mut text =
        String::from("NEURAL_SCALAR_TRANSCRIPT_V1\ncompleted=1\nsteps=200\nsamples=32\nrate=0.4\n");
    for ordinal in 0..TRANSCRIPT_ROWS {
        text.push_str(&format!("{ordinal} 0.25 0.0\n"));
    }
    let observed_bytes = u64::try_from(text.len()).map_err(|error| error.to_string())?;
    assert_eq!(observed_bytes, TRANSCRIPT_BYTES);
    Ok(text)
}

/// One isolated test workspace under the target directory supplied to Cargo.
fn workspace(name: &str) -> TestResult<std::path::PathBuf> {
    let directory = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("neural-stream-pilot-{name}"));
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    Ok(directory)
}

/// Write one isolated artifact set for a named control.
fn artifacts(name: &str) -> TestResult<Artifacts> {
    let directory = workspace(name)?;
    let output = directory.join("output");
    std::fs::create_dir_all(&output).map_err(|error| error.to_string())?;
    let pilot = directory.join("pilot.txt");
    let tensor = directory.join("tensor.txt");
    let transcripts = directory.join("transcript.txt");
    std::fs::write(&pilot, complete_pilot()).map_err(|error| error.to_string())?;
    std::fs::write(&tensor, TENSOR).map_err(|error| error.to_string())?;
    std::fs::write(&transcripts, transcript()?).map_err(|error| error.to_string())?;
    Ok(Artifacts {
        pilot,
        tensor,
        transcript: transcripts,
        output,
    })
}

fn host(name: &str) -> TestResult<PilotHost> {
    Ok(PilotHost::new(artifacts(name)?))
}

fn session() -> TestResult<quiescence::Session> {
    let manifest = study::manifest().map_err(|error| format!("{error:?}"))?;
    study::quiescence_session(&manifest).map_err(|error| format!("{error:?}"))
}

fn run_step(host: &mut PilotHost, state: quiescence::Session) -> (Attempt, quiescence::Session) {
    let attempt = neural_stream_memory_ir_shell::materialization::execute_next(host, &state);
    let next = attempt.state.clone();
    (attempt, next)
}

mod host;
mod invariants;
