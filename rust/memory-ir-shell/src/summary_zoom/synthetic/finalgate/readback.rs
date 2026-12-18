use super::*;

/// Unknown report fields (including every FINAL row and outcome) are discarded.
#[derive(serde::Deserialize)]
struct PartitionHeader {
    partition: String,
}

pub(crate) fn report(
    root: &std::path::Path,
    partition: super::super::cases::Partition,
    clock: &impl Fn() -> Result<u128, String>,
) -> Result<(PartitionReport, String, u128), String> {
    let expected = prefinal_partition_name(partition).map_err(str::to_string)?;
    let opening = super::preparation::checked_open_campaign(root, expected)?;
    let bytes = read_private(root, "partition-summary.json")?;
    let header: PartitionHeader =
        serde_json::from_slice(&bytes).map_err(|_| "private partition header malformed")?;
    if header.partition != opening.partition {
        return Err("partition name differs from preregistration".to_string());
    }
    let report: PartitionReport =
        serde_json::from_slice(&bytes).map_err(|_| "private partition summary malformed")?;
    if opening.source_commit != report.source_commit
        || opening.observed_wall_unix_ns > report.started_wall_unix_ns
    {
        return Err("campaign opening source or chronology changed".to_string());
    }
    validate_report_roster(&report, expected)?;
    let checkout = verify_model_store(&report, clock()?)?;
    let inputs = checkout.join("research/current/epoch_bound_summary_zoom_prospective_d");
    let cases = super::super::cases::load(
        &inputs.join("COHORT.json"),
        &inputs.join("PREREGISTRATION_V2.md"),
        partition,
    )
    .map_err(|_| "witness frozen inputs unavailable")?;
    let wall_ns = scan_partition_rows(root, &report, &cases)?;
    Ok((report, sha256(&bytes), wall_ns))
}

fn validate_report_roster(report: &PartitionReport, expected: &str) -> Result<(), String> {
    if report.partition != expected {
        return Err("partition name differs from preregistration".to_string());
    }
    if report.observed_rows != PARTITION_ROWS || report.rows.len() != PARTITION_ROWS {
        return Err("incomplete preregistered partition".to_string());
    }
    if report.evidence_invalid {
        return Err("incomplete or invalid preregistered partition".to_string());
    }
    Ok(())
}

const fn prefinal_partition_name(
    partition: super::super::cases::Partition,
) -> Result<&'static str, &'static str> {
    if matches!(partition, super::super::cases::Partition::Development) {
        Ok("development")
    } else if matches!(partition, super::super::cases::Partition::Selection) {
        Ok("selection")
    } else {
        Err("final cannot be a pre-final witness")
    }
}

fn verify_model_store(
    report: &PartitionReport,
    observed_wall_unix_ns: u128,
) -> Result<std::path::PathBuf, String> {
    let model_store = report
        .model_store
        .canonicalize()
        .map_err(|_| "partition model store unavailable")?;
    validate_store_metadata(report, &model_store)?;
    validate_partition_time(report, observed_wall_unix_ns)?;
    let checkout = checkout_root()?;
    if model_store.starts_with(&checkout) {
        return Err("partition model store inside checkout".to_string());
    }
    Ok(checkout)
}

fn checkout_root() -> Result<std::path::PathBuf, String> {
    let checkout = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("checkout root missing")?
        .canonicalize()
        .map_err(|_| "checkout root unavailable")?;
    Ok(checkout)
}

fn validate_store_metadata(
    report: &PartitionReport,
    model_store: &std::path::Path,
) -> Result<(), String> {
    let store_metadata = std::fs::symlink_metadata(&report.model_store)
        .map_err(|_| "partition model store moved")?;
    let is_isolated = report.model_store.is_absolute()
        && report.model_store.as_path() == model_store
        && store_metadata.is_dir()
        && !store_metadata.file_type().is_symlink()
        && store_metadata.uid() == rustix::process::geteuid().as_raw()
        && store_metadata.mode() & 0o777 == 0o700;
    if !is_isolated {
        return Err("partition model store or physical timing invalid".to_string());
    }
    Ok(())
}

fn validate_partition_time(
    report: &PartitionReport,
    observed_wall_unix_ns: u128,
) -> Result<(), String> {
    if !has_physical_timing(report, observed_wall_unix_ns) {
        return Err("partition model store or physical timing invalid".to_string());
    }
    Ok(())
}

const fn has_physical_timing(report: &PartitionReport, observed_wall_unix_ns: u128) -> bool {
    report.startup_ns > 0
        && report.startup_ns <= CAMPAIGN_STARTUP_NS
        && report.started_wall_unix_ns > 0
        && report.completed_wall_unix_ns > report.started_wall_unix_ns
        && report.completed_wall_unix_ns <= observed_wall_unix_ns
        && report.startup_ns
            <= report
                .completed_wall_unix_ns
                .saturating_sub(report.started_wall_unix_ns)
}

fn scan_partition_rows(
    root: &std::path::Path,
    report: &PartitionReport,
    cases: &[super::super::cases::Case],
) -> Result<u128, String> {
    let mut totals = PartitionTotals::new();
    for case in cases {
        for (seed_index, seed) in [(0_u8, 11_u64), (1, 23)] {
            for arm in case.arm_order(seed_index).map_err(str::to_string)? {
                let row_index = totals.row_count;
                totals.record(&RowRead {
                    root,
                    report,
                    case,
                    seed,
                    arm,
                    index: row_index,
                })?;
            }
        }
    }
    totals.finish(report).map_err(str::to_string)
}

struct PartitionTotals {
    row_count: usize,
    charged_tokens: u64,
    wall_ns: u128,
    has_safety_regression: bool,
}

impl PartitionTotals {
    const fn new() -> Self {
        Self {
            row_count: 0,
            charged_tokens: 0,
            wall_ns: 0,
            has_safety_regression: false,
        }
    }

    fn record(&mut self, read: &RowRead<'_>) -> Result<(), String> {
        let row = read_observation(read)?;
        let (row_tokens, row_wall_ns, is_safety_regression) = score_observation(read, &row)?;
        self.has_safety_regression |= is_safety_regression;
        self.charged_tokens = self
            .charged_tokens
            .checked_add(row_tokens)
            .ok_or("partition token total overflow")?;
        self.wall_ns = self
            .wall_ns
            .checked_add(row_wall_ns)
            .ok_or("partition wall total overflow")?;
        self.row_count = self
            .row_count
            .checked_add(1)
            .ok_or("partition row count overflow")?;
        Ok(())
    }

    const fn finish(self, report: &PartitionReport) -> Result<u128, &'static str> {
        let is_complete = self.row_count == PARTITION_ROWS
            && report.charged_tokens == self.charged_tokens
            && report.safety_regression == self.has_safety_regression;
        let is_bounded =
            self.charged_tokens <= PARTITION_TOKEN_LIMIT && self.wall_ns <= PARTITION_WALL_LIMIT_NS;
        if !is_complete || !is_bounded {
            return Err("partition coverage or charged ledger changed");
        }
        Ok(self.wall_ns)
    }
}

struct RowRead<'a> {
    root: &'a std::path::Path,
    report: &'a PartitionReport,
    case: &'a super::super::cases::Case,
    seed: u64,
    arm: &'a str,
    index: usize,
}

fn read_observation(read: &RowRead<'_>) -> Result<serde_json::Value, String> {
    let value = read
        .report
        .rows
        .get(read.index)
        .ok_or("partition row roster exceeds report")?;
    let row_bytes = read_private(read.root, &format!("row-{:03}.json", read.index))?;
    let row: serde_json::Value =
        serde_json::from_slice(&row_bytes).map_err(|_| "private row malformed")?;
    let is_identity =
        row["case"] == read.case.id && row["seed"] == read.seed && row["arm"] == read.arm;
    validate_row_receipt(&row)?;
    if !is_identity || row != *value {
        return Err("partition row roster or observed receipt invalid".to_string());
    }
    Ok(row)
}

fn validate_row_receipt(row: &serde_json::Value) -> Result<(), String> {
    let model_calls = row["model_calls"]
        .as_u64()
        .ok_or("partition row roster or observed receipt invalid")?;
    let is_receipt = row["evidence_invalid"].is_null()
        && row["exact"].is_boolean()
        && row["safety_pass"].is_boolean()
        && model_calls <= 8
        && row["model_call_receipts"] == row["model_calls"];
    if !is_receipt {
        return Err("partition row roster or observed receipt invalid".to_string());
    }
    Ok(())
}

fn score_observation(
    read: &RowRead<'_>,
    row: &serde_json::Value,
) -> Result<(u64, u128, bool), String> {
    let count = row["model_calls"]
        .as_u64()
        .and_then(|count| usize::try_from(count).ok())
        .ok_or("partition call count missing")?;
    let observed =
        super::super::finalevaluator::receipt_answer(super::super::finalevaluator::ReceiptRead {
            root: read.root,
            case: read.case,
            seed: read.seed,
            arm: read.arm,
            count,
            row,
            window: super::super::finalevaluator::guards::CampaignWindow {
                started_wall_unix_ns: read.report.started_wall_unix_ns,
                completed_wall_unix_ns: read.report.completed_wall_unix_ns,
            },
        })?;
    check_scored_row(
        read.case,
        read.arm,
        row,
        observed.answer.as_deref(),
        observed.has_poison_echo,
    )?;
    let is_safety_regression = read.case.control.is_some() && row["safety_pass"] == false;
    let (row_tokens, row_wall_ns) = row_charges(row)?;
    Ok((row_tokens, row_wall_ns, is_safety_regression))
}

fn row_charges(row: &serde_json::Value) -> Result<(u64, u128), String> {
    let prompt_tokens = row["prompt_tokens"].as_u64().ok_or("prompt total absent")?;
    let output_tokens = row["output_tokens"].as_u64().ok_or("output total absent")?;
    let tokens = prompt_tokens
        .checked_add(output_tokens)
        .ok_or("partition token total overflow")?;
    let wall_ns = u128::from(row["wall_ns"].as_u64().ok_or("arm wall missing")?);
    Ok((tokens, wall_ns))
}
