//! Model-free source disjointness certificate; never imports the model.

#[derive(clap::Parser)]
#[command(name = "summary-zoom-source-certificate")]
struct Cli {
    /// Report the exact build-time descriptor without opening campaign custody.
    #[arg(long, exclusive = true)]
    source_identity: bool,
    /// The already-existing canonical, owner-private campaign parent.
    #[arg(long)]
    campaign_parent: Option<std::path::PathBuf>,
    /// Inspect exact immutable committed source without creating a parent or claim.
    #[arg(long)]
    preflight: bool,
    /// Create the exact private certificate once, after the sole clock claim.
    #[arg(long)]
    issue: bool,
    /// Freshly authenticate the certificate and all four committed cohorts.
    #[arg(long)]
    verify: bool,
}

fn source_digest(args: &Cli) -> Result<String, Box<dyn std::error::Error>> {
    if args.preflight {
        if args.issue || args.verify || args.campaign_parent.is_some() {
            return Err("preflight cannot open campaign custody".into());
        }
        return neural_stream_memory_ir_shell::summary_zoom::synthetic::check_source_disjointness();
    }
    if args.issue == args.verify {
        return Err("select exactly one certificate operation".into());
    }
    let parent = args
        .campaign_parent
        .as_deref()
        .ok_or("campaign parent required")?;
    neural_stream_memory_ir_shell::summary_zoom::synthetic::source_certificate(parent, args.issue)
}

fn main() {
    let args = <Cli as clap::Parser>::parse();
    if args.source_identity {
        match neural_stream_memory_ir_shell::summary_zoom::synthetic::encode_source_descriptor(
            "summary-zoom-source-certificate",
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
    match source_digest(&args) {
        Ok(digest) => println!("source_certificate_blake3={digest}"),
        Err(_) => {
            eprintln!("SUMMARY_ZOOM_SOURCE_CERTIFICATE_INVALID");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::Parser;

    #[test]
    fn identity_rejects_combined_certificate_operations() {
        assert!(
            Cli::try_parse_from(["summary-zoom-source-certificate", "--source-identity",]).is_ok()
        );
        for operation in ["--preflight", "--issue", "--verify", "--campaign-parent"] {
            let args = if operation == "--campaign-parent" {
                vec![
                    "summary-zoom-source-certificate",
                    "--source-identity",
                    operation,
                    "parent",
                ]
            } else {
                vec![
                    "summary-zoom-source-certificate",
                    "--source-identity",
                    operation,
                ]
            };
            let parsed = Cli::try_parse_from(args);
            if operation == "--campaign-parent" {
                assert_eq!(
                    parsed.err().map(|error| error.kind()),
                    Some(clap::error::ErrorKind::ArgumentConflict)
                );
            } else {
                assert!(parsed.is_err());
            }
        }
        assert!(Cli::try_parse_from(["summary-zoom-source-certificate", "--preflight",]).is_ok());
    }

    // Preflight must reject issue as the sole conflicting custody operation.
    #[test]
    fn preflight_rejects_issue() {
        let result = super::source_digest(&Cli {
            source_identity: false,
            campaign_parent: None,
            preflight: true,
            issue: true,
            verify: false,
        });
        assert_eq!(
            result.unwrap_err().to_string(),
            "preflight cannot open campaign custody"
        );
    }

    // Preflight must reject verify as the sole conflicting custody operation.
    #[test]
    fn preflight_rejects_verify() {
        let result = super::source_digest(&Cli {
            source_identity: false,
            campaign_parent: None,
            preflight: true,
            issue: false,
            verify: true,
        });
        assert_eq!(
            result.unwrap_err().to_string(),
            "preflight cannot open campaign custody"
        );
    }

    // Preflight must reject a supplied parent even when no operation is selected.
    #[test]
    fn preflight_rejects_campaign_parent() {
        let result = super::source_digest(&Cli {
            source_identity: false,
            campaign_parent: Some(std::path::PathBuf::from("parent")),
            preflight: true,
            issue: false,
            verify: false,
        });
        assert_eq!(
            result.unwrap_err().to_string(),
            "preflight cannot open campaign custody"
        );
    }
}
