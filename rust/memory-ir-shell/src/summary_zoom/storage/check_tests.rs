use super::*;
use crate::summary_zoom::storage::tests;

// Rule: lineage-only candidates without a generation record need no generation proof.
#[test]
fn generation_absence_is_accepted() {
    let case = tests::case_for_source(b"alpha");
    let sources = tests::entries(&case);
    let fixture = tests::fixture(&case, &sources);
    verify_generation(&fixture, &case.candidate, &case.wire)
        .expect("lineage-only candidates do not require generation proof");
}

// Rule: generation record hashes are independently rechecked before export.
#[test]
fn generation_record_hashes_are_rechecked() {
    let case = tests::generated_case(
        b"alpha".to_vec(),
        |record| record.input_identity = tests::identity(b"stale rendered input identity"),
        |_, _| {},
    );
    let sources = tests::entries(&case);
    let fixture = tests::fixture(&case, &sources);
    tests::assert_invalid(verify_generation(&fixture, &case.candidate, &case.wire));
}

// Rule: generated summary payload content equals the recorded model output bytes.
#[test]
fn generation_record_output_must_match_payload() {
    let case = tests::generated_case(
        b"alpha".to_vec(),
        |_| {},
        |_, wire| wire.content = "different summary claim".to_string(),
    );
    let sources = tests::entries(&case);
    let fixture = tests::fixture(&case, &sources);
    tests::assert_invalid(verify_generation(&fixture, &case.candidate, &case.wire));
}

// Rule: the recorded model input is the exact rendering of authorized source spans.
#[test]
fn generation_record_render_must_match_source_spans() {
    let case = tests::generated_case(
        b"alpha".to_vec(),
        |record| {
            record.rendered_input.push(b'!');
            record.input_identity = tests::identity(&record.rendered_input);
        },
        |_, _| {},
    );
    let sources = tests::entries(&case);
    let fixture = tests::fixture(&case, &sources);
    tests::assert_invalid(verify_generation(&fixture, &case.candidate, &case.wire));
}
