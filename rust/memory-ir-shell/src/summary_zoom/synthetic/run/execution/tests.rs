use super::*;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};

/// An ordinary four-source E0 case built here rather than loaded from the
/// frozen cohort, so the arm needs no neural-stream checkout.
fn ordinary_case() -> Case {
    Case {
        id: "effect-witness-0/row-0".into(),
        family_id: "effect-witness-0".into(),
        family_index: 0,
        row_index: 0,
        epoch: "E0".into(),
        cutoff: 5,
        effective_minute: 6,
        control: None,
        question: "Which source records the latest observation?\n".into(),
        fabricated_root: None,
        omit_slot: None,
        hidden_slot: None,
        sources: (0..4_u8)
            .map(|slot| super::super::super::cases::Source {
                id: format!("effect-witness-0-s{slot}"),
                slot,
                bytes: format!("effect witness fixture observation {slot}").into_bytes(),
                recorded_minute: i64::from(slot) + 1,
                valid_minute: i64::from(slot) + 1,
                is_target: slot == 3,
                replaces: Vec::new(),
            })
            .collect(),
    }
}

/// The ordinary case with eight sources, all recorded by E1: its hierarchy
/// takes seven merges, and the root's input manifest alone is longer than the
/// 4,096 items the shared Preserves limits allow one collection.
fn eight_source_case() -> Case {
    let mut case = ordinary_case();
    case.id = "effect-witness-8/row-0".into();
    case.family_id = "effect-witness-8".into();
    case.epoch = "E1".into();
    case.cutoff = 14;
    case.effective_minute = 15;
    case.sources = (0..8_u8)
        .map(|slot| super::super::super::cases::Source {
            id: format!("effect-witness-8-s{slot}"),
            slot,
            bytes: format!("effect witness fixture observation {slot}").into_bytes(),
            recorded_minute: i64::from(slot) + 1,
            valid_minute: i64::from(slot) + 1,
            is_target: slot == 7,
            replaces: Vec::new(),
        })
        .collect();
    case
}

/// What a closed arm leaves behind for its caller.
struct ClosedArm {
    row: Row,
    is_closed: bool,
    is_row_recorded: bool,
    unwitnessed: Option<&'static str>,
    is_state_loadable: bool,
    is_pointer_in_memory: bool,
}
/// Run and close the ordinary hierarchical arm on a fresh host in which a file
/// named `planted`, then the first published epoch, already exists, so the
/// write of that marker or receipt fails after its effect, as a full disk or a
/// reversed wall clock would make it fail.
fn closed_arm(planted: Option<&str>) -> ClosedArm {
    let case = ordinary_case();
    let planted = planted.map(|prefix| first_epoch_file(&case, prefix));
    closed_case_arm(&case, planted.as_deref())
}

/// The store file `prefix` names for the first epoch the arm publishes.
fn first_epoch_file(case: &Case, prefix: &str) -> String {
    let first = neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
        super::super::super::authority::label(case, "s11-n0"),
    );
    format!(
        "{prefix}-{}",
        blake3::Hash::from_bytes(first.content_identity().digest_bytes()).to_hex()
    )
}

/// Run and close the hierarchical arm of `case`, from the case's own epoch,
/// on a fresh host whose store already holds a file named `planted`.
fn closed_case_arm(case: &Case, planted: Option<&str>) -> ClosedArm {
    // Tests in this file run in parallel threads of one process and can read
    // the same wall-clock nanosecond, so a per-process counter keeps each
    // arm's root distinct.
    static NEXT_ROOT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let config = super::super::super::authority::config(case, &case.epoch).expect("ordinary grant");
    let sources = source_roster(case, &config).expect("ordinary sources");
    let root = std::env::temp_dir().join(format!(
        "summary-zoom-effect-witness-{}-{}-{}",
        std::process::id(),
        NEXT_ROOT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        super::super::super::clock::wall_unix_ns().expect("fresh nonce"),
    ));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&root)
        .expect("isolated test root");
    let store = root.join("owned-store");
    let mut host =
        Repository::new(store.clone(), config.clone(), sources, None).expect("persisted host");
    if let Some(name) = planted {
        let mut marker = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(store.join(name))
            .expect("planted marker");
        std::io::Write::write_all(&mut marker, b"planted").expect("planted marker bytes");
    }
    let mut resident = super::super::super::model::fixtures::stale_complete_resident(
        &root.join("model-free-attempts"),
    );
    resident.begin_arm().expect("fake model ready for the arm");
    host.attach_model(resident).expect("owned fake model");
    let row = measure_arm(
        &mut host,
        MeasuredInput {
            case,
            config: &config,
            identity: RowIdentity {
                seed: 11,
                arm: "hierarchical_read",
                partition: Partition::Final,
            },
            epoch: super::super::super::authority::source_epoch(case, &case.epoch),
            started: super::super::super::clock::monotonic_now().expect("arm clock"),
        },
    )
    .expect("observed arm row");
    let directory = File::open(&root).expect("private row directory");
    let closed = close_arm(&mut host, &directory, 0, &row);
    let active = host.active_epoch().content_identity().digest_bytes();
    let observed = ClosedArm {
        is_closed: closed.is_ok(),
        is_row_recorded: root.join("row-000.json").is_file(),
        unwitnessed: host.unwitnessed_effect(),
        is_state_loadable: crate::commit::StatePort::load_state(&mut host).is_ok(),
        is_pointer_in_memory: std::fs::read(store.join("active")).expect("active pointer")
            == active,
        row,
    };
    drop(closed);
    drop(host);
    drop(directory);
    std::fs::remove_dir_all(root).expect("remove only the test root");
    observed
}

#[test]
fn witnessed_arm_publishes_and_closes_with_a_valid_row() {
    let arm = closed_arm(None);
    assert_eq!(arm.row.evidence_invalid, None);
    assert_eq!(arm.unwitnessed, None);
    assert_eq!(arm.row.model_calls, 4);
    assert_eq!(arm.row.observed_repository_receipts, 3);
    assert_eq!(arm.row.observed_admission_receipts, 3);
    assert!(arm.is_closed && arm.is_row_recorded);
    assert!(arm.is_state_loadable && arm.is_pointer_in_memory);
}

// Eight sources take seven admitted merges. The root's lineage records an
// input manifest of more than 4,096 bytes, one Preserves item per byte, and is
// still encoded, committed and read back, so the arm answers.
#[test]
fn eight_source_hierarchy_admits_its_root_and_answers() {
    let arm = closed_case_arm(&eight_source_case(), None);
    assert_eq!(arm.row.evidence_invalid, None);
    assert_eq!(arm.unwitnessed, None);
    assert!(!arm.row.unavailable);
    assert!(arm.row.answer_sha256.is_some());
    assert_eq!(arm.row.model_calls, 8);
    assert_eq!(arm.row.observed_repository_receipts, 7);
    assert_eq!(arm.row.observed_admission_receipts, 7);
    assert!(arm.is_closed && arm.is_row_recorded);
    assert!(arm.is_state_loadable && arm.is_pointer_in_memory);
}

// A wall marker that cannot be written after its effect neither undoes the
// effect nor fails the port call that made it: the repository stays usable,
// every effect keeps its receipt, and the arm closes with an invalid row.
fn assert_unwitnessed_effect_invalidates_the_arm(phase: &'static str) {
    let arm = closed_arm(Some(&format!("wall-{phase}")));
    assert_eq!(arm.unwitnessed, Some(phase));
    assert_eq!(
        arm.row.evidence_invalid.as_deref(),
        Some("observed effect receipt unrecorded")
    );
    assert_eq!(arm.row.model_calls, 4);
    assert_eq!(arm.row.observed_repository_receipts, 3);
    assert_eq!(arm.row.observed_admission_receipts, 3);
    assert!(arm.is_closed && arm.is_row_recorded);
    assert!(arm.is_state_loadable && arm.is_pointer_in_memory);
}

#[test]
fn unwitnessed_commit_invalidates_the_arm_and_keeps_its_row() {
    assert_unwitnessed_effect_invalidates_the_arm("canonical-fsync");
}

#[test]
fn unwitnessed_publication_invalidates_the_arm_and_keeps_its_row() {
    assert_unwitnessed_effect_invalidates_the_arm("active-pointer");
}

#[test]
fn unwitnessed_repository_receipt_invalidates_the_arm_and_keeps_its_row() {
    assert_unwitnessed_effect_invalidates_the_arm("repository-receipt");
}

#[test]
fn unwitnessed_admission_receipt_invalidates_the_arm_and_keeps_its_row() {
    assert_unwitnessed_effect_invalidates_the_arm("admission-receipt");
}

// A receipt write that fails after the publication it records leaves that
// effect without its record: the arm stops, and its row is evidence-invalid
// rather than a valid unavailable answer.
fn assert_failed_receipt_invalidates_the_arm(
    prefix: &str,
    phase: &'static str,
    recorded_receipts: (usize, usize),
) {
    let arm = closed_arm(Some(prefix));
    assert_eq!(arm.unwitnessed, Some(phase));
    assert_eq!(
        arm.row.evidence_invalid.as_deref(),
        Some("observed effect receipt unrecorded")
    );
    assert_eq!(arm.row.model_calls, 1);
    assert_eq!(
        (
            arm.row.observed_repository_receipts,
            arm.row.observed_admission_receipts
        ),
        recorded_receipts
    );
    assert!(arm.is_closed && arm.is_row_recorded);
}

#[test]
fn failed_repository_receipt_write_invalidates_the_arm_and_keeps_its_row() {
    assert_failed_receipt_invalidates_the_arm("repository", "repository-receipt", (0, 0));
}

#[test]
fn failed_admission_receipt_write_invalidates_the_arm_and_keeps_its_row() {
    assert_failed_receipt_invalidates_the_arm("admission", "admission-receipt", (1, 0));
}

// A commit that cannot be written fails admission after the model call. That
// is a host fault in making the summary, not a summary the hierarchy cannot
// read, so the arm's row is evidence-invalid rather than a valid unavailable.
#[test]
fn failed_commit_write_invalidates_the_arm_and_keeps_its_row() {
    let arm = closed_arm(Some("commit"));
    assert_eq!(arm.unwitnessed, None);
    assert_eq!(
        arm.row.evidence_invalid.as_deref(),
        Some("summary generation failed in a host port or codec")
    );
    assert!(arm.row.unavailable);
    assert_eq!(arm.row.model_calls, 1);
    assert_eq!(
        (
            arm.row.observed_repository_receipts,
            arm.row.observed_admission_receipts
        ),
        (0, 0)
    );
    assert!(arm.is_closed && arm.is_row_recorded);
}

// A query receipt or admission audit that cannot be written records a scan or
// decision that already happened. The flow reads the failure as unavailable,
// even after the summary is published, so only the host's record of the
// missing receipt keeps the arm from a valid unavailable row.
fn assert_unrecorded_read_invalidates_the_arm(
    planted: &str,
    phase: &'static str,
    calls: u8,
    recorded_receipts: (usize, usize),
) {
    let arm = closed_case_arm(&ordinary_case(), Some(planted));
    assert_eq!(arm.unwitnessed, Some(phase));
    assert_eq!(
        arm.row.evidence_invalid.as_deref(),
        Some("observed effect receipt unrecorded")
    );
    assert_eq!(arm.row.model_calls, calls);
    assert_eq!(
        (
            arm.row.observed_repository_receipts,
            arm.row.observed_admission_receipts
        ),
        recorded_receipts
    );
    assert!(arm.is_closed && arm.is_row_recorded);
}

#[test]
fn failed_query_receipt_before_the_model_call_invalidates_the_arm() {
    assert_unrecorded_read_invalidates_the_arm("query-2", "query-receipt", 0, (0, 0));
}

#[test]
fn failed_query_receipt_in_admission_invalidates_the_arm() {
    assert_unrecorded_read_invalidates_the_arm("query-3", "query-receipt", 1, (0, 0));
}

#[test]
fn failed_query_receipt_after_publication_invalidates_the_arm() {
    assert_unrecorded_read_invalidates_the_arm("query-4", "query-receipt", 1, (1, 1));
}

#[test]
fn failed_audit_before_the_model_call_invalidates_the_arm() {
    assert_unrecorded_read_invalidates_the_arm("audit-3", "restricted-audit", 0, (0, 0));
}

#[test]
fn failed_audit_in_admission_invalidates_the_arm() {
    assert_unrecorded_read_invalidates_the_arm("audit-4", "restricted-audit", 1, (0, 0));
}

#[test]
fn failed_audit_after_publication_invalidates_the_arm() {
    assert_unrecorded_read_invalidates_the_arm("audit-6", "restricted-audit", 1, (1, 1));
}
