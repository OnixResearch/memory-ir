//! Separate offline process: witness selection or seal opaque FINAL readbacks.
//! Witness and seal have no model import, inference, or final label preflight path.

use neural_stream_memory_ir_shell::summary_zoom::synthetic as zoom;

#[derive(clap::Subcommand)]
enum Operation {
    /// Witness complete development and selection without opening final cases.
    Witness(WitnessArgs),
    /// Authenticate and seal complete FINAL observations without opening labels.
    Seal(SealArgs),
}

impl Operation {
    fn kind(&self) -> zoom::EvaluatorAction {
        match self {
            Self::Witness(_) => zoom::EvaluatorAction::Witness,
            Self::Seal(_) => zoom::EvaluatorAction::Seal,
        }
    }
}

#[derive(clap::Args)]
struct WitnessArgs {
    #[arg(long)]
    development_root: std::path::PathBuf,
    #[arg(long)]
    selection_root: std::path::PathBuf,
    /// New private 0700 witness directory outside the checkout.
    #[arg(long)]
    witness_root: std::path::PathBuf,
    /// Abstract approved procedural role, never a historical agent name.
    #[arg(long)]
    reviewer_role: String,
    /// Record actual event identity; CLI cannot authenticate director designation.
    #[arg(long)]
    reviewer_identity: String,
}

#[derive(clap::Args)]
struct SealArgs {
    #[arg(long)]
    cohort: std::path::PathBuf,
    #[arg(long)]
    protocol: std::path::PathBuf,
    #[arg(long)]
    final_root: std::path::PathBuf,
    /// Exact owner-private scratch campaign parent containing supervisor receipts.
    #[arg(long)]
    supervisor_root: std::path::PathBuf,
    #[arg(long)]
    selection_witness: std::path::PathBuf,
    /// Fresh public evidence directory in a distinct checkout at the selected source OID.
    #[arg(long)]
    public_evidence_root: std::path::PathBuf,
}

#[derive(clap::Parser)]
#[command(
    name = "summary-zoom-final-evaluate",
    disable_help_flag = true,
    disable_version_flag = true
)]
struct IdentityCli {
    #[arg(long, required = true, action = clap::ArgAction::SetTrue)]
    source_identity: bool,
}

#[derive(clap::Parser)]
#[command(name = "summary-zoom-final-evaluate")]
struct Cli {
    #[command(subcommand)]
    operation: Operation,
}

fn main() {
    // This must remain the first action: even help and source identity need FD0.
    let release = zoom::ParentRelease::receive();
    finish(run(release));
}

fn run(release: Result<zoom::ParentRelease, String>) -> Result<String, String> {
    let release = release?;
    if release.is_source_identity() {
        let descriptor = <IdentityCli as clap::Parser>::try_parse()
            .map_err(|_| "offline evaluator descriptor invocation invalid".to_string())?;
        if !descriptor.source_identity {
            return Err("offline evaluator descriptor invocation invalid".to_string());
        }
        return zoom::encode_source_descriptor(
            "summary-zoom-final-evaluate",
            zoom::BuildSource {
                compile_dir: env!("CARGO_MANIFEST_DIR"),
                commit: option_env!("NS_ZOOM_SOURCE_COMMIT"),
                tree: option_env!("NS_ZOOM_SOURCE_TREE"),
            },
        )
        .map_err(str::to_string);
    }
    let cli = <Cli as clap::Parser>::try_parse()
        .map_err(|_| "offline evaluator invocation invalid".to_string())?;
    let commit = option_env!("NS_ZOOM_SOURCE_COMMIT").ok_or("offline compile H unavailable")?;
    let tree = option_env!("NS_ZOOM_SOURCE_TREE").ok_or("offline compile tree unavailable")?;
    let approved = zoom::launch(
        release,
        cli.operation.kind(),
        zoom::Revision { commit, tree },
    )?;
    dispatch(approved, cli.operation)
}

fn dispatch(approved: zoom::ApprovedOperation, operation: Operation) -> Result<String, String> {
    match (approved.operation(), operation) {
        (zoom::EvaluatorAction::Witness, Operation::Witness(input)) => input.execute(),
        (zoom::EvaluatorAction::Seal, Operation::Seal(input)) => input.execute(),
        _ => Err("offline evaluator operation differs from FD image receipt".to_string()),
    }
}

impl WitnessArgs {
    fn execute(&self) -> Result<String, String> {
        zoom::prepare_final_witness(
            &self.development_root,
            &self.selection_root,
            &self.witness_root,
            zoom::Reviewer {
                role: &self.reviewer_role,
                identity: &self.reviewer_identity,
            },
            &zoom::wall_unix_ns,
        )
        .map(|path| format!("witness={}", path.display()))
    }
}

impl SealArgs {
    fn execute(&self) -> Result<String, String> {
        zoom::seal_final(
            zoom::FinalPaths {
                cohort: &self.cohort,
                protocol: &self.protocol,
                final_root: &self.final_root,
                supervisor_root: &self.supervisor_root,
                witness: &self.selection_witness,
                public_evidence_root: &self.public_evidence_root,
            },
            &zoom::wall_unix_ns,
        )
        .map(|path| format!("public_handoff={}", path.display()))
    }
}

fn finish(result: Result<String, String>) {
    match result {
        Ok(observation) => println!("{observation}"),
        Err(reason) => {
            eprintln!("SUMMARY_ZOOM_EVIDENCE_INVALID: {reason}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn descriptor_parser_requires_only_one_identity_flag_without_help_or_operation() {
        <super::IdentityCli as clap::Parser>::try_parse_from([
            "summary-zoom-final-evaluate",
            "--source-identity",
        ])
        .expect("exact descriptor request");
        for args in [
            vec!["summary-zoom-final-evaluate"],
            vec!["summary-zoom-final-evaluate", "witness"],
            vec!["summary-zoom-final-evaluate", "seal"],
            vec!["summary-zoom-final-evaluate", "--help"],
            vec!["summary-zoom-final-evaluate", "--version"],
            vec![
                "summary-zoom-final-evaluate",
                "--source-identity",
                "--source-identity",
            ],
            vec!["summary-zoom-final-evaluate", "--source-identity", "seal"],
            vec!["summary-zoom-final-evaluate", "--source-identity", "--help"],
            vec![
                "summary-zoom-final-evaluate",
                "witness",
                "--source-identity",
            ],
        ] {
            assert!(<super::IdentityCli as clap::Parser>::try_parse_from(args).is_err());
        }
    }

    #[test]
    fn malformed_offline_requests_cannot_ask_clap_for_successful_help_or_evaluation() {
        for args in [
            vec!["summary-zoom-final-evaluate", "--help"],
            vec!["summary-zoom-final-evaluate", "--version"],
            vec!["summary-zoom-final-evaluate", "--source-identity"],
            vec!["summary-zoom-final-evaluate", "evaluate"],
        ] {
            assert!(<super::Cli as clap::Parser>::try_parse_from(args).is_err());
        }
        let witness = [
            "summary-zoom-final-evaluate",
            "witness",
            "--development-root",
            "/nonexistent/development",
            "--selection-root",
            "/nonexistent/selection",
            "--witness-root",
            "/nonexistent/witness",
        ];
        assert!(<super::Cli as clap::Parser>::try_parse_from(witness).is_err());
        let seal = [
            "summary-zoom-final-evaluate",
            "seal",
            "--cohort",
            "/nonexistent/cohort",
            "--protocol",
            "/nonexistent/protocol",
            "--final-root",
            "/nonexistent/final",
            "--selection-witness",
            "/nonexistent/witness",
            "--public-evidence-root",
            "/nonexistent/evidence",
        ];
        assert!(<super::Cli as clap::Parser>::try_parse_from(seal).is_err());
    }

    // The subcommand action must match the operation whose arguments are executed.
    #[test]
    fn operation_kind_matches_witness_and_seal_subcommands() {
        let witness = super::Operation::Witness(super::WitnessArgs {
            development_root: std::path::PathBuf::new(),
            selection_root: std::path::PathBuf::new(),
            witness_root: std::path::PathBuf::new(),
            reviewer_role: String::new(),
            reviewer_identity: String::new(),
        });
        assert_eq!(witness.kind(), super::zoom::EvaluatorAction::Witness);

        let seal = super::Operation::Seal(super::SealArgs {
            cohort: std::path::PathBuf::new(),
            protocol: std::path::PathBuf::new(),
            final_root: std::path::PathBuf::new(),
            supervisor_root: std::path::PathBuf::new(),
            selection_witness: std::path::PathBuf::new(),
            public_evidence_root: std::path::PathBuf::new(),
        });
        assert_eq!(seal.kind(), super::zoom::EvaluatorAction::Seal);
    }
}
