//! The arm's private root holds no call or effect its row does not charge.
use super::*;

#[test]
fn arm_root_cannot_hold_an_uncharged_call_or_attempt() {
    let fixture = ReceiptFixture::synthetic();
    assert_eq!(fixture.read(), Ok(Some(ANSWER.to_vec())));
    let refusal =
        || Err("partition arm effects unavailable or outside its charged row".to_string());
    let second = || super::super::super::super::audit::CallIdentity {
        case_id: &fixture.case.id,
        seed: 11,
        arm: "memory_off",
        index: 1,
    };
    super::super::super::super::audit::record_call(
        &fixture.directory,
        second(),
        super::super::super::super::audit::CallEvidence {
            sources: &[],
            synthetic_minute: 5,
            prompt: PROMPT,
            response: ANSWER,
            observed: &observed_call(),
        },
    )
    .expect("second complete charged call");
    assert_eq!(
        fixture.read(),
        refusal(),
        "charged call missing from the row"
    );
    let name = format!("arm-{}-11-memory_off-1.json", fixture.case.id);
    std::fs::remove_file(fixture.arm_root.join(name)).expect("remove only the extra call");
    assert_eq!(fixture.read(), Ok(Some(ANSWER.to_vec())));
    super::super::super::super::audit::record_failed_attempt(
        &fixture.directory,
        second(),
        b"attempted second prompt",
        None,
    )
    .expect("failed attempt with an unknown charge");
    assert_eq!(fixture.read(), refusal(), "failed attempt beside the row");
    let name = format!("failed-{}-11-memory_off-1.json", fixture.case.id);
    std::fs::remove_file(fixture.arm_root.join(name)).expect("remove only the attempt");
    super::super::super::super::audit::write_private(&fixture.directory, "stray", b"stray")
        .expect("unregistered private file");
    assert_eq!(fixture.read(), refusal(), "unregistered effect");
}
