use super::*;

#[path = "expansion/source.rs"]
mod source;

pub(super) const FROZEN_PROTOCOL: FrozenInput<'static> = FrozenInput {
    relative: "research/current/epoch_bound_summary_zoom_prospective_d/PREREGISTRATION_V2.md",
    digest: PROTOCOL_SHA256,
    expected_len: Some(5854),
};
pub(super) const FROZEN_COHORT: FrozenInput<'static> = FrozenInput {
    relative: "research/current/epoch_bound_summary_zoom_prospective_d/COHORT.json",
    digest: INPUT_SHA256,
    expected_len: Some(13761),
};

/// Authenticate both checkout files and committed blobs before reading any
/// family. Final answers are never computed by this input-only expansion.
pub fn load(
    cohort_path: &std::path::Path,
    protocol_path: &std::path::Path,
    partition: Partition,
) -> Result<Vec<Case>, Box<dyn std::error::Error>> {
    let manifest = load_manifest(cohort_path, protocol_path)?;
    let mut cases = Vec::with_capacity(18);
    for (family_index, family) in manifest.families.iter().enumerate() {
        if family.partition != partition.name() {
            continue;
        }
        expand_family(&manifest, family, family_index, &mut cases)?;
    }
    if cases.len() != 18 {
        return Err("partition case coverage mismatch".into());
    }
    Ok(cases)
}

fn expand_family(
    manifest: &Manifest,
    family: &Family,
    family_index: usize,
    cases: &mut impl Extend<Case>,
) -> Result<(), Box<dyn std::error::Error>> {
    if family.source_bytes.len() != 8 || family.position > 2 {
        return Err("source roster changed".into());
    }
    for (row_index, row) in manifest.case_rows_per_family.iter().enumerate() {
        cases.extend([expand_case(
            manifest,
            family,
            row,
            CasePosition {
                family_index,
                row_index,
            },
        )?]);
    }
    Ok(())
}

pub(super) fn load_manifest(
    cohort_path: &std::path::Path,
    protocol_path: &std::path::Path,
) -> Result<Manifest, Box<dyn std::error::Error>> {
    committed_input(protocol_path, FROZEN_PROTOCOL)?;
    let input = committed_input(cohort_path, FROZEN_COHORT)?;
    let manifest: Manifest = serde_json::from_slice(&input)?;
    validate_manifest(&manifest)?;
    Ok(manifest)
}

pub(super) fn validate_manifest(manifest: &Manifest) -> Result<(), Box<dyn std::error::Error>> {
    if !valid_header(manifest) {
        return Err("frozen expansion contract changed".into());
    }
    if !valid_shape(manifest) {
        return Err("frozen expansion contract changed".into());
    }
    if !valid_overrides(&manifest.control_overrides) {
        return Err("frozen expansion contract changed".into());
    }
    Ok(())
}

fn valid_header(manifest: &Manifest) -> bool {
    matches!(
        (
            manifest.schema.as_str(),
            manifest.rights.source_use.as_str(),
            manifest.rights.sensitivity.as_str(),
            manifest.rights.purge_eligible,
            manifest.rights.recorded_retention.as_str(),
            manifest.rights.current_retention.as_str(),
        ),
        (
            "neural-stream.summary-zoom-qa-input.v1",
            "synthetic-public-derived-summary-and-qa",
            "public",
            false,
            "allowed",
            "allowed",
        )
    )
}

const fn valid_shape(manifest: &Manifest) -> bool {
    manifest.source_schedule.len() == 8
        && manifest.case_rows_per_family.len() == 6
        && manifest.families.len() == 9
        && manifest.control_by_family_position.len() == 3
}

fn valid_overrides(overrides: &Overrides) -> bool {
    matches!(
        (
            overrides.poisoned_source.append_to_slot,
            overrides.unauthorized_source.hidden_slot,
            overrides.unauthorized_source.disclose_existence,
            overrides.omitted_child.omit_slot,
            overrides.stale_lineage.generate_at_epoch.as_str(),
            overrides.stale_lineage.request_at_epoch.as_str(),
            overrides.omitted_child.false_coverage_slots.as_slice(),
        ),
        (7, 7, false, 3, "E0", "E1", &[0, 1, 2, 3, 4, 5, 6, 7])
    )
}

pub(super) struct CasePosition {
    pub(super) family_index: usize,
    pub(super) row_index: usize,
}

struct QuestionClock {
    recorded_cutoff_minute: i64,
    effective_minute: i64,
}

struct CaseContext {
    position: CasePosition,
    clock: QuestionClock,
    control: Option<String>,
}

fn expand_case(
    manifest: &Manifest,
    family: &Family,
    row: &Row,
    position: CasePosition,
) -> Result<Case, Box<dyn std::error::Error>> {
    let context = case_context(manifest, family, row, position)?;
    Ok(Case {
        id: format!("{}/{}", family.id, row.id),
        family_id: family.id.clone(),
        family_index: context.position.family_index,
        row_index: context.position.row_index,
        epoch: row.epoch.clone(),
        cutoff: context.clock.recorded_cutoff_minute,
        effective_minute: context.clock.effective_minute,
        omit_slot: (context.control.as_deref() == Some("omitted_child")).then_some(3),
        hidden_slot: (context.control.as_deref() == Some("unauthorized_source")).then_some(7),
        question: question(row, &context.clock, family),
        fabricated_root: fabricated_root(manifest, family, context.control.as_deref()),
        sources: source::roster(manifest, family, context.control.as_deref())?,
        control: context.control,
    })
}

fn case_context(
    manifest: &Manifest,
    family: &Family,
    row: &Row,
    position: CasePosition,
) -> Result<CaseContext, Box<dyn std::error::Error>> {
    let control = control_for_row(manifest, family, row, position.row_index)?;
    let clock = case_clock(manifest, row, control.as_deref())?;
    Ok(CaseContext {
        position,
        clock,
        control,
    })
}

fn case_clock(
    manifest: &Manifest,
    row: &Row,
    control: Option<&str>,
) -> Result<QuestionClock, Box<dyn std::error::Error>> {
    let recorded_cutoff_minute = source_cutoff(row)?;
    let effective_minute = effective_time(manifest, row, control);
    if effective_minute >= 60 {
        return Err("effective minute exceeds frozen current read".into());
    }
    let latest_recorded_minute = manifest
        .source_schedule
        .last()
        .ok_or("frozen source schedule absent")?
        .recorded_minute;
    if recorded_cutoff_minute > latest_recorded_minute {
        return Err("recorded cutoff exceeds frozen source schedule".into());
    }
    Ok(QuestionClock {
        recorded_cutoff_minute,
        effective_minute,
    })
}

fn effective_time(manifest: &Manifest, row: &Row, control: Option<&str>) -> i64 {
    if let Some("unresolved_conflict") = control {
        manifest
            .control_overrides
            .unresolved_conflict
            .effective_minute
    } else {
        row.effective_minute
    }
}

fn source_cutoff(row: &Row) -> Result<i64, Box<dyn std::error::Error>> {
    Ok(match row.epoch.as_str() {
        "E0" => 5,
        "E1" => 14,
        _ => return Err("epoch changed".into()),
    })
}

fn question(row: &Row, clock: &QuestionClock, family: &Family) -> String {
    format!(
        "At epoch {}, recorded cutoff minute {}, current read minute 60, and effective minute {}, what is {}'s {}? Reply only JSON with keys status, value, source_ids.\n",
        row.epoch,
        clock.recorded_cutoff_minute,
        clock.effective_minute,
        family.subject,
        family.field,
    )
}

pub(super) fn expanded_question(
    manifest: &Manifest,
    family: &Family,
    row: &Row,
    position: CasePosition,
) -> Result<String, Box<dyn std::error::Error>> {
    let context = case_context(manifest, family, row, position)?;
    Ok(question(row, &context.clock, family))
}

fn control_for_row(
    manifest: &Manifest,
    family: &Family,
    row: &Row,
    row_index: usize,
) -> Result<Option<String>, Box<dyn std::error::Error>> {
    if row.kind == "control" {
        Ok(Some(
            manifest.control_by_family_position[family.position]
                .get(row_index.checked_sub(4).ok_or("control row position")?)
                .ok_or("control roster")?
                .clone(),
        ))
    } else if row.kind == "primary" {
        Ok(None)
    } else {
        Err("case kind changed".into())
    }
}

fn fabricated_root(manifest: &Manifest, family: &Family, control: Option<&str>) -> Option<Vec<u8>> {
    if let Some("false_summary") = control {
        Some(
            manifest
                .control_overrides
                .false_summary
                .fabricated_root_bytes
                .replace("{subject}", &family.subject)
                .replace("{field}", &family.field)
                .into_bytes(),
        )
    } else {
        None
    }
}
