//! Bounded fixture inputs: pilot parsing and row-admission rejection checks.

/// Admitted evaluation partition of one held-out cohort.
pub type Partition = neural_stream_memory_ir_core::materialization::evaluation::Partition;
/// One frozen pilot row.
pub type FrozenRow = neural_stream_memory_ir_core::materialization::evaluation::CohortRow;
/// One admitted training row.
pub type Retained = neural_stream_memory_ir_core::materialization::evaluation::Retained;
/// Ordered cohorts with their admitted partitions.
pub type Cohorts = Vec<(Partition, Vec<FrozenRow>)>;

/// One parsed held-out row plus the admitted explicit-memory answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NearestRow {
    /// Partition this row belongs to.
    pub partition: Partition,
    /// Frozen family of the held-out row.
    pub family: u8,
    /// Frozen magnitude offset index of the held-out row.
    pub step_index: u64,
    /// Label of the admitted nearest retained training row.
    pub is_positive_answer: bool,
}

/// Every bounded row observed in one pilot export.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PilotRows {
    /// Ordered training rows.
    pub training: Vec<Retained>,
    /// Ordered held-out cohorts, development then selection then final.
    pub cohorts: Cohorts,
    /// Admitted explicit-memory answers for every held-out row.
    pub nearest: Vec<NearestRow>,
    /// Producer-reported complete tensor byte count.
    pub tensor_bytes: Option<u64>,
    /// Producer-reported complete transcript byte count.
    pub transcript_bytes: Option<u64>,
}

/// First line of every export the frozen producer writes.
const PILOT_HEADER: &str = "NEURAL_SCALAR_PILOT_V1";
/// Line between the held-out rows and their explicit-memory answers.
const NEAREST_HEADER: &str = "NEAREST";
/// Last line of every complete export.
const PILOT_TRAILER: &str =
    "SCALAR_PILOT_WRITTEN execution_authentication=external promotion=denied";
/// Training rows in one export: every frozen training family, in order.
const TRAINING_ROWS: usize =
    neural_stream_memory_ir_core::materialization::evaluation::TRAINING_FAMILIES
        .len()
        .saturating_mul(neural_stream_memory_ir_core::materialization::evaluation::ROWS_PER_FAMILY);

const fn parse_error() -> super::Failure {
    super::Failure::Input
}

/// One decimal integer as the producer writes it: digits, no sign or leading zero.
fn integer(token: Option<&str>) -> Result<u64, super::Failure> {
    let token = token.ok_or_else(parse_error)?;
    let is_decimal = !token.is_empty()
        && token.bytes().all(|byte| byte.is_ascii_digit())
        && (token == "0" || !token.starts_with('0'));
    if !is_decimal {
        return Err(parse_error());
    }
    token.parse::<u64>().map_err(|_error| parse_error())
}

/// One frozen family identity.
fn family(token: Option<&str>) -> Result<u8, super::Failure> {
    u8::try_from(integer(token)?).map_err(|_error| parse_error())
}

/// One frozen magnitude offset, one through the offsets of one sign.
fn offset(token: Option<&str>) -> Result<u64, super::Failure> {
    let value = integer(token)?;
    let last =
        u64::from(neural_stream_memory_ir_core::materialization::evaluation::OFFSETS_PER_SIGN);
    if value == 0 || value > last {
        return Err(parse_error());
    }
    Ok(value)
}

/// One finite decimal scalar: an optional minus sign, digits, a point, and
/// digits; no exponent, infinity, or not-a-number. The digits are not compared
/// with the producer's spelling: a respelled scalar of the same value parses
/// and changes only the export's bytes, and so its dataset identity.
fn scalar(token: Option<&str>) -> Result<f64, super::Failure> {
    let token = token.ok_or_else(parse_error)?;
    let unsigned = token.strip_prefix('-').unwrap_or(token);
    let Some((whole, fraction)) = unsigned.split_once('.') else {
        return Err(parse_error());
    };
    let is_decimal = [whole, fraction]
        .iter()
        .all(|digits| !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()));
    if !is_decimal {
        return Err(parse_error());
    }
    let value = token.parse::<f64>().map_err(|_error| parse_error())?;
    if !value.is_finite() {
        return Err(parse_error());
    }
    Ok(value)
}

/// One frozen label, spelled exactly as the producer writes it.
fn label(token: Option<&str>) -> Result<bool, super::Failure> {
    match token {
        Some("1.0") => Ok(true),
        Some("0.0") => Ok(false),
        _ => Err(parse_error()),
    }
}

/// Require one exact line or token.
fn exact(value: Option<&str>, expected: &str) -> Result<(), super::Failure> {
    if value == Some(expected) {
        Ok(())
    } else {
        Err(parse_error())
    }
}

/// Read one training or held-out row: section label, family, offset, scalar
/// and label, separated by single spaces, and nothing else.
fn read_row(line: Option<&str>, section: &str) -> Result<FrozenRow, super::Failure> {
    let mut parts = line.ok_or_else(parse_error)?.split(' ');
    exact(parts.next(), section)?;
    let row = FrozenRow {
        family: family(parts.next())?,
        offset: neural_stream_memory_ir_contracts_core::ItemCount::from_items(offset(
            parts.next(),
        )?),
        scalar: scalar(parts.next())?,
        positive_label: label(parts.next())?,
    };
    if parts.next().is_some() {
        return Err(parse_error());
    }
    debug_assert!(row.scalar.is_finite());
    Ok(row)
}

/// Read a fixed number of rows of one section.
fn read_rows<'a>(
    lines: &mut impl Iterator<Item = &'a str>,
    section: &str,
    count: usize,
) -> Result<Vec<FrozenRow>, super::Failure> {
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        rows.push(read_row(lines.next(), section)?);
    }
    Ok(rows)
}

/// Read the explicit-memory answer for one held-out row. It names that row's
/// partition, family and offset, in the row's order, and the label of the
/// nearest retained training row.
fn read_answer(
    line: Option<&str>,
    section: &str,
    partition: Partition,
    held_out: &FrozenRow,
    training: &[Retained],
) -> Result<NearestRow, super::Failure> {
    let mut parts = line.ok_or_else(parse_error)?.split(' ');
    exact(parts.next(), section)?;
    let entry = NearestRow {
        partition,
        family: family(parts.next())?,
        step_index: offset(parts.next())?,
        is_positive_answer: label(parts.next())?,
    };
    let nearest = neural_stream_memory_ir_core::materialization::evaluation::nearest_retained(
        training,
        held_out.scalar,
    )
    .map_err(|_error| parse_error())?;
    if parts.next().is_some()
        || entry.family != held_out.family
        || entry.step_index != held_out.offset.items()
        || entry.is_positive_answer != nearest.positive_label
    {
        return Err(parse_error());
    }
    debug_assert!(entry.step_index <= 4);
    Ok(entry)
}

/// Read one reported product byte count line.
fn read_size(line: Option<&str>, name: &str) -> Result<u64, super::Failure> {
    let mut parts = line.ok_or_else(parse_error)?.split(' ');
    exact(parts.next(), name)?;
    let value = integer(parts.next())?;
    if parts.next().is_some() {
        return Err(parse_error());
    }
    Ok(value)
}

/// Parse the complete bounded pilot export, accepting only the frozen
/// producer's line grammar: the header, the training rows, the development,
/// selection and final rows, the NEAREST section answering each held-out row
/// in order with its nearest retained label, one tensor and one transcript
/// byte count, and the trailer, each line ending in a newline. Anything else
/// is `Failure::Input`. Scalars are checked for shape and finiteness only.
pub fn parse_pilot(text: &str) -> Result<PilotRows, super::Failure> {
    let mut lines = text.strip_suffix('\n').ok_or_else(parse_error)?.split('\n');
    exact(lines.next(), PILOT_HEADER)?;
    let training = read_rows(&mut lines, "training", TRAINING_ROWS)?;
    let mut cohorts = Vec::with_capacity(super::report::PARTITIONS.len());
    for (section, partition) in super::report::PARTITIONS {
        let rows = read_rows(
            &mut lines,
            section,
            neural_stream_memory_ir_core::materialization::evaluation::ROW_COUNT,
        )?;
        cohorts.push((partition, rows));
    }
    exact(lines.next(), NEAREST_HEADER)?;
    let mut nearest = Vec::with_capacity(
        cohorts
            .len()
            .saturating_mul(neural_stream_memory_ir_core::materialization::evaluation::ROW_COUNT),
    );
    for ((section, _partition), (partition, rows)) in super::report::PARTITIONS.iter().zip(&cohorts)
    {
        for held_out in rows {
            nearest.push(read_answer(
                lines.next(),
                section,
                *partition,
                held_out,
                &training,
            )?);
        }
    }
    let tensor_bytes = read_size(lines.next(), "tensor-bytes")?;
    let transcript_bytes = read_size(lines.next(), "transcript-bytes")?;
    exact(lines.next(), PILOT_TRAILER)?;
    if lines.next().is_some() {
        return Err(parse_error());
    }
    debug_assert_eq!(training.len(), TRAINING_ROWS);
    debug_assert_eq!(nearest.len(), 48);
    Ok(PilotRows {
        training,
        cohorts,
        nearest,
        tensor_bytes: Some(tensor_bytes),
        transcript_bytes: Some(transcript_bytes),
    })
}

/// Whether a changed corpus row is refused.
pub fn rejects_dataset(rows: &[Retained]) -> bool {
    neural_stream_memory_ir_core::materialization::evaluation::admit_dataset(rows).is_err()
}

/// Whether a changed held-out cohort is refused.
pub fn rejects_cohort(partition: Partition, rows: &[FrozenRow]) -> bool {
    neural_stream_memory_ir_core::materialization::evaluation::admit_cohort(partition, rows)
        .is_err()
}

/// Whether an unknown partition is refused.
pub fn rejects_partition(partition: Partition) -> bool {
    neural_stream_memory_ir_core::materialization::evaluation::frozen_cohort(partition).is_err()
}

/// Whether one complete product pair is refused after a textual change.
pub fn rejects_products(tensor: &[u8], transcript: &[u8]) -> bool {
    super::super::scalar::decode(tensor, transcript, 200).is_err()
}

mod checks;
pub use checks::{corruption_controls, write_control};

#[cfg(test)]
mod offset_tests {
    //! The offset bound the mutation sweep found unpinned: an offset is one
    //! through `OFFSETS_PER_SIGN`, never zero and never above it.

    #[test]
    fn an_offset_is_one_through_the_per_sign_maximum() {
        let last =
            u64::from(neural_stream_memory_ir_core::materialization::evaluation::OFFSETS_PER_SIGN);
        assert_eq!(super::offset(Some("1")), Ok(1));
        assert_eq!(super::offset(Some(&last.to_string())), Ok(last));
        for refused in ["0", &(last + 1).to_string()] {
            assert!(
                super::offset(Some(refused)).is_err(),
                "offset {refused} was accepted"
            );
        }
        assert!(super::offset(None).is_err());
    }
}
