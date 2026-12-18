//! Emit or compare a native projection. Never dispatch a trainer or build.
#[derive(clap::Parser)]
struct Arguments {
    /// Compare this native evaluator record instead of printing the expression.
    #[arg(long)]
    compare: Option<std::path::PathBuf>,
    code: String,
    data: String,
    runtime: String,
    #[arg(num_args = 1..=64)]
    closure: Vec<String>,
}

fn main() -> Result<(), String> {
    let arguments = <Arguments as clap::Parser>::parse();
    let closure: Vec<&str> = arguments.closure.iter().map(String::as_str).collect();
    let lowered = neural_stream_memory_ir_shell::materialization::scalar::lowering::lower(
        neural_stream_memory_ir_shell::materialization::scalar::lowering::Sources {
            code: &arguments.code,
            data: &arguments.data,
            runtime: &arguments.runtime,
            closure: &closure,
        },
    )
    .map_err(|error| format!("projection rejected: {error:?}"))?;
    debug_assert!(!lowered.expression().is_empty());
    debug_assert!(
        lowered.expression().len()
            <= neural_stream_memory_ir_shell::materialization::scalar::lowering::RECORD_LIMIT_BYTES
    );
    if let Some(path) = arguments.compare {
        compare(&lowered, &path)?;
    } else {
        print!("{}", lowered.expression());
    }
    Ok(())
}

fn compare(
    lowered: &neural_stream_memory_ir_shell::materialization::scalar::lowering::Lowered,
    path: &std::path::Path,
) -> Result<(), String> {
    let input = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let mut bounded = std::io::Read::take(input, 65_537);
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut bounded, &mut bytes).map_err(|error| error.to_string())?;
    lowered
        .compare_evaluation(&bytes)
        .map_err(|error| format!("evaluation rejected: {error:?}"))?;
    debug_assert!(!bytes.is_empty());
    debug_assert!(
        bytes.len()
            <= neural_stream_memory_ir_shell::materialization::scalar::lowering::RECORD_LIMIT_BYTES
    );
    println!(
        "LOWERING_FIELDS_MATCH inputs_verified=false execution_authenticated=false promotion=false"
    );
    Ok(())
}
