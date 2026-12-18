fn control_projection() -> (
    neural_stream_memory_ir_contracts_core::MemoryArtifact<super::ControlPayload>,
    crate::kamacite::model::ProjectionArtifacts<super::ControlPayload>,
) {
    let artifact = super::build_artifact(
        super::VALID_SOURCE,
        neural_stream_memory_ir_contracts_core::ValidTime {
            from: Some(10),
            until: Some(20),
        },
    )
    .expect("control artifact");
    let projection = crate::kamacite::project::encode_artifact(&artifact, super::VALID_SOURCE)
        .expect("control projection");
    (artifact, projection)
}

const fn envelope_schema() -> kamacite_core::PreservesSchema<'static> {
    kamacite_core::PreservesSchema {
        schema_version: crate::kamacite::model::PRESERVES_SCHEMA,
        root_label: crate::kamacite::model::PRESERVES_ROOT_LABEL,
    }
}

/// Each corruption the control claims to refuse, built here independently.
fn claimed_corruptions(genuine: &[u8]) -> Vec<Vec<u8>> {
    let text = kamacite_core::canonicalize_preserves(
        genuine,
        kamacite_core::PreservesSyntax::Packed,
        envelope_schema(),
        crate::kamacite::codec::limits(),
    )
    .expect("the control bytes are canonical")
    .text_projection;
    let mut trailing = genuine.to_vec();
    trailing.push(0);
    let mut corruptions = vec![
        trailing,
        vec![
            0xb0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01,
        ],
    ];
    for (from, to) in [
        ("<Some 10>", "<Some 10 \"x\">"),
        ("30 [] [] [] []", "30 #{} [] [] []"),
        ("<Some 10>", "<Some 11>"),
    ] {
        corruptions.push(
            kamacite_core::canonicalize_preserves(
                text.replacen(from, to, 1).as_bytes(),
                kamacite_core::PreservesSyntax::Text,
                envelope_schema(),
                crate::kamacite::codec::limits(),
            )
            .expect("the edited control text is canonical Preserves")
            .packed_bytes,
        );
    }
    corruptions
}

// The corruption control passes only for a verifier that accepts the genuine
// bytes and refuses what the pinned decoder reads as the control envelope.
#[test]
fn corruption_control_passes_only_for_an_exact_byte_verifier() {
    let (artifact, projection) = control_projection();
    assert!(super::is_corruption_rejected(
        &projection.canonical_preserves,
        |packed| crate::kamacite::project::verify_projection(
            packed,
            &artifact,
            super::VALID_SOURCE
        )
    ));
    let decode_and_compare = |packed: &[u8]| {
        let decoded: crate::kamacite::model::MemoryIrV2Envelope<super::ControlPayload> =
            crate::kamacite::codec::decode_untrusted(
                packed,
                envelope_schema(),
                crate::kamacite::codec::limits(),
            )?;
        if decoded == projection.envelope {
            Ok(())
        } else {
            Err(kamacite_core::PreservesCodecError::TypedContentMismatch.into())
        }
    };
    assert!(!super::is_corruption_rejected(
        &projection.canonical_preserves,
        decode_and_compare
    ));
    assert!(!super::is_corruption_rejected(
        &projection.canonical_preserves,
        |_| Ok(())
    ));
    assert!(!super::is_corruption_rejected(
        &projection.canonical_preserves,
        |_| Err(kamacite_core::PreservesCodecError::TypedContentMismatch.into())
    ));
}

// A verifier that accepts any one claimed corruption fails the corruption control.
#[test]
fn corruption_control_fails_when_any_claimed_corruption_is_accepted() {
    let (artifact, projection) = control_projection();
    let genuine = projection.canonical_preserves.as_slice();
    let verify = |packed: &[u8]| {
        crate::kamacite::project::verify_projection(packed, &artifact, super::VALID_SOURCE)
    };
    for accepted in claimed_corruptions(genuine) {
        assert_ne!(accepted, genuine);
        assert!(verify(&accepted).is_err());
        assert!(!super::is_corruption_rejected(genuine, |packed| {
            if packed == accepted.as_slice() {
                Ok(())
            } else {
                verify(packed)
            }
        }));
    }
}

// The domain control fails when a recorded identity is not the one computed
// from the control's bytes under its own domain.
#[test]
fn domain_control_fails_for_misrecorded_identities() {
    let (_, projection) = control_projection();
    assert!(super::has_distinct_domains(&projection));
    let mut source_domain = projection.clone();
    source_domain.receipt.source_identity.domain = "canonical-value".to_string();
    source_domain.envelope.source.source_identity.domain = "canonical-value".to_string();
    let mut source_algorithm = projection.clone();
    source_algorithm.receipt.source_identity.algorithm = "sha256".to_string();
    source_algorithm.envelope.source.source_identity.algorithm = "sha256".to_string();
    let mut envelope_source = projection.clone();
    envelope_source.envelope.source.source_identity.hex = "00".repeat(32);
    let mut canonical_domain = projection.clone();
    canonical_domain.receipt.canonical_identity.domain = "source".to_string();
    let mut canonical_of_source = projection.clone();
    canonical_of_source.receipt.canonical_identity.hex =
        projection.receipt.source_identity.hex.clone();
    for misrecorded in [
        source_domain,
        source_algorithm,
        envelope_source,
        canonical_domain,
        canonical_of_source,
    ] {
        assert!(!super::has_distinct_domains(&misrecorded));
    }
}
