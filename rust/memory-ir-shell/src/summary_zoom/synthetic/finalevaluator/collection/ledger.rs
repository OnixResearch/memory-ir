//! External supervisor BOOTTIME ledger: metadata only, never FINAL outcomes.

mod validation;

const LEDGER: &str = "campaign-final-arm-events.jsonl";
const ARM_NS: u128 = 120_000_000_000;
const CAMPAIGN_NS: u128 = 39_600_000_000_000;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Clock<'a> {
    schema: &'a str,
    campaign_id: &'a str,
    canonical_parent: &'a str,
    source_commit: &'a str,
    source_tree_oid: &'a str,
    source_build_manifest_sha256: &'a str,
    source_certificate_tag_oid: &'a str,
    source_certificate_binary_sha256: &'a str,
    source_certificate_cli: &'a str,
    #[serde(rename = "python_executable")]
    _python_executable: serde::de::IgnoredAny,
    boot_id: &'a str,
    start_boottime_ns: u128,
    #[serde(rename = "start_wall_unix_ns")]
    _start_wall_unix_ns: serde::de::IgnoredAny,
    #[serde(rename = "watchdog_unit")]
    _watchdog_unit: serde::de::IgnoredAny,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Success<'a> {
    schema: &'a str,
    partition: &'a str,
    observed_rows: usize,
    boot_id: &'a str,
    scope_unit: &'a str,
    scope_invocation_id: &'a str,
    scope_cgroup: &'a str,
    partition_startup_boottime_ns: u128,
    campaign_startup_boottime_ns: u128,
    completed_boottime_ns: u128,
    completed_wall_unix_ns: u128,
    scope_started_boottime_ns: u128,
    scope_runtime_seconds: u64,
    scope_permit_sha256: &'a str,
    arm_ledger_name: &'a str,
    arm_ledger_sha256: &'a str,
    arm_ledger_bytes_len: u64,
    arm_ledger_blake3: &'a str,
    arm_ledger_events: usize,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Event<'a> {
    schema: &'a str,
    partition: &'a str,
    ordinal: usize,
    kind: &'a str,
    producer_boottime_ns: u128,
    receiver_boottime_ns: u128,
    expiry_boottime_ns: u128,
    partition_deadline_boottime_ns: u128,
    campaign_deadline_boottime_ns: u128,
    boot_id: &'a str,
    source_commit: &'a str,
    source_tree_oid: &'a str,
    unit: &'a str,
    invocation_id: &'a str,
    cgroup_path: &'a str,
    permit_sha256: &'a str,
}

struct ScopeEvidence<'a> {
    root: &'a std::path::Path,
    source: super::LedgerSource<'a>,
    report_completed_wall_unix_ns: u128,
    bytes: &'a [u8],
}

#[derive(Clone, Copy)]
struct Deadlines {
    partition: u128,
    campaign: u128,
}

struct Context<'a> {
    clock: &'a Clock<'a>,
    success: &'a Success<'a>,
    source: super::LedgerSource<'a>,
    deadlines: Deadlines,
}

struct PairPosition {
    ordinal: usize,
    row_wall_ns: u64,
    previous_done: (u128, u128),
}

fn read(root: &std::path::Path, name: &str) -> Result<Vec<u8>, String> {
    super::super::super::finalgate::read_private(root, name)
}

/// Twice read the exact no-follow, owner-only persisted supervisor stream.
/// The caller has already authenticated the opaque row roster and no oracle
/// or model response is deserialized here.
pub(super) fn verified_external_ledger(
    root: &std::path::Path,
    source: super::LedgerSource<'_>,
    report_completed_wall_unix_ns: u128,
    rows: &[super::OpaqueRow],
) -> Result<super::LedgerSeal, String> {
    let clock_bytes = read(root, "campaign-clock.json")?;
    let success_bytes = read(root, "campaign-final-complete.json")?;
    let first = read(root, LEDGER)?;
    let second = read(root, LEDGER)?;
    if first != second {
        return Err("external FINAL BOOTTIME ledger changed between readbacks".to_string());
    }
    let clock: Clock<'_> =
        serde_json::from_slice(&clock_bytes).map_err(|_| "campaign clock metadata malformed")?;
    let success: Success<'_> = serde_json::from_slice(&success_bytes)
        .map_err(|_| "FINAL supervisor success metadata malformed")?;
    let (partition_deadline, campaign_deadline) = validation::checked_scope(
        &ScopeEvidence {
            root,
            source,
            report_completed_wall_unix_ns,
            bytes: &first,
        },
        &clock,
        &success,
    )?;
    verify_events(
        &first,
        rows,
        &Context {
            clock: &clock,
            success: &success,
            source,
            deadlines: Deadlines {
                partition: partition_deadline,
                campaign: campaign_deadline,
            },
        },
    )?;
    if clock_bytes != read(root, "campaign-clock.json")?
        || success_bytes != read(root, "campaign-final-complete.json")?
    {
        return Err("supervisor clock or success changed during FINAL readback".to_string());
    }
    Ok(super::LedgerSeal {
        arm_ledger_name: LEDGER,
        arm_ledger_sha256: super::super::digest(&first),
        arm_ledger_bytes_len: first.len() as u64,
        arm_ledger_blake3: blake3::hash(&first).to_hex().to_string(),
        arm_ledger_events: 216,
        partition_deadline_boottime_ns: partition_deadline,
        campaign_deadline_boottime_ns: campaign_deadline,
    })
}

fn verify_events(
    bytes: &[u8],
    rows: &[super::OpaqueRow],
    context: &Context<'_>,
) -> Result<(), String> {
    let content = bytes
        .strip_suffix(b"\n")
        .ok_or("external arm ledger not terminated")?;
    if rows.len() != 108 {
        return Err("FINAL arm roster incomplete for external ledger".to_string());
    }
    let mut lines = content.split(|byte| *byte == b'\n');
    let mut previous_done = (
        context.success.scope_started_boottime_ns,
        context.success.scope_started_boottime_ns,
    );
    for (ordinal, row) in rows.iter().enumerate() {
        let start: Event<'_> =
            serde_json::from_slice(lines.next().ok_or("missing external START")?)
                .map_err(|_| "external START metadata malformed")?;
        let done: Event<'_> = serde_json::from_slice(lines.next().ok_or("missing external DONE")?)
            .map_err(|_| "external DONE metadata malformed")?;
        validation::verify_pair(
            &start,
            &done,
            PairPosition {
                ordinal,
                row_wall_ns: row.wall_ns,
                previous_done,
            },
            context,
        )?;
        previous_done = (done.producer_boottime_ns, done.receiver_boottime_ns);
    }
    if lines.next().is_some() {
        return Err("external FINAL ledger contains extra events".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
