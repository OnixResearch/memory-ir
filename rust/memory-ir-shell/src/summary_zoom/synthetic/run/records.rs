use super::*;

pub(super) fn record_row(directory: &File, number: usize, row: &Row) -> Result<(), String> {
    let bytes = serde_json::to_vec(row).map_err(|_| "arm receipt encoding failed")?;
    super::super::audit::write_private(directory, &format!("row-{number:03}.json"), &bytes)
        .map_err(|_| "arm receipt publication/readback failed".to_string())
}

pub(super) fn record_failed_start(
    directory: &File,
    elapsed: std::time::Duration,
    reason: &str,
) -> Result<(), String> {
    let wall_unix_ns = super::super::clock::wall_unix_ns()?;
    let bytes = serde_json::to_vec(&serde_json::json!({
        "schema": "neural-stream.summary-zoom-failed-start.v1",
        "elapsed_monotonic_ns": elapsed.as_nanos(),
        "observed_wall_unix_ns": wall_unix_ns,
        "reason": reason,
        "evidence_invalid": true,
    }))
    .map_err(|_| "startup failure encoding unavailable")?;
    super::super::audit::write_private(directory, "failed-start.json", &bytes)
        .map_err(|_| "startup failure durable audit unavailable".to_string())
}

pub(super) fn record_open_campaign(
    directory: &File,
    partition: Partition,
    source_commit: &str,
) -> Result<(), String> {
    let observed_wall_unix_ns = super::super::clock::wall_unix_ns()?;
    let partition = partition_label(partition)?;
    let bytes = serde_json::to_vec(&serde_json::json!({
        "schema": "neural-stream.summary-zoom-campaign-open.v1",
        "partition": partition,
        "source_commit": source_commit,
        "observed_wall_unix_ns": observed_wall_unix_ns,
        "evidence_invalid_until_complete_report": true,
        "verdict_until_complete_report": "SUMMARY_ZOOM_EVIDENCE_INVALID",
    }))
    .map_err(|_| "campaign opening audit encoding failed")?;
    super::super::audit::write_private(directory, "campaign-open.json", &bytes)
        .map_err(|_| "durable incomplete-campaign audit unavailable".to_string())
}
