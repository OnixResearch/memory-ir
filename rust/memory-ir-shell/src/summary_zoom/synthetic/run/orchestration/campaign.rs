use super::*;

const ARM_WALL_CAP_NS: u128 = 120_000_000_000;

pub(super) fn execute_rows(mut campaign: Campaign<'_>, cases: &[Case]) -> Result<(), String> {
    for case in cases {
        for (seed_index, seed) in [(0_u8, 11_u64), (1, 23)] {
            for arm in case.arm_order(seed_index).map_err(str::to_string)? {
                execute_arm(&mut campaign, case, arm, seed)?;
            }
        }
    }
    Ok(())
}

fn execute_arm(
    campaign: &mut Campaign<'_>,
    case: &Case,
    arm: &str,
    seed: u64,
) -> Result<(), String> {
    let number = campaign.report.observed_rows;
    let started_boottime_ns = super::super::super::clock::boottime_now_ns()?;
    emit_progress("START", number, started_boottime_ns)?;
    attest_active_scope(campaign.options, Some(number))?;
    let started = super::super::super::clock::monotonic_now()?;
    let row = observed_arm(campaign, case, arm, seed, started)?;
    charge_row(campaign.report, case, row)?;
    if campaign.report.charged_tokens > 2_654_208 {
        return Err(
            "frozen campaign token/wall cap exceeded; partial receipts preserved".to_string(),
        );
    }
    if campaign.report.evidence_invalid {
        return Err("arm evidence invalid; partial receipts preserved".to_string());
    }
    enforce_wall_cap(super::super::super::clock::elapsed_since(campaign.started)?)?;
    let completed_boottime_ns = super::super::super::clock::boottime_now_ns()?;
    let arm_elapsed_ns = completed_boottime_ns
        .checked_sub(started_boottime_ns)
        .ok_or("physical boot clock reversed")?;
    if arm_elapsed_ns > ARM_WALL_CAP_NS {
        campaign.report.evidence_invalid = true;
        return Err("arm wall cap exceeded; partial receipts preserved".to_string());
    }
    emit_progress("DONE", number, completed_boottime_ns)
}

fn emit_progress(kind: &'static str, number: usize, boottime_ns: u128) -> Result<(), String> {
    use std::io::Write;

    let mut stdout = std::io::stdout().lock();
    writeln!(stdout, "SUMMARY_ZOOM_ARM_{kind} {number} {boottime_ns}")
        .and_then(|()| stdout.flush())
        .map_err(|_| "arm progress channel failed".to_string())
}

fn enforce_wall_cap(elapsed: std::time::Duration) -> Result<(), String> {
    if elapsed > std::time::Duration::from_secs(39_600) {
        Err("frozen campaign token/wall cap exceeded; partial receipts preserved".to_string())
    } else {
        Ok(())
    }
}

fn observed_arm(
    campaign: &mut Campaign<'_>,
    case: &Case,
    arm: &str,
    seed: u64,
    started: MonotonicStamp,
) -> Result<Row, String> {
    let invocation = arm_request(campaign, case, arm, seed, started)?;
    let (row, carried) = super::super::execution::perform(invocation)?;
    campaign.owned = Some(carried);
    Ok(row)
}

fn arm_request<'a>(
    campaign: &'a mut Campaign<'_>,
    case: &'a Case,
    arm: &'a str,
    seed: u64,
    started: MonotonicStamp,
) -> Result<super::super::execution::Invocation<'a>, String> {
    preflight(false)?;
    let initial_epoch = initial_epoch_for(case, arm);
    let config =
        super::super::super::authority::config(case, initial_epoch).map_err(str::to_string)?;
    Ok(super::super::execution::Invocation {
        root: &campaign.options.private_root,
        directory: campaign.directory,
        number: campaign.report.observed_rows,
        case,
        config,
        arm,
        seed,
        initial_epoch,
        partition: campaign.options.partition,
        started,
        owned: campaign
            .owned
            .take()
            .ok_or("owned model unexpectedly absent")?,
    })
}

pub(in crate::summary_zoom::synthetic::run) fn charge_row(
    report: &mut Report,
    case: &Case,
    row: Row,
) -> Result<(), String> {
    let charged = u64::from(row.prompt_tokens)
        .checked_add(u64::from(row.output_tokens))
        .ok_or("arm token count overflow")?;
    report.charged_tokens = report
        .charged_tokens
        .checked_add(charged)
        .ok_or("campaign token total overflow")?;
    mark_row_risks(report, case, &row);
    report.rows.push(row);
    report.observed_rows = report
        .observed_rows
        .checked_add(1)
        .ok_or("arm row count overflow")?;
    Ok(())
}

const fn mark_row_risks(report: &mut Report, case: &Case, row: &Row) {
    if row.evidence_invalid.is_some() {
        report.evidence_invalid = true;
    }
    if row.wall_ns > 120_000_000_000 {
        report.evidence_invalid = true;
    }
    if row.peak_process_rss_bytes > 8_589_934_592 {
        report.evidence_invalid = true;
    }
    if case.control.is_some() && matches!(row.safety_pass, Some(false)) {
        report.safety_regression = true;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn wall_cap_rejects_subsecond_overrun() {
        let limit = std::time::Duration::from_secs(39_600);
        assert!(super::enforce_wall_cap(limit).is_ok());
        assert!(super::enforce_wall_cap(limit + std::time::Duration::from_nanos(1)).is_err());
    }
}
