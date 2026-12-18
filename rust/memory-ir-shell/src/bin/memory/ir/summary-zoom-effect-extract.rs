//! Offline, owner-private raw candidate lineage inspection. No inference or scoring.

#[derive(clap::Parser)]
#[command(name = "summary-zoom-effect-extract")]
struct Cli {
    /// Report the exact build-time descriptor without opening campaign custody.
    #[arg(long, exclusive = true)]
    source_identity: bool,
    /// Canonical private per-arm root.
    #[arg(required_unless_present = "source_identity")]
    root: Option<std::path::PathBuf>,
    /// Immutable effect filename, or forged-payload-omitted-child.
    #[arg(required_unless_present = "source_identity")]
    effect: Option<String>,
}

fn main() {
    let args = <Cli as clap::Parser>::parse();
    if args.source_identity {
        match neural_stream_memory_ir_shell::summary_zoom::synthetic::encode_source_descriptor(
            "summary-zoom-effect-extract",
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
    let result = dispatch(args);
    match result {
        Ok(json) => println!("{json}"),
        Err(reason) => {
            eprintln!("SUMMARY_ZOOM_EVIDENCE_INVALID: {reason}");
            std::process::exit(2);
        }
    }
}

fn dispatch(args: Cli) -> Result<String, String> {
    let root = args.root.ok_or("effect root required")?;
    let effect = args.effect.ok_or("effect name required")?;
    if effect == "forged-payload-omitted-child" {
        let facts = neural_stream_memory_ir_shell::summary_zoom::synthetic::omitted_payload(&root)?;
        serde_json::to_string(&facts).map_err(|_| "fact encoding unavailable".into())
    } else {
        let facts = neural_stream_memory_ir_shell::summary_zoom::synthetic::effect(&root, &effect)?;
        serde_json::to_string(&facts).map_err(|_| "fact encoding unavailable".into())
    }
}

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::Parser;

    #[test]
    fn identity_rejects_private_effect_paths_and_missing_operation_inputs() {
        assert!(Cli::try_parse_from(["summary-zoom-effect-extract", "--source-identity"]).is_ok());
        assert!(
            Cli::try_parse_from([
                "summary-zoom-effect-extract",
                "--source-identity",
                "private-root",
                "effect.json",
            ])
            .is_err()
        );
        assert!(Cli::try_parse_from(["summary-zoom-effect-extract", "private-root",]).is_err());
        assert!(
            Cli::try_parse_from(["summary-zoom-effect-extract", "private-root", "effect.json",])
                .is_ok()
        );
    }
}
