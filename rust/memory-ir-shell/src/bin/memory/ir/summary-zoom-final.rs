//! Final-only model runner: never opens the independent final oracle or score.

#[derive(clap::Parser)]
#[command(name = "summary-zoom-final")]
struct Cli {
    /// Report the exact build-time descriptor without opening campaign custody.
    #[arg(long, exclusive = true)]
    source_identity: bool,
    /// Exact committed public cohort path.
    #[arg(long, required_unless_present = "source_identity")]
    cohort: Option<std::path::PathBuf>,
    /// Exact committed v1.2 preregistration path.
    #[arg(long, required_unless_present = "source_identity")]
    protocol: Option<std::path::PathBuf>,
    /// Canonical one-shot parent maintained by the external campaign supervisor.
    #[arg(long, required_unless_present = "source_identity")]
    campaign_parent: Option<std::path::PathBuf>,
    /// Supervisor-created 0700 <campaign_parent>/partition-final directory.
    #[arg(long, required_unless_present = "source_identity")]
    private_root: Option<std::path::PathBuf>,
    /// Same verified 0700 private model store used by DEV and selection.
    #[arg(long, required_unless_present = "source_identity")]
    model_store: Option<std::path::PathBuf>,
    /// Absolute reviewed pinned Python executable.
    #[arg(long, required_unless_present = "source_identity")]
    python: Option<std::path::PathBuf>,
    /// Absolute reviewed pinned sidecar source.
    #[arg(long, required_unless_present = "source_identity")]
    sidecar: Option<std::path::PathBuf>,
    /// Exact <campaign_parent>/selection-witness/selection-witness.json.
    #[arg(long, required_unless_present = "source_identity")]
    selection_witness: Option<std::path::PathBuf>,
}

fn main() {
    let args = <Cli as clap::Parser>::parse();
    if args.source_identity {
        match neural_stream_memory_ir_shell::summary_zoom::synthetic::encode_source_descriptor(
            "summary-zoom-final",
            neural_stream_memory_ir_shell::summary_zoom::synthetic::BuildSource {
                compile_dir: env!("CARGO_MANIFEST_DIR"),
                commit: option_env!("NS_ZOOM_SOURCE_COMMIT"),
                tree: option_env!("NS_ZOOM_SOURCE_TREE"),
            },
        ) {
            Ok(json) => println!("{json}"),
            Err(reason) => {
                eprintln!("SUMMARY_ZOOM_SOURCE_IDENTITY_INVALID: {reason}");
                std::process::exit(2);
            }
        }
        return;
    }
    finish(run(args));
}

fn run(
    args: Cli,
) -> Result<neural_stream_memory_ir_shell::summary_zoom::synthetic::Report, String> {
    neural_stream_memory_ir_shell::summary_zoom::synthetic::execute_partition(options(args)?)
}

fn options(
    args: Cli,
) -> Result<neural_stream_memory_ir_shell::summary_zoom::synthetic::Options, String> {
    Ok(
        neural_stream_memory_ir_shell::summary_zoom::synthetic::Options {
            cohort: args.cohort.ok_or("cohort required")?,
            protocol: args.protocol.ok_or("protocol required")?,
            campaign_parent: args.campaign_parent.ok_or("campaign parent required")?,
            private_root: args.private_root.ok_or("private root required")?,
            model_store: args.model_store.ok_or("model store required")?,
            python: args.python.ok_or("python required")?,
            sidecar: args.sidecar.ok_or("sidecar required")?,
            partition: neural_stream_memory_ir_shell::summary_zoom::synthetic::Partition::Final,
            final_witness: Some(args.selection_witness.ok_or("selection witness required")?),
            development_root: None,
        },
    )
}

fn finish(result: Result<neural_stream_memory_ir_shell::summary_zoom::synthetic::Report, String>) {
    match result {
        Ok(report) => report_observation(report),
        Err(error) => {
            eprintln!("SUMMARY_ZOOM_EVIDENCE_INVALID: {error}");
            std::process::exit(2);
        }
    }
}

fn report_observation(report: neural_stream_memory_ir_shell::summary_zoom::synthetic::Report) {
    if report.observed_rows == 108 && !report.evidence_invalid {
        println!(
            "complete final observations={} labels=SEALED independent_evaluator_required=true",
            report.observed_rows
        );
    } else {
        eprintln!(
            "SUMMARY_ZOOM_EVIDENCE_INVALID: incomplete final observations; labels remain sealed"
        );
        std::process::exit(2);
    }
}

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::Parser;

    #[test]
    fn identity_cannot_be_combined_with_final_model_inputs() {
        assert!(Cli::try_parse_from(["summary-zoom-final", "--source-identity"]).is_ok());
        assert!(
            Cli::try_parse_from([
                "summary-zoom-final",
                "--source-identity",
                "--selection-witness",
                "witness.json",
            ])
            .is_err()
        );
        assert!(Cli::try_parse_from(["summary-zoom-final", "--cohort", "cohort.json",]).is_err());
        assert!(
            Cli::try_parse_from([
                "summary-zoom-final",
                "--cohort",
                "cohort.json",
                "--protocol",
                "protocol.json",
                "--campaign-parent",
                "parent",
                "--private-root",
                "private",
                "--model-store",
                "store",
                "--python",
                "python",
                "--sidecar",
                "sidecar.py",
                "--selection-witness",
                "witness.json",
            ])
            .is_ok()
        );
    }
}
