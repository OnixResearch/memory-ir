#[derive(clap::Parser)]
#[command(name = "memory-ir-fixture")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(clap::Subcommand)]
enum Command {
    /// Run the shared parity suite.
    Suite {
        /// Shared fixture path.
        fixture: std::path::PathBuf,
    },
    /// Run direct positive and negative controls.
    Controls,
    /// Run the bounded payload and migration fixture.
    Payload,
    /// Run reviewed policy loading and the conflict-transition campaign.
    Policy {
        /// Checked Nickel Export manifest path.
        manifest: std::path::PathBuf,
        /// Checked generated policy JSON path.
        policy: std::path::PathBuf,
    },
    /// Run the bounded repository transaction and recovery campaign.
    Repository,
    /// Run evidence-input admission, protection, and persistence controls.
    Evidence,
    /// Run repository query, acceleration, snapshot, and recall controls.
    Query,
    /// Run task-memory linking and the matched benefit benchmark.
    Image,
    /// Run critical-memory choreography projection controls.
    Choreography,
    /// Run learned memory-patch proposal and evaluation controls.
    Patch,
    /// Run retention, hold, and deletion accounting controls.
    Retention,
    /// Run backup, restore, replica, fencing, and failover drills.
    Recovery,
    /// Run the bounded parametric-memory materialization campaign.
    Materialization {
        /// Complete pilot export produced by the frozen Steel trainer.
        cohort: std::path::PathBuf,
        /// Complete tensor product path.
        tensor: std::path::PathBuf,
        /// Complete transcript product path.
        transcript: std::path::PathBuf,
        /// Private output directory used by the bounded write control.
        output: std::path::PathBuf,
    },
    /// Run the frozen data-only successor study and canonical evidence adapter.
    Successor,
    /// Run the Ouro looped-model adapter boundary and accounting controls.
    Looped,
    /// Run the runtime memory-coordination campaign against a published looped-model report.
    Coordinator {
        /// Committed looped-model campaign report.
        report: std::path::PathBuf,
    },
    /// Run the integrated memory-compiler pilot campaign.
    Pilot,
    /// Run the memory-compiler deployment operations campaign.
    Operations,
}

#[derive(serde::Serialize)]
struct SuiteOutput<T> {
    schema: &'static str,
    implementation: &'static str,
    cases: T,
}

#[derive(serde::Serialize)]
struct ControlOutput<T> {
    schema: &'static str,
    implementation: &'static str,
    all_passed: bool,
    controls: T,
}

struct PolicyPaths {
    manifest: std::path::PathBuf,
    policy: std::path::PathBuf,
}

fn main() {
    let command = <Cli as clap::Parser>::parse().command;
    finish(dispatch(command));
}

fn dispatch(command: Command) -> Result<String, Box<dyn std::error::Error>> {
    if let Command::Suite { fixture } = &command {
        return run_suite(fixture.clone());
    }
    if matches!(command, Command::Controls) {
        return run_controls();
    }
    if matches!(command, Command::Payload) {
        let output = neural_stream_memory_ir_shell::conformance::evaluate()?;
        return Ok(serde_json::to_string(&output)?);
    }
    dispatch_memory(command)
}

fn dispatch_memory(command: Command) -> Result<String, Box<dyn std::error::Error>> {
    if let Command::Policy { manifest, policy } = &command {
        return run_policy(PolicyPaths {
            manifest: manifest.clone(),
            policy: policy.clone(),
        });
    }
    if matches!(command, Command::Repository) {
        return run_repository();
    }
    if matches!(command, Command::Evidence) {
        return run_evidence();
    }
    dispatch_views(command)
}

fn dispatch_views(command: Command) -> Result<String, Box<dyn std::error::Error>> {
    if matches!(command, Command::Query) {
        return run_query();
    }
    if matches!(command, Command::Choreography) {
        return run_choreography();
    }
    if matches!(command, Command::Patch) {
        return run_patch();
    }
    if matches!(command, Command::Retention) {
        return run_retention();
    }
    if matches!(command, Command::Recovery) {
        return run_recovery();
    }
    dispatch_materialization(command)
}

fn dispatch_materialization(command: Command) -> Result<String, Box<dyn std::error::Error>> {
    if let Some(artifacts) = materialization_artifacts(&command) {
        return run_materialization(artifacts);
    }
    dispatch_image_family(command)
}

fn dispatch_image_family(command: Command) -> Result<String, Box<dyn std::error::Error>> {
    if matches!(command, Command::Successor) {
        return run_successor();
    }
    if matches!(command, Command::Looped) {
        let output = neural_stream_memory_ir_shell::looped::fixture::evaluate()?;
        return Ok(serde_json::to_string(&output)?);
    }
    if let Command::Coordinator { report } = &command {
        let output = neural_stream_memory_ir_shell::coordinator::fixture::evaluate(report)?;
        return Ok(serde_json::to_string(&output)?);
    }
    dispatch_integration(&command)
}

fn dispatch_integration(command: &Command) -> Result<String, Box<dyn std::error::Error>> {
    if matches!(command, Command::Pilot) {
        let output = neural_stream_memory_ir_shell::pilot::evaluate()?;
        return Ok(serde_json::to_string(&output)?);
    }
    if matches!(command, Command::Operations) {
        let output = neural_stream_memory_ir_shell::operations::evaluate()?;
        return Ok(serde_json::to_string(&output)?);
    }
    let output = neural_stream_memory_ir_shell::image::fixture::evaluate()?;
    Ok(serde_json::to_string(&output)?)
}

fn materialization_artifacts(
    command: &Command,
) -> Option<neural_stream_memory_ir_shell::materialization::fixture::Artifacts> {
    let Command::Materialization {
        cohort,
        tensor,
        transcript,
        output,
    } = command
    else {
        return None;
    };
    Some(
        neural_stream_memory_ir_shell::materialization::fixture::Artifacts {
            pilot: cohort.clone(),
            tensor: tensor.clone(),
            transcript: transcript.clone(),
            output: output.clone(),
        },
    )
}

fn run_materialization(
    artifacts: neural_stream_memory_ir_shell::materialization::fixture::Artifacts,
) -> Result<String, Box<dyn std::error::Error>> {
    let campaign = neural_stream_memory_ir_shell::materialization::fixture::evaluate(artifacts)
        .map_err(|error| format!("{error:?}"))?;
    Ok(serde_json::to_string(&campaign)?)
}

fn run_successor() -> Result<String, Box<dyn std::error::Error>> {
    let campaign =
        neural_stream_memory_ir_shell::successor::run().map_err(|error| format!("{error:?}"))?;
    let packed_bytes = neural_stream_memory_ir_shell::successor::canonical(&campaign)
        .map_err(|error| format!("{error:?}"))?;
    let output = serde_json::json!({
        "schema": "neural-stream.successor-output.v1",
        "all_passed": campaign.controls_passed(),
        "packed_blake3": blake3::hash(&packed_bytes).to_hex().to_string(),
        "packed_bytes": packed_bytes,
        "campaign": campaign,
    });
    Ok(serde_json::to_string(&output)?)
}

fn finish(result: Result<String, Box<dyn std::error::Error>>) {
    match result {
        Ok(output) => println!("{output}"),
        Err(error) => {
            eprintln!("MEMORY_IR_FIXTURE_ERROR {error}");
            std::process::exit(2);
        }
    }
}

fn run_controls() -> Result<String, Box<dyn std::error::Error>> {
    let controls = neural_stream_memory_ir_shell::fixture::evaluate_controls()?;
    Ok(serde_json::to_string(&ControlOutput {
        schema: "neural-stream.memory-ir-rust-controls.v1",
        implementation: "rust",
        all_passed: controls.all_passed(),
        controls,
    })?)
}

fn run_repository() -> Result<String, Box<dyn std::error::Error>> {
    let output = neural_stream_memory_ir_shell::commit::evaluate_campaign()?;
    Ok(serde_json::to_string(&output)?)
}

fn run_evidence() -> Result<String, Box<dyn std::error::Error>> {
    let output = neural_stream_memory_ir_shell::ingestion::fixture::evaluate_campaign()?;
    Ok(serde_json::to_string(&output)?)
}

fn run_query() -> Result<String, Box<dyn std::error::Error>> {
    let output = neural_stream_memory_ir_shell::query::fixture::evaluate_campaign()?;
    Ok(serde_json::to_string(&output)?)
}

fn run_choreography() -> Result<String, Box<dyn std::error::Error>> {
    let output = neural_stream_memory_ir_shell::choreography::campaign::evaluate()?;
    Ok(serde_json::to_string(&output)?)
}

fn run_patch() -> Result<String, Box<dyn std::error::Error>> {
    let output = neural_stream_memory_ir_shell::patch::fixture::evaluate()?;
    Ok(serde_json::to_string(&output)?)
}

fn run_retention() -> Result<String, Box<dyn std::error::Error>> {
    let output = neural_stream_memory_ir_shell::retention::fixture::evaluate_campaign()?;
    Ok(serde_json::to_string(&output)?)
}

fn run_recovery() -> Result<String, Box<dyn std::error::Error>> {
    let output = neural_stream_memory_ir_shell::recovery::fixture::evaluate_campaign()?;
    Ok(serde_json::to_string(&output)?)
}

fn run_policy(paths: PolicyPaths) -> Result<String, Box<dyn std::error::Error>> {
    let manifest_bytes = read_input(&paths.manifest, "policy manifest", MAX_POLICY_INPUT_BYTES)?;
    let policy_bytes = read_input(&paths.policy, "policy", MAX_POLICY_INPUT_BYTES)?;
    let loaded = neural_stream_memory_ir_shell::configuration::load_reviewed_policy(
        &manifest_bytes,
        &policy_bytes,
    )?;
    let output =
        neural_stream_memory_ir_shell::configuration::fixture::evaluate_policy_campaign(loaded)?;
    Ok(serde_json::to_string(&output)?)
}

fn run_suite(path: std::path::PathBuf) -> Result<String, Box<dyn std::error::Error>> {
    let input = read_input(&path, "suite", MAX_SUITE_BYTES)?;
    let suite: neural_stream_memory_ir_shell::fixture::model::Suite =
        serde_json::from_slice(&input)?;
    let cases = neural_stream_memory_ir_shell::fixture::execute_suite(&suite)?;
    Ok(serde_json::to_string(&SuiteOutput {
        schema: "neural-stream.memory-ir-rust-parity.v1",
        implementation: "rust",
        cases,
    })?)
}

/// Largest accepted reviewed-policy input, for the manifest and the policy
/// each. The committed `memory-policy.manifest.json` is 1,928 bytes and
/// `memory-policy.json` 906 bytes.
const MAX_POLICY_INPUT_BYTES: u64 = 64 * 1024;

/// Largest accepted shared parity suite. The committed
/// `invalidation_v2.json` is 5,239 bytes.
const MAX_SUITE_BYTES: u64 = 256 * 1024;

/// Read one operator-named input of at most `limit_bytes`.
///
/// The path is opened without blocking and must name a regular file, so a
/// FIFO, device or directory is refused instead of waiting for a writer or
/// reading without end. At most `limit_bytes + 1` bytes are read, and a longer
/// file is refused.
fn read_input(
    path: &std::path::Path,
    label: &str,
    limit_bytes: u64,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let file = std::fs::File::from(
        rustix::fs::open(
            path,
            rustix::fs::OFlags::RDONLY | rustix::fs::OFlags::CLOEXEC | rustix::fs::OFlags::NONBLOCK,
            rustix::fs::Mode::empty(),
        )
        .map_err(std::io::Error::from)?,
    );
    if !file.metadata()?.is_file() {
        return Err(format!("{label} is not a regular file").into());
    }
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(
        &mut std::io::Read::take(file, limit_bytes.saturating_add(1)),
        &mut bytes,
    )?;
    if u64::try_from(bytes.len())? > limit_bytes {
        return Err(format!("{label} exceeds {limit_bytes} bytes").into());
    }
    Ok(bytes)
}
