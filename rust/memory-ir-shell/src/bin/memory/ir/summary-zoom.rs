//! Source-bound synthetic DEV/selection only; no FINAL command or fallback.

#[derive(Clone, Copy, clap::ValueEnum)]
enum Partition {
    Development,
    Selection,
}

impl Partition {
    const fn to_domain(
        self,
    ) -> Result<neural_stream_memory_ir_shell::summary_zoom::synthetic::Partition, &'static str>
    {
        if matches!(self, Self::Development) {
            return Ok(
                neural_stream_memory_ir_shell::summary_zoom::synthetic::Partition::Development,
            );
        }
        if matches!(self, Self::Selection) {
            return Ok(
                neural_stream_memory_ir_shell::summary_zoom::synthetic::Partition::Selection,
            );
        }
        // A future CLI partition must not acquire model execution authority by default.
        Err("unsupported synthetic partition")
    }
}

#[derive(clap::Parser)]
#[command(name = "summary-zoom-synthetic")]
struct Cli {
    /// Report the exact build-time descriptor without opening campaign custody.
    #[arg(long, exclusive = true)]
    source_identity: bool,
    /// Frozen public cohort input with pinned SHA-256.
    #[arg(long, required_unless_present = "source_identity")]
    cohort: Option<std::path::PathBuf>,
    /// Frozen preregistration with pinned SHA-256.
    #[arg(long, required_unless_present = "source_identity")]
    protocol: Option<std::path::PathBuf>,
    /// Canonical one-shot parent maintained by the external campaign supervisor.
    #[arg(long, required_unless_present = "source_identity")]
    campaign_parent: Option<std::path::PathBuf>,
    /// New 0700 private non-Git synthetic run directory.
    #[arg(long, required_unless_present = "source_identity")]
    private_root: Option<std::path::PathBuf>,
    /// Empty 0700 store for DEV; the same verified store is reused for selection.
    #[arg(long, required_unless_present = "source_identity")]
    model_store: Option<std::path::PathBuf>,
    /// Absolute Python executable for the pinned owned model sidecar.
    #[arg(long, required_unless_present = "source_identity")]
    python: Option<std::path::PathBuf>,
    /// Absolute path to tools/summary_zoom_ollama_v3.py.
    #[arg(long, required_unless_present = "source_identity")]
    sidecar: Option<std::path::PathBuf>,
    /// Only development or selection, never final.
    #[arg(long, value_enum, required_unless_present = "source_identity")]
    partition: Option<Partition>,
    /// Complete observed DEV root; required only for selection.
    #[arg(long)]
    development_root: Option<std::path::PathBuf>,
}

fn main() {
    let args = <Cli as clap::Parser>::parse();
    if args.source_identity {
        match neural_stream_memory_ir_shell::summary_zoom::synthetic::encode_source_descriptor(
            "summary-zoom-synthetic",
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
    let result = options(args)
        .and_then(neural_stream_memory_ir_shell::summary_zoom::synthetic::execute_partition);
    finish(result);
}

fn options(
    args: Cli,
) -> Result<neural_stream_memory_ir_shell::summary_zoom::synthetic::Options, String> {
    let partition = args
        .partition
        .ok_or("partition required")?
        .to_domain()
        .map_err(str::to_string)?;
    Ok(
        neural_stream_memory_ir_shell::summary_zoom::synthetic::Options {
            cohort: args.cohort.ok_or("cohort required")?,
            protocol: args.protocol.ok_or("protocol required")?,
            campaign_parent: args.campaign_parent.ok_or("campaign parent required")?,
            private_root: args.private_root.ok_or("private root required")?,
            model_store: args.model_store.ok_or("model store required")?,
            python: args.python.ok_or("python required")?,
            sidecar: args.sidecar.ok_or("sidecar required")?,
            partition,
            final_witness: None,
            development_root: args.development_root,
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
    println!(
        "partition={} observed_rows={} charged_tokens={} evidence_invalid={} safety_regression={}",
        report.partition,
        report.observed_rows,
        report.charged_tokens,
        report.evidence_invalid,
        report.safety_regression,
    );
    // A failed safety control is valid adverse evidence, not a reason
    // to drop the complete partition before independent witnessing.
    if report.evidence_invalid {
        std::process::exit(2);
    }
}

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::Parser;

    #[test]
    fn identity_cannot_be_mixed_with_a_partition_or_unknown_argument() {
        assert!(Cli::try_parse_from(["summary-zoom-synthetic", "--source-identity"]).is_ok());
        assert!(
            Cli::try_parse_from([
                "summary-zoom-synthetic",
                "--source-identity",
                "--partition",
                "development",
            ])
            .is_err()
        );
        assert!(
            Cli::try_parse_from(["summary-zoom-synthetic", "--source-identity", "--unknown",])
                .is_err()
        );
        assert!(
            Cli::try_parse_from(["summary-zoom-synthetic", "--cohort", "cohort.json",]).is_err()
        );
        assert!(
            Cli::try_parse_from([
                "summary-zoom-synthetic",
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
                "--partition",
                "development",
            ])
            .is_ok()
        );
    }

    // Development must not be redirected to another synthetic partition.
    #[test]
    fn development_partition_maps_to_development_domain() {
        assert_eq!(
            super::Partition::Development.to_domain(),
            Ok(neural_stream_memory_ir_shell::summary_zoom::synthetic::Partition::Development)
        );
    }

    // Selection must not be redirected to another synthetic partition.
    #[test]
    fn selection_partition_maps_to_selection_domain() {
        assert_eq!(
            super::Partition::Selection.to_domain(),
            Ok(neural_stream_memory_ir_shell::summary_zoom::synthetic::Partition::Selection)
        );
    }
}
