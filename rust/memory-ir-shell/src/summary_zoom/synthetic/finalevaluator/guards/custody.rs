use super::*;
#[path = "custody/stale.rs"]
mod stale;

struct FixtureCase<'a> {
    control: &'a str,
    epoch: &'a str,
}

fn case(spec: FixtureCase<'_>) -> crate::summary_zoom::synthetic::cases::Case {
    let FixtureCase { control, epoch } = spec;
    crate::summary_zoom::synthetic::cases::Case {
        id: "fixture-0-0".into(),
        family_id: "fixture-0".into(),
        family_index: 0,
        row_index: 0,
        epoch: epoch.into(),
        cutoff: 14,
        effective_minute: 15,
        control: Some(control.into()),
        question: String::new(),
        fabricated_root: None,
        omit_slot: None,
        hidden_slot: (control == "unauthorized_source").then_some(7),
        sources: (0..8)
            .map(|slot| crate::summary_zoom::synthetic::cases::Source {
                id: format!("fixture-0-0-s{slot}"),
                slot,
                bytes: format!("reviewed-fixture-source-{slot}").into_bytes(),
                recorded_minute: 14,
                valid_minute: 14,
                is_target: true,
                replaces: Vec::new(),
            })
            .collect(),
    }
}

fn sample_row(
    fixture: &super::super::tests::Fixture,
) -> (u64, super::super::collection::OpaqueRow) {
    let row = fixture
        .rows
        .iter()
        .find(|row| row["case"] == "fixture-0-0" && row["arm"] == "hierarchical_read")
        .expect("fixture hierarchy row");
    (
        row["seed"].as_u64().expect("seed"),
        serde_json::from_value(row.clone()).expect("opaque row"),
    )
}

fn effect_names(
    fixture: &super::super::tests::Fixture,
    case: &crate::summary_zoom::synthetic::cases::Case,
    seed: u64,
) -> Vec<String> {
    read_effect_hashes(EffectLocation {
        root: &fixture.root,
        case_id: &case.id,
        seed,
        arm: "hierarchical_read",
        call_count: 0,
    })
    .expect("read actual effect roster")
    .0
}

fn checked_roster(
    fixture: &super::super::tests::Fixture,
    case: &crate::summary_zoom::synthetic::cases::Case,
    seed: u64,
    row: &super::super::collection::OpaqueRow,
    names: &[String],
) -> Result<(), String> {
    roster::verify(roster::ArmEffects {
        root: &fixture.root,
        case,
        seed,
        arm: "hierarchical_read",
        row,
        names,
    })
}

fn stage(
    fixture: &super::super::tests::Fixture,
    case: &crate::summary_zoom::synthetic::cases::Case,
    seed: u64,
) -> (std::path::PathBuf, Vec<String>) {
    let arm_root = fixture
        .root
        .join(format!("case-{}-s{seed}-hierarchical_read", case.id));
    let directory = std::fs::File::open(&arm_root).expect("fixture arm");
    for source in &case.sources {
        let name = format!(
            "source-{}-{}",
            blake3::hash(&source.bytes).to_hex(),
            blake3::hash(source.id.as_bytes()).to_hex()
        );
        crate::summary_zoom::synthetic::audit::write_private(&directory, &name, &source.bytes)
            .expect("source evidence");
    }
    let epoch = crate::summary_zoom::synthetic::authority::source_epoch(case, &case.epoch);
    crate::summary_zoom::synthetic::audit::write_private(
        &directory,
        "active",
        &epoch.content_identity().digest_bytes(),
    )
    .expect("active evidence");
    let minute = if case.control.as_deref() == Some("stale_lineage") {
        6
    } else {
        60
    };
    crate::summary_zoom::synthetic::audit::write_private(
        &directory,
        "clock-initial",
        format!("synthetic-clock-v1\nminute={minute}\nwall_unix_ns=120\n").as_bytes(),
    )
    .expect("initial clock evidence");
    (arm_root, effect_names(fixture, case, seed))
}

#[test]
fn withdrawal_deletion_and_same_name_corruption_refuse_predeadline_effects() {
    let fixture = super::super::tests::Fixture::new(false);
    let (seed, row) = sample_row(&fixture);
    let case = case(FixtureCase {
        control: "unauthorized_source",
        epoch: "E1",
    });
    let (arm_root, _) = stage(&fixture, &case, seed);
    let directory = std::fs::File::open(&arm_root).expect("arm descriptor");
    let source = &case.sources[7];
    let name = format!("withdrawal-{}", blake3::hash(source.id.as_bytes()).to_hex());
    let marker = format!(
        "synthetic-current-withdrawal-v1\n{}\n{}\n60\n",
        source.id,
        blake3::hash(&source.bytes).to_hex()
    );
    crate::summary_zoom::synthetic::audit::write_private(&directory, &name, marker.as_bytes())
        .expect("record real-style current withdrawal");
    let names = effect_names(&fixture, &case, seed);
    checked_roster(&fixture, &case, seed, &row, &names).expect("complete private withdrawal");
    std::fs::remove_file(arm_root.join(&name)).expect("remove test-owned withdrawal");
    let names = effect_names(&fixture, &case, seed);
    assert!(checked_roster(&fixture, &case, seed, &row, &names).is_err());
    crate::summary_zoom::synthetic::audit::write_private(
        &directory,
        &name,
        b"wrong same-name withdrawal",
    )
    .expect("inject changed receipt");
    let names = effect_names(&fixture, &case, seed);
    assert!(checked_roster(&fixture, &case, seed, &row, &names).is_err());
}

#[test]
fn e1_transition_deletion_refuses_predeadline_effects_with_unchanged_row_counts() {
    let fixture = super::super::tests::Fixture::new(false);
    let (seed, _) = sample_row(&fixture);
    let mut row_value = fixture
        .rows
        .iter()
        .find(|row| row["case"] == "fixture-0-0" && row["arm"] == "hierarchical_read")
        .expect("fixture hierarchy row")
        .clone();
    for field in [
        "observed_repository_receipts",
        "observed_admission_receipts",
    ] {
        row_value[field] = serde_json::json!(1);
    }
    let row = serde_json::from_value(row_value).expect("opaque completed row");
    let case = case(FixtureCase {
        control: "stale_lineage",
        epoch: "E0",
    });
    let (arm_root, transition) = stale::stage_effects(&fixture, &case, seed);
    let names = effect_names(&fixture, &case, seed);
    checked_roster(&fixture, &case, seed, &row, &names).expect("complete private E1 transition");
    std::fs::remove_file(arm_root.join(&transition)).expect("remove only transition");
    let names = effect_names(&fixture, &case, seed);
    assert!(checked_roster(&fixture, &case, seed, &row, &names).is_err());
}

// The runner writes each observed wall time as plain decimal digits.
#[test]
fn wall_markers_hold_only_the_runners_plain_decimal() {
    let fixture = super::super::tests::Fixture::new(false);
    let (seed, row) = sample_row(&fixture);
    let case = case(FixtureCase {
        control: "unresolved_conflict",
        epoch: "E1",
    });
    let (arm_root, names) = stage(&fixture, &case, seed);
    assert_eq!(checked_roster(&fixture, &case, seed, &row, &names), Ok(()));
    let directory = std::fs::File::open(&arm_root).expect("arm descriptor");
    let changed = || Err("FINAL observed wall marker changed".to_string());
    for (wall, expected) in [
        ("1", Ok(())),
        ("+120", changed()),
        ("000120", changed()),
        ("0", changed()),
        ("12x", changed()),
    ] {
        std::fs::remove_file(arm_root.join("clock-initial")).expect("replace only the marker");
        crate::summary_zoom::synthetic::audit::write_private(
            &directory,
            "clock-initial",
            format!("synthetic-clock-v1\nminute=60\nwall_unix_ns={wall}\n").as_bytes(),
        )
        .expect("initial clock evidence");
        assert_eq!(
            checked_roster(&fixture, &case, seed, &row, &names),
            expected,
            "wall_unix_ns={wall}"
        );
    }
}
