//! Authenticate committed historical and prospective input freeze records.

use super::*;

pub(super) fn tree_oid(
    checkout: &std::path::Path,
    commit: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let bytes = git_output(
        checkout,
        &["rev-parse", "--verify", &format!("{commit}^{{tree}}")],
    )?;
    let tree = std::str::from_utf8(&bytes)?.trim();
    if tree.len() != 40 || !tree.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("committed source tree unavailable".into());
    }
    Ok(tree.to_owned())
}

fn historical_record_matches(record: &serde_json::Value, source: historical::Input) -> bool {
    let Some(fields) = record.as_object() else {
        return false;
    };
    let is_source_current =
        record["source_commit"] == source.commit && record["source_tree_oid"] == source.tree;
    let is_cohort_current = record["cohort_path"] == source.cohort
        && record["cohort_git_blob_oid"] == source.blob
        && record["cohort_sha256"] == source.sha256;
    let is_length_current =
        record["cohort_byte_length"].as_u64() == Some(source.length_bytes as u64);
    fields.len() == 6 && is_source_current && is_cohort_current && is_length_current
}

fn valid_non_claims(freeze: &serde_json::Value) -> bool {
    freeze["non_claims"].as_array().is_some_and(|claims| {
        claims.len() == 3
            && claims
                .iter()
                .all(|claim| claim.as_str().is_some_and(|text| !text.is_empty()))
    })
}

pub(super) fn validate_committed_inputs(
    checkout: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    committed_input(
        &checkout.join(ORIGINAL_PROTOCOL.relative),
        ORIGINAL_PROTOCOL,
    )?;
    let bytes = committed_input(&checkout.join(FROZEN_FREEZE.relative), FROZEN_FREEZE)?;
    let freeze: serde_json::Value = serde_json::from_slice(&bytes)?;
    let object = freeze
        .as_object()
        .ok_or("D input freeze is not an object")?;
    let history = freeze["historical_sources"]
        .as_array()
        .ok_or("D input freeze historical roster unavailable")?;
    if object.len() != 6
        || freeze["schema"] != "neural-stream.summary-zoom-prospective-input-freeze.v2"
        || freeze["campaign_id"] != CAMPAIGN_ID
    {
        return Err("D input freeze history or source rule changed".into());
    }
    if history.len() != historical::INPUTS.len()
        || !history
            .iter()
            .zip(historical::INPUTS)
            .all(|(record, source)| historical_record_matches(record, source))
    {
        return Err("D input freeze history or source rule changed".into());
    }
    if freeze["source_revision_rule"]
        .as_str()
        .is_none_or(str::is_empty)
        || !valid_non_claims(&freeze)
    {
        return Err("D input freeze history or source rule changed".into());
    }
    let prospective = freeze["prospective_inputs"]
        .as_object()
        .ok_or("D input freeze prospective roster unavailable")?;
    if prospective.len() != 2 {
        return Err("D input freeze prospective roster changed".into());
    }
    for (name, path, sha, length) in [
        (
            "cohort",
            PROSPECTIVE_COHORT,
            INPUT_SHA256,
            expansion::FROZEN_COHORT.expected_len,
        ),
        (
            "protocol",
            ORIGINAL_PROTOCOL.relative,
            ORIGINAL_PROTOCOL.digest,
            ORIGINAL_PROTOCOL.expected_len,
        ),
    ] {
        let record = prospective
            .get(name)
            .ok_or("D input freeze roster missing file")?;
        if record.as_object().is_none_or(|fields| fields.len() != 3)
            || record["path"] != path
            || record["sha256"] != sha
        {
            return Err("D input freeze prospective byte identity changed".into());
        }
        if record["byte_length"].as_u64() != length.map(|value| value as u64) {
            return Err("D input freeze prospective byte identity changed".into());
        }
    }
    // The original input-only trio is historical and must still authenticate
    // byte-for-byte. The separate v2 manifest selects the active protocol and
    // unused exact-H checkout without weakening any original cohort/history.
    let active_bytes = committed_input(&checkout.join(ACTIVE_FREEZE.relative), ACTIVE_FREEZE)?;
    let active: serde_json::Value = serde_json::from_slice(&active_bytes)?;
    let fields = active
        .as_object()
        .ok_or("active D freeze is not an object")?;
    if fields.len() != 7
        || active["schema"] != "neural-stream.summary-zoom-prospective-input-freeze.v3"
        || active["campaign_id"] != CAMPAIGN_ID
        || active["active_final_h_checkout"] != crate::summary_zoom::synthetic::SOURCE_GATE
        || active["source_revision_rule"]
            .as_str()
            .is_none_or(str::is_empty)
        || !valid_non_claims(&active)
    {
        return Err("active D input freeze source rule changed".into());
    }
    let originals = active["original_frozen_inputs"]
        .as_object()
        .ok_or("active D original input roster unavailable")?;
    let prospective = active["prospective_inputs"]
        .as_object()
        .ok_or("active D prospective input roster unavailable")?;
    if originals.len() != 3 || prospective.len() != 2 {
        return Err("active D input roster changed".into());
    }
    for (roster, name, path, sha, length) in [
        (
            originals,
            "cohort",
            PROSPECTIVE_COHORT,
            INPUT_SHA256,
            Some(13761),
        ),
        (
            originals,
            "protocol",
            ORIGINAL_PROTOCOL.relative,
            ORIGINAL_PROTOCOL.digest,
            ORIGINAL_PROTOCOL.expected_len,
        ),
        (
            originals,
            "freeze_manifest",
            FROZEN_FREEZE.relative,
            FROZEN_FREEZE.digest,
            FROZEN_FREEZE.expected_len,
        ),
        (
            prospective,
            "cohort",
            PROSPECTIVE_COHORT,
            INPUT_SHA256,
            Some(13761),
        ),
        (
            prospective,
            "protocol",
            PROSPECTIVE_PROTOCOL,
            PROTOCOL_SHA256,
            expansion::FROZEN_PROTOCOL.expected_len,
        ),
    ] {
        let record = roster.get(name).ok_or("active D input file unavailable")?;
        if record.as_object().is_none_or(|fields| fields.len() != 3)
            || record["path"] != path
            || record["sha256"] != sha
            || record["byte_length"].as_u64() != length.map(|value| value as u64)
        {
            return Err("active D input identity changed".into());
        }
    }
    Ok(())
}
