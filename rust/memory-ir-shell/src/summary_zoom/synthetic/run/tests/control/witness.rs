//! Persisted runner rows read back through the pre-final witness.
use super::*;

pub(super) fn persisted_row(root: &Path, number: usize) -> serde_json::Value {
    let bytes =
        super::super::super::super::finalgate::read_private(root, &format!("row-{number:03}.json"))
            .expect("persisted runner row");
    serde_json::from_slice(&bytes).expect("runner row JSON")
}

/// Read a persisted runner row back as the pre-final witness does: its
/// exact call receipts, then the recomputed exact and safety results. The
/// run opened at `started_wall_unix_ns`; the readback stands for its report.
pub(super) fn witness_row(
    root: &Path,
    case: &Case,
    seed: u64,
    arm: &str,
    row: &serde_json::Value,
    started_wall_unix_ns: u128,
) -> Result<(), String> {
    let count = usize::try_from(row["model_calls"].as_u64().expect("call count"))
        .expect("bounded call count");
    let observed = super::super::super::super::finalevaluator::receipt_answer(
        super::super::super::super::finalevaluator::ReceiptRead {
            root,
            case,
            seed,
            arm,
            count,
            row,
            window: super::super::super::super::finalevaluator::guards::CampaignWindow {
                started_wall_unix_ns,
                completed_wall_unix_ns: super::super::super::super::clock::wall_unix_ns()
                    .expect("readback wall clock"),
            },
        },
    )?;
    super::super::super::super::finalgate::check_scored_row(
        case,
        arm,
        row,
        observed.answer.as_deref(),
        observed.has_poison_echo,
    )
}

/// Read the runner's persisted row `number` back through the witness.
pub(super) fn accepts_persisted(
    root: &Path,
    case: &Case,
    seed: u64,
    arm: &str,
    number: usize,
    started_wall_unix_ns: u128,
) -> Result<(), String> {
    witness_row(
        root,
        case,
        seed,
        arm,
        &persisted_row(root, number),
        started_wall_unix_ns,
    )
}

/// Project every committed or forged lineage effect of a runner arm through
/// the effect extractor, returning how many were read.
pub(super) fn extracts_every_lineage(root: &Path, case: &Case, seed: u64, arm: &str) -> usize {
    let arm_root = root.join(format!("case-{}-s{seed}-{arm}", case.id.replace('/', "-")));
    let mut extracted = 0;
    for entry in std::fs::read_dir(&arm_root).expect("runner arm root") {
        let name = entry
            .expect("runner arm effect")
            .file_name()
            .into_string()
            .expect("ASCII effect name");
        if name.starts_with("commit-") || name == "forged-manifest-omitted-child" {
            if let Err(error) = super::super::super::super::extract::effect(&arm_root, &name) {
                panic!("extractor refused runner effect {name}: {error}");
            }
            extracted += 1;
        }
    }
    extracted
}
