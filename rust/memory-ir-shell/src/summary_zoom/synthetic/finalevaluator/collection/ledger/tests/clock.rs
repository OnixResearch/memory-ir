use super::*;

#[test]
fn malformed_source_attestation_clock_rejects_final_ledger() {
    for (field, invalid) in [
        (
            "source_certificate_tag_oid",
            serde_json::json!("c".repeat(39)),
        ),
        (
            "source_certificate_binary_sha256",
            serde_json::json!("g".repeat(64)),
        ),
        (
            "source_build_manifest_sha256",
            serde_json::json!("e".repeat(63)),
        ),
        (
            "source_certificate_cli",
            serde_json::json!("target/cargo/debug/summary-zoom-source-certificate"),
        ),
    ] {
        let fixture = ExternalFixture::new();
        let bytes = super::super::super::super::super::finalgate::read_private(
            &fixture.owner.root,
            "campaign-clock.json",
        )
        .expect("fixture clock bytes");
        let mut clock: serde_json::Value =
            serde_json::from_slice(&bytes).expect("fixture clock metadata");
        clock[field] = invalid;
        fixture.replace_clock(&clock);
        let failure = fixture.verify().err().expect("malformed clock must fail");
        assert_eq!(
            failure, "external FINAL ledger or scope is not supervisor-bound",
            "{field} cannot bless a FINAL ledger"
        );
    }
    for field in ["source_certificate_tag_oid", "source_build_manifest_sha256"] {
        let fixture = ExternalFixture::new();
        let bytes = super::super::super::super::super::finalgate::read_private(
            &fixture.owner.root,
            "campaign-clock.json",
        )
        .expect("fixture clock bytes");
        let mut clock: serde_json::Value =
            serde_json::from_slice(&bytes).expect("fixture clock metadata");
        clock
            .as_object_mut()
            .expect("fixture clock object")
            .remove(field);
        fixture.replace_clock(&clock);
        let failure = fixture
            .verify()
            .err()
            .expect("missing source claim must fail");
        assert_eq!(
            failure, "campaign clock metadata malformed",
            "omitting {field} is not a valid supervisor clock"
        );
    }
}
