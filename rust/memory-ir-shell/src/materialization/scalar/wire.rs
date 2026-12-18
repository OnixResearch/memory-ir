/// Maximum complete scalar tensor encoding, including its version header.
pub const TENSOR_LIMIT_BYTES: usize = 128;
/// Maximum complete ordered transcript encoding, including its version header.
pub const TRANSCRIPT_LIMIT_BYTES: usize = 16_384;

pub(super) const TENSOR_HEADER: &str =
    "NEURAL_SCALAR_TENSOR_V1\nbinary64-decimal\nshape=2\nweight,bias\n";
pub(super) const TRANSCRIPT_HEADER: &str = "NEURAL_SCALAR_TRANSCRIPT_V1\n";

/// Byte, syntax, numerical, and lineage failures remain separate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// An empty or excessive buffer exceeds the complete-record contract.
    ByteLimit,
    /// Wrong version, dtype, shape, order, syntax, or missing/extra data.
    Wire,
    /// Complete plan identity differs from acquired content evidence.
    Binding,
    /// The training request declares another tensor or transcript schema.
    OutputContract,
    /// The deterministic scalar policy rejects decoded observations.
    Domain(neural_stream_memory_ir_core::materialization::scalar::Error),
}

pub(super) fn text(bytes: &[u8], limit_bytes: usize) -> Result<&str, Error> {
    assert!(limit_bytes > 0);
    if bytes.is_empty() || bytes.len() > limit_bytes {
        return Err(Error::ByteLimit);
    }
    let value = std::str::from_utf8(bytes).map_err(|_| Error::Wire)?;
    if !value.is_ascii() || value.contains('\r') || !value.ends_with('\n') {
        return Err(Error::Wire);
    }
    assert!(!value.is_empty());
    Ok(value)
}

pub(super) fn number(value: &str) -> Result<f64, Error> {
    // Closed decimal tokens. Overflow becomes a non-finite domain observation.
    if value.is_empty()
        || value.len() > 32
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b'.' | b'e' | b'E'))
    {
        return Err(Error::Wire);
    }
    value.parse().map_err(|_| Error::Wire)
}

fn field<'a>(lines: &mut std::str::Lines<'a>, prefix: &str) -> Result<&'a str, Error> {
    lines
        .next()
        .and_then(|line| line.strip_prefix(prefix))
        .ok_or(Error::Wire)
}

pub(super) fn tensor(value: &str) -> Result<[f64; 2], Error> {
    let mut lines = value
        .strip_prefix(TENSOR_HEADER)
        .ok_or(Error::Wire)?
        .lines();
    let parameters = [
        number(lines.next().ok_or(Error::Wire)?)?,
        number(lines.next().ok_or(Error::Wire)?)?,
    ];
    if lines.next().is_some() {
        return Err(Error::Wire);
    }
    assert_eq!(parameters.len(), 2);
    Ok(parameters)
}

pub(super) fn transcript(
    value: &str,
) -> Result<neural_stream_memory_ir_core::materialization::scalar::Trace, Error> {
    let mut lines = value
        .strip_prefix(TRANSCRIPT_HEADER)
        .ok_or(Error::Wire)?
        .lines();
    let is_completed = match field(&mut lines, "completed=")? {
        "1" => true,
        "0" => false,
        _ => return Err(Error::Wire),
    };
    let step_count = field(&mut lines, "steps=")?
        .parse()
        .map_err(|_| Error::Wire)?;
    let sample_count = field(&mut lines, "samples=")?
        .parse()
        .map_err(|_| Error::Wire)?;
    let learning_rate = number(field(&mut lines, "rate=")?)?;
    let mut observations =
        Vec::with_capacity(neural_stream_memory_ir_core::materialization::scalar::STEP_COUNT);
    for (ordinal, line) in lines.enumerate() {
        if ordinal >= neural_stream_memory_ir_core::materialization::scalar::STEP_COUNT {
            return Err(Error::Wire);
        }
        let mut parts = line.split(' ');
        let index: usize = parts
            .next()
            .ok_or(Error::Wire)?
            .parse()
            .map_err(|_| Error::Wire)?;
        let loss = number(parts.next().ok_or(Error::Wire)?)?;
        let gradient_error = number(parts.next().ok_or(Error::Wire)?)?;
        if index != ordinal || parts.next().is_some() {
            return Err(Error::Wire);
        }
        assert_eq!(index, observations.len());
        observations.push(
            neural_stream_memory_ir_core::materialization::scalar::Step {
                loss,
                gradient_error,
            },
        );
    }
    assert!(
        observations.len() <= neural_stream_memory_ir_core::materialization::scalar::STEP_COUNT
    );
    Ok(
        neural_stream_memory_ir_core::materialization::scalar::Trace {
            is_completed,
            step_count,
            sample_count,
            learning_rate,
            observations,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::Error;

    // Pins inclusive tensor and transcript byte limits.
    #[test]
    fn text_limits_accept_exactly_the_declared_bytes() {
        let tensor = {
            let mut bytes = vec![b'a'; 128];
            bytes[127] = b'\n';
            bytes
        };
        assert_eq!(
            super::text(&tensor, super::super::TENSOR_LIMIT_BYTES)
                .unwrap()
                .len(),
            128
        );
        let mut tensor_too_long = vec![b'a'; 129];
        tensor_too_long[128] = b'\n';
        assert_eq!(
            super::text(&tensor_too_long, super::super::TENSOR_LIMIT_BYTES),
            Err(Error::ByteLimit)
        );

        let mut transcript = vec![b'a'; 16_384];
        transcript[16_383] = b'\n';
        assert_eq!(
            super::text(&transcript, super::super::TRANSCRIPT_LIMIT_BYTES)
                .unwrap()
                .len(),
            16_384
        );
        let mut transcript_too_long = vec![b'a'; 16_385];
        transcript_too_long[16_384] = b'\n';
        assert_eq!(
            super::text(&transcript_too_long, super::super::TRANSCRIPT_LIMIT_BYTES),
            Err(Error::ByteLimit)
        );
    }

    // Pins the ASCII, carriage-return, and exact wire-error rules.
    #[test]
    fn text_rejects_non_ascii_and_carriage_returns_as_wire_errors() {
        assert_eq!(super::text("é\n".as_bytes(), 16), Err(Error::Wire));
        assert_eq!(super::text(b"record\r\n", 16), Err(Error::Wire));
    }

    // Pins the closed decimal token grammar and its inclusive 32-byte bound.
    #[test]
    fn decimal_tokens_keep_exact_syntax_and_length_errors() {
        assert_eq!(super::number(""), Err(Error::Wire));
        assert_eq!(super::number("NaN"), Err(Error::Wire));
        assert_eq!(super::number(&format!("1.{}", "0".repeat(30))), Ok(1.0));
        assert_eq!(
            super::number(&format!("1.{}", "0".repeat(31))),
            Err(Error::Wire)
        );
        assert_eq!(super::number("+1"), Ok(1.0));
        assert_eq!(super::number("1E2"), Ok(100.0));
    }

    // Pins rejection of extra tensor fields as a wire error.
    #[test]
    fn tensor_rejects_extra_parameters_as_wire_errors() {
        let value = format!("{}0\n0\nextra\n", super::TENSOR_HEADER);
        assert_eq!(super::tensor(&value), Err(Error::Wire));
    }

    // Pins the closed completion marker as a wire error.
    #[test]
    fn transcript_rejects_unknown_completion_as_wire_error() {
        let value = format!(
            "{}completed=2\nsteps=0\nsamples=1\nrate=0.4\n",
            super::TRANSCRIPT_HEADER
        );
        assert_eq!(super::transcript(&value), Err(Error::Wire));
    }

    // Pins the exact transcript step ceiling and its wire-error variant.
    #[test]
    fn transcript_rejects_one_step_beyond_the_ceiling() {
        let mut value = format!(
            "{}completed=1\nsteps=200\nsamples=1\nrate=0.4\n",
            super::TRANSCRIPT_HEADER
        );
        for index in 0..=neural_stream_memory_ir_core::materialization::scalar::STEP_COUNT {
            value.push_str(&format!("{index} 0.25 0.0\n"));
        }
        assert_eq!(super::transcript(&value), Err(Error::Wire));
    }

    // Pins rejection of reordered transcript indices as a wire error.
    #[test]
    fn transcript_rejects_a_validly_shaped_wrong_index_as_wire_error() {
        let value = format!(
            "{}completed=1\nsteps=1\nsamples=1\nrate=0.4\n1 0.25 0.0\n",
            super::TRANSCRIPT_HEADER
        );
        assert_eq!(super::transcript(&value), Err(Error::Wire));
    }
}
