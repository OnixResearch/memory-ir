pub const TENSOR: &[u8] = include_bytes!("tensor.fixture");
pub const TRANSCRIPT: &[u8] = include_bytes!("transcript.fixture");

#[test]
fn unchanged_steel_producer_bytes_decode_without_a_training_claim() {
    let value =
        neural_stream_memory_ir_shell::materialization::scalar::decode(TENSOR, TRANSCRIPT, 200)
            .expect("synthetic format");
    assert_eq!(value.parameters(), &[0.125, -0.0625]);
    assert_eq!(value.trace().observations.len(), 200);
    assert_eq!(value.summary().initial_loss, 0.25);
    assert_eq!(value.summary().last_pre_update_loss, 0.25);
    assert_eq!(value.trace().learning_rate.to_bits(), 0.4_f64.to_bits());
}

#[test]
fn byte_limits_missing_newlines_and_unexpected_suffixes_are_rejected() {
    for bytes in [Vec::new(), vec![b' '; 129]] {
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::scalar::decode(&bytes, TRANSCRIPT, 200)
                .err(),
            Some(neural_stream_memory_ir_shell::materialization::scalar::Error::ByteLimit)
        );
    }
    for bytes in [Vec::new(), vec![b' '; 16_385]] {
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::scalar::decode(TENSOR, &bytes, 200)
                .err(),
            Some(neural_stream_memory_ir_shell::materialization::scalar::Error::ByteLimit)
        );
    }
    for role in 0..2 {
        for suffix in [b"trailing\n".as_slice(), b"\n", b"\r\n", b"\xff\n"] {
            let mut pair = [TENSOR.to_vec(), TRANSCRIPT.to_vec()];
            pair[role].extend_from_slice(suffix);
            assert!(
                neural_stream_memory_ir_shell::materialization::scalar::decode(
                    &pair[0], &pair[1], 200
                )
                .is_err()
            );
        }
        let mut pair = [TENSOR.to_vec(), TRANSCRIPT.to_vec()];
        pair[role].pop();
        assert!(
            neural_stream_memory_ir_shell::materialization::scalar::decode(&pair[0], &pair[1], 200)
                .is_err()
        );
    }
}

#[test]
fn version_dtype_shape_order_and_parameter_count_are_closed() {
    let original = std::str::from_utf8(TENSOR).expect("fixture ASCII");
    for (from, to) in [
        ("TENSOR_V1", "TENSOR_V2"),
        ("binary64-decimal", "binary32-decimal"),
        ("shape=2", "shape=3"),
        ("weight,bias", "bias,weight"),
        ("0.125\n-0.0625\n", "0.125\n"),
        ("0.125", "NaN"),
        ("0.125", "1/8"),
        ("0.125", " 0.125"),
        ("0.125", "0.125\n0.125"),
    ] {
        let changed = original.replace(from, to);
        assert_ne!(changed, original);
        assert!(
            neural_stream_memory_ir_shell::materialization::scalar::decode(
                changed.as_bytes(),
                TRANSCRIPT,
                200
            )
            .is_err()
        );
    }
}

#[test]
fn nonfinite_and_out_of_range_numbers_reach_the_domain_referee() {
    for replacement in ["1e999", "-1e999", "1000001.0"] {
        let tensor = std::str::from_utf8(TENSOR)
            .expect("ASCII")
            .replace("0.125", replacement);
        assert_eq!(
            neural_stream_memory_ir_shell::materialization::scalar::decode(
                tensor.as_bytes(),
                TRANSCRIPT,
                200
            )
            .err(),
            Some(
                neural_stream_memory_ir_shell::materialization::scalar::Error::Domain(
                    neural_stream_memory_ir_core::materialization::scalar::Error::Tensor
                )
            )
        );
    }
    let transcript = std::str::from_utf8(TRANSCRIPT)
        .expect("ASCII")
        .replace("99 0.25 0.0\n", "99 0.25 0.000001\n");
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::scalar::decode(
            TENSOR,
            transcript.as_bytes(),
            200
        )
        .err(),
        Some(
            neural_stream_memory_ir_shell::materialization::scalar::Error::Domain(
                neural_stream_memory_ir_core::materialization::scalar::Error::Referee
            )
        )
    );
}

#[test]
fn step_order_duplicates_and_recipe_drift_are_not_ignored() {
    let original = std::str::from_utf8(TRANSCRIPT).expect("ASCII");
    for (from, to) in [
        ("completed=1", "completed=0"),
        ("completed=1", "completed=true"),
        ("steps=200", "steps=199"),
        ("samples=32", "samples=31"),
        ("rate=0.4", "rate=0.1"),
        ("rate=0.4", "rate=0.4\nrate=0.4"),
        ("99 0.25 0.0\n", "98 0.25 0.0\n"),
        ("99 0.25 0.0\n", ""),
        ("99 0.25 0.0\n", "99  0.25 0.0\n"),
        ("99 0.25 0.0\n", "99 0.25 0.0 extra\n"),
    ] {
        let changed = original.replace(from, to);
        assert_ne!(changed, original);
        assert!(
            neural_stream_memory_ir_shell::materialization::scalar::decode(
                TENSOR,
                changed.as_bytes(),
                200
            )
            .is_err()
        );
    }
    assert_eq!(
        neural_stream_memory_ir_shell::materialization::scalar::decode(TENSOR, TRANSCRIPT, 199)
            .err(),
        Some(
            neural_stream_memory_ir_shell::materialization::scalar::Error::Domain(
                neural_stream_memory_ir_core::materialization::scalar::Error::ResourceLimit
            )
        )
    );
}

#[test]
fn negative_zero_and_binary64_precision_are_not_silently_coerced() {
    let tensor = std::str::from_utf8(TENSOR)
        .expect("ASCII")
        .replace("0.125", "0.12345678901234568")
        .replace("-0.0625", "-0.0");
    let decoded = neural_stream_memory_ir_shell::materialization::scalar::decode(
        tensor.as_bytes(),
        TRANSCRIPT,
        200,
    )
    .expect("finite decimal");
    assert_eq!(
        decoded.parameters()[0].to_bits(),
        0.123_456_789_012_345_68_f64.to_bits()
    );
    assert_eq!(decoded.parameters()[1].to_bits(), (-0.0_f64).to_bits());
}
