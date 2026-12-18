use super::*;

const fn id(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

fn reference(
    role: neural_stream_memory_ir_contracts_core::contracts::ReferenceRole,
    family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
    byte: u8,
) -> ArtifactReference {
    ArtifactReference::bind(role, family, id(byte))
}

// Two leaves, spans [0,4) of source 3 and [0,3) of source `second`.
fn two_leaf_candidate(second: u8) -> neural_stream_memory_ir_core::summary_zoom::Candidate {
    let leaf = |child: u8, source: u8, end_bytes: u64, chronology: i64| {
        neural_stream_memory_ir_core::summary_zoom::RawLeaf {
            child: id(child),
            source: id(source),
            start_bytes: 0,
            end_bytes,
            chronology,
        }
    };
    let leaves = vec![leaf(1, 3, 4, 10), leaf(2, second, 3, 11)];
    neural_stream_memory_ir_core::summary_zoom::Candidate {
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(id(20)),
        content: id(21),
        manifest: id(22),
        children: leaves.iter().map(|leaf| leaf.child).collect(),
        leaves,
        from: 10,
        until: 11,
        compiler_version: id(12),
        compiler_config: id(13),
        policy: id(14),
        authority: id(15),
        tests: vec![id(16)],
        known_loss: "details compressed".to_string(),
        uncertainty: "source truth unverified".to_string(),
        generation: None,
    }
}

// Pins that a forged candidate claim names each leaf source once, as
// generation writes and readback requires: two spans of one source forge a
// payload with that source as its only evidence, two distinct sources forge
// one evidence reference each, and both read back through the payload
// decoder.
#[test]
fn forged_payload_names_a_shared_leaf_source_once() {
    use neural_stream_memory_ir_contracts_core::contracts::{ArtifactFamily, ReferenceRole};
    for (second, sources) in [(3, vec![3]), (4, vec![3, 4])] {
        let mut candidate = two_leaf_candidate(second);
        assert_eq!(
            neural_stream_memory_ir_core::summary_zoom::validate_structure(&candidate),
            Ok(())
        );
        let (payload, bytes) =
            forge_payload(&mut candidate, b"forged text").expect("forged candidate payload");
        let mut expected = vec![
            reference(ReferenceRole::Compiler, ArtifactFamily::SymbolicRule, 12),
            reference(ReferenceRole::Policy, ArtifactFamily::SymbolicRule, 14),
        ];
        expected.extend(
            sources
                .into_iter()
                .map(|source| reference(ReferenceRole::Evidence, ArtifactFamily::Episode, source)),
        );
        expected.push(reference(ReferenceRole::Test, ArtifactFamily::Evidence, 16));
        assert_eq!(payload.references(), expected.as_slice(), "source {second}");
        assert!(
            crate::summary_zoom::lineage::codec::decode_payload(&bytes, &candidate).is_ok(),
            "source {second}"
        );
    }
}
