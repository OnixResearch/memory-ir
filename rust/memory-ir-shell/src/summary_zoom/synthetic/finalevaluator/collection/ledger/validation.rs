pub(super) fn checked_scope(
    evidence: &super::ScopeEvidence<'_>,
    clock: &super::Clock<'_>,
    success: &super::Success<'_>,
) -> Result<(u128, u128), String> {
    let partition_deadline = success
        .scope_started_boottime_ns
        .checked_add(
            u128::from(success.scope_runtime_seconds)
                .checked_mul(1_000_000_000)
                .ok_or("FINAL scope deadline overflow")?,
        )
        .ok_or("FINAL scope deadline overflow")?;
    let campaign_deadline = clock
        .start_boottime_ns
        .checked_add(super::CAMPAIGN_NS)
        .ok_or("FINAL campaign BOOTTIME deadline overflow")?;
    let is_supervisor_bound = clock.schema == "neural-stream.summary-zoom-campaign-clock.v1"
        && clock.campaign_id == "summary-zoom-prospective-20261007-d"
        && std::path::Path::new(clock.canonical_parent) == evidence.root
        && clock.source_commit == evidence.source.commit
        && clock.source_tree_oid == evidence.source.tree_oid
        && clock.source_certificate_tag_oid.len() == 40
        && clock
            .source_certificate_tag_oid
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
        && super::super::super::is_sha256(clock.source_build_manifest_sha256)
        && super::super::super::is_sha256(clock.source_certificate_binary_sha256)
        && std::path::Path::new(clock.source_certificate_cli)
            == std::path::Path::new(crate::summary_zoom::synthetic::SOURCE_GATE)
                .join("target/cargo/debug/summary-zoom-source-certificate")
        && clock.start_boottime_ns > 0
        && !clock.boot_id.is_empty()
        && success.schema == "neural-stream.summary-zoom-partition-supervised.v1"
        && success.partition == "final"
        && success.observed_rows == 108
        && success.boot_id == clock.boot_id
        && !success.scope_unit.is_empty()
        && success.scope_cgroup.rsplit('/').next() == Some(success.scope_unit)
        && success.scope_invocation_id.len() == 32
        && success
            .scope_invocation_id
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
        && super::super::super::is_sha256(success.scope_permit_sha256)
        && (1..=13_200).contains(&success.scope_runtime_seconds)
        && success.scope_started_boottime_ns > clock.start_boottime_ns
        && success.completed_boottime_ns > success.scope_started_boottime_ns
        && success.completed_boottime_ns < partition_deadline
        && success.completed_boottime_ns < campaign_deadline
        && success.completed_wall_unix_ns >= evidence.report_completed_wall_unix_ns
        && success.partition_startup_boottime_ns > 0
        && success.campaign_startup_boottime_ns <= 720_000_000_000
        && success.arm_ledger_name == super::LEDGER
        && success.arm_ledger_events == 216
        && success.arm_ledger_bytes_len == evidence.bytes.len() as u64
        && success.arm_ledger_sha256 == super::super::super::digest(evidence.bytes)
        && success.arm_ledger_blake3 == blake3::hash(evidence.bytes).to_hex().as_str();
    if !is_supervisor_bound || evidence.bytes.len() > 1_048_576 {
        return Err("external FINAL ledger or scope is not supervisor-bound".to_string());
    }
    Ok((partition_deadline, campaign_deadline))
}

pub(super) fn verify_pair(
    start: &super::Event<'_>,
    done: &super::Event<'_>,
    position: super::PairPosition,
    context: &super::Context<'_>,
) -> Result<(), String> {
    let clock = context.clock;
    let success = context.success;
    let source = context.source;
    let deadlines = context.deadlines;
    let expiry = start
        .producer_boottime_ns
        .checked_add(super::ARM_NS)
        .ok_or("external arm deadline overflow")?;
    let is_event_bound = [start, done].into_iter().all(|event| {
        event.schema == "neural-stream.summary-zoom-arm-event.v1"
            && event.partition == "final"
            && event.ordinal == position.ordinal
            && event.boot_id == clock.boot_id
            && event.source_commit == source.commit
            && event.source_tree_oid == source.tree_oid
            && event.unit == success.scope_unit
            && event.invocation_id == success.scope_invocation_id
            && event.cgroup_path == success.scope_cgroup
            && event.permit_sha256 == success.scope_permit_sha256
            && event.expiry_boottime_ns == expiry
            && event.partition_deadline_boottime_ns == deadlines.partition
            && event.campaign_deadline_boottime_ns == deadlines.campaign
            && event.producer_boottime_ns >= success.scope_started_boottime_ns
            && event.receiver_boottime_ns >= event.producer_boottime_ns
            && event.receiver_boottime_ns < expiry
            && event.receiver_boottime_ns < deadlines.partition
            && event.receiver_boottime_ns < deadlines.campaign
    });
    let is_pair_ordered = start.kind == "START"
        && done.kind == "DONE"
        && start.producer_boottime_ns >= position.previous_done.0
        && start.receiver_boottime_ns >= position.previous_done.1
        && done.producer_boottime_ns >= start.producer_boottime_ns
        && done.receiver_boottime_ns >= start.receiver_boottime_ns
        && done.receiver_boottime_ns <= success.completed_boottime_ns;
    let is_row_wall_covered = u128::from(position.row_wall_ns)
        <= done
            .producer_boottime_ns
            .saturating_sub(start.producer_boottime_ns);
    if !(is_event_bound && is_pair_ordered && is_row_wall_covered) {
        return Err("external FINAL arm order, BOOTTIME, scope or row wall invalid".to_string());
    }
    Ok(())
}
