fn evidence_projection() -> crate::kamacite::families::PayloadProjectionArtifacts {
    let payloads = super::sample::all_payloads().expect("fixture payloads");
    crate::kamacite::families::project_payload(&payloads[0], super::sample::identity(50))
        .expect("evidence projection")
}

// The JSON row holds only when each identity names its own bytes: the canonical
// identity the packed Preserves bytes, as the receipt records it, and the
// inspection identity the exact JSON bytes.
#[test]
fn json_row_requires_each_identity_to_name_its_own_bytes() {
    assert!(super::run::is_json_noncanonical(&evidence_projection()));
    let mut canonical_from_json = evidence_projection();
    canonical_from_json.canonical_identity =
        kamacite_core::CanonicalValueIdentity::compute(&canonical_from_json.inspection_json);
    canonical_from_json.receipt.canonical_identity.hex = canonical_from_json
        .canonical_identity
        .to_wire()
        .hex
        .as_str()
        .to_string();
    let mut receipt_domain = evidence_projection();
    receipt_domain.receipt.canonical_identity.domain = "projection".to_string();
    let mut receipt_algorithm = evidence_projection();
    receipt_algorithm.receipt.canonical_identity.algorithm = "sha256".to_string();
    let mut receipt_digest = evidence_projection();
    receipt_digest.receipt.canonical_identity.hex = blake3::hash(&receipt_digest.inspection_json)
        .to_hex()
        .to_string();
    let mut inspection_of_preserves = evidence_projection();
    inspection_of_preserves.inspection_identity =
        kamacite_core::ProjectionIdentity::compute(&inspection_of_preserves.canonical_preserves);
    for tampered in [
        canonical_from_json,
        receipt_domain,
        receipt_algorithm,
        receipt_digest,
        inspection_of_preserves,
    ] {
        assert!(!super::run::is_json_noncanonical(&tampered));
    }
}

// The verdict needs every payload family exactly once, by label, in any order.
#[test]
fn fixture_verdict_requires_each_family_exactly_once() {
    let output = super::run::evaluate().expect("payload fixture");
    let passes = |rows: &[super::model::FamilyFixtureRow]| {
        super::run::fixture_passes(rows, &output.compatibility, &output.migration)
    };
    assert!(passes(&output.families));
    let mut reversed = output.families.clone();
    reversed.reverse();
    assert!(passes(&reversed));
    let mut latent_replaced = output.families.clone();
    latent_replaced[13] = output.families[0].clone();
    let mut extra = output.families.clone();
    extra.push(output.families[0].clone());
    for rows in [
        vec![output.families[0].clone(); 14],
        latent_replaced,
        extra,
        output.families[..13].to_vec(),
    ] {
        assert!(!passes(&rows));
    }
}
