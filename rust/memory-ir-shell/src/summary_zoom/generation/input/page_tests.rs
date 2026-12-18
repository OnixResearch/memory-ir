type Identity = neural_stream_memory_ir_contracts_core::ContentIdentity;
type Candidate = neural_stream_memory_ir_core::summary_zoom::Candidate;

fn id(byte: u8) -> Identity {
    Identity::from_digest([byte; 32])
}

fn candidate(start_bytes: u64, end_bytes: u64) -> Candidate {
    Candidate {
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(id(1)),
        content: id(2),
        manifest: id(3),
        children: vec![id(4)],
        leaves: vec![neural_stream_memory_ir_core::summary_zoom::RawLeaf {
            child: id(4),
            source: id(5),
            start_bytes,
            end_bytes,
            chronology: 1,
        }],
        from: 1,
        until: 1,
        compiler_version: id(6),
        compiler_config: id(7),
        policy: id(8),
        authority: id(9),
        tests: vec![id(10)],
        known_loss: "known loss".to_owned(),
        uncertainty: "uncertainty remains".to_owned(),
        generation: None,
    }
}

// Pins the one-byte span length for a valid nonzero source offset.
#[test]
fn preflight_lengths_subtracts_start_from_end() {
    let start =
        u64::try_from(neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES / 2)
            .expect("byte limit fits u64");
    let template = neural_stream_memory_ir_core::summary_zoom::generation::Template {
        framing: neural_stream_memory_ir_core::summary_zoom::generation::Framing::Verbatim,
        prefix: Vec::new(),
        separator: Vec::new(),
        suffix: Vec::new(),
    };
    assert!(super::preflight_lengths(&candidate(start, start + 1), &template).is_ok());
}

// Pins the inclusive per-span byte limit enforced before any source read.
#[test]
fn preflight_lengths_accepts_exact_span_limit() {
    let template = neural_stream_memory_ir_core::summary_zoom::generation::Template {
        framing: neural_stream_memory_ir_core::summary_zoom::generation::Framing::Verbatim,
        prefix: Vec::new(),
        separator: Vec::new(),
        suffix: Vec::new(),
    };
    let end = u64::try_from(neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES)
        .expect("byte limit fits u64");
    assert!(super::preflight_lengths(&candidate(0, end), &template).is_ok());
}
