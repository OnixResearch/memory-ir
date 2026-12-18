//! Frozen training corpus, held-out cohorts, and the explicit-memory lookup.
//!
//! Every frozen row is generated once, from one magnitude rule, so admission
//! compares a supplied row against the canonical row instead of recomputing
//! index arithmetic that could silently drift from the admitted corpus.

/// One frozen scalar row: a stratum, an offset, its signed scalar, and a label.
///
/// Training rows and held-out rows share this shape. The two names below record
/// which role a value plays; neither carries authority.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrozenRow {
    /// Frozen family stratum.
    pub family: u8,
    /// Magnitude offset within the stratum, one through four.
    pub offset: neural_stream_memory_ir_contracts_core::ItemCount,
    /// Signed frozen input scalar.
    pub scalar: f64,
    /// Frozen target label, kept away from every arm before prediction.
    pub positive_label: bool,
}

/// One retained training scalar, family-major, negative offsets first.
pub type Retained = FrozenRow;

/// One held-out evaluation row from the frozen magnitude rule.
pub type CohortRow = FrozenRow;

/// Two frozen families of eight ordered held-out rows.
#[derive(Clone, Debug, PartialEq)]
pub struct Cohort {
    partition: super::Partition,
    rows: alloc::vec::Vec<FrozenRow>,
}

impl Cohort {
    /// Partition actually validated.
    #[must_use]
    pub const fn partition(&self) -> super::Partition {
        self.partition
    }

    /// Ordered rows; retaining them grants no outcome access.
    #[must_use]
    pub fn rows(&self) -> &[FrozenRow] {
        &self.rows
    }
}

/// Frozen signed magnitude for one stratum offset: `(8f + j) / 80`.
///
/// An offset outside one through [`super::OFFSETS_PER_SIGN`] is not an admitted
/// row, so this returns a non-finite value instead of a magnitude that could be
/// mistaken for frozen.
#[must_use]
pub fn frozen_magnitude(
    family: u8,
    offset: neural_stream_memory_ir_contracts_core::ItemCount,
) -> f64 {
    let Ok(step) = u32::try_from(offset.items()) else {
        return f64::NAN;
    };
    if step == 0 || step > super::OFFSETS_PER_SIGN {
        return f64::NAN;
    }
    let index = u32::from(family)
        .saturating_mul(super::OFFSET_STRIDE)
        .saturating_add(step);
    f64::from(index) / super::MAGNITUDE_DENOMINATOR
}

/// Frozen signed offsets per family, in admission order.
const SIGNED_OFFSETS: [u64; 4] = [1, 2, 3, 4];

/// Generate the frozen rows for one family list, negative offsets first.
///
/// This is the one generator of frozen rows: the stored corpus and cohorts and
/// the allocation-free corpus check all read it.
fn frozen_rows(families: &[u8]) -> impl Iterator<Item = FrozenRow> + '_ {
    families.iter().copied().flat_map(|family| {
        [true, false].into_iter().flat_map(move |is_negative| {
            SIGNED_OFFSETS.into_iter().map(move |offset_items| {
                let offset =
                    neural_stream_memory_ir_contracts_core::ItemCount::from_items(offset_items);
                let magnitude = frozen_magnitude(family, offset);
                FrozenRow {
                    family,
                    offset,
                    scalar: if is_negative { -magnitude } else { magnitude },
                    positive_label: !is_negative,
                }
            })
        })
    })
}

/// Build the frozen rows for one family list, negative offsets first.
fn family_rows(families: &[u8]) -> alloc::vec::Vec<FrozenRow> {
    let mut rows =
        alloc::vec::Vec::with_capacity(families.len().saturating_mul(super::ROWS_PER_FAMILY));
    rows.extend(frozen_rows(families));
    assert!(!rows.is_empty());
    debug_assert_eq!(
        rows.len(),
        families.len().saturating_mul(super::ROWS_PER_FAMILY)
    );
    debug_assert!(rows.iter().all(|row| row.scalar.is_finite()));
    rows
}

/// Frozen training corpus. Every entry is derived from the one magnitude rule.
#[must_use]
pub fn training_corpus() -> alloc::vec::Vec<FrozenRow> {
    let corpus = family_rows(&super::TRAINING_FAMILIES);
    debug_assert_eq!(corpus.len(), 32);
    debug_assert!(!corpus.iter().any(|row| row.scalar == 0.0));
    corpus
}

/// Frozen held-out cohort for one admitted partition.
///
/// Generating a partition is not permission to read its labels: the shell still
/// enforces the source and selection freeze before final inference.
pub fn frozen_cohort(partition: super::Partition) -> Result<Cohort, super::Error> {
    let families = partition.families().ok_or(super::Error::Cohort)?;
    let rows = family_rows(&families);
    admit_cohort(partition, &rows)
}

/// Admit a generated or injected cohort against the canonical frozen cohort.
pub fn admit_cohort(
    partition: super::Partition,
    rows: &[FrozenRow],
) -> Result<Cohort, super::Error> {
    if rows.len() != super::ROW_COUNT {
        return Err(super::Error::RowCount);
    }
    let families = partition.families().ok_or(super::Error::Cohort)?;
    let canonical = family_rows(&families);
    assert_eq!(canonical.len(), super::ROW_COUNT);
    for (observed, expected) in rows.iter().zip(&canonical) {
        if !is_same_frozen_row(observed, expected) {
            return Err(super::Error::Cohort);
        }
        if !is_same_frozen_magnitude(observed, expected) {
            return Err(super::Error::Magnitude);
        }
    }
    debug_assert_eq!(rows.len(), canonical.len());
    Ok(Cohort {
        partition,
        rows: rows.to_vec(),
    })
}

/// Admit one injected training corpus against the canonical frozen corpus.
pub fn admit_dataset(rows: &[FrozenRow]) -> Result<alloc::vec::Vec<FrozenRow>, super::Error> {
    check_dataset(rows)?;
    Ok(rows.to_vec())
}

/// Compare a training corpus with the canonical frozen corpus row by row,
/// without allocating, so the lookup refuses exactly what admission refuses.
fn check_dataset(rows: &[FrozenRow]) -> Result<(), super::Error> {
    let families = &super::TRAINING_FAMILIES;
    if rows.len() != families.len().saturating_mul(super::ROWS_PER_FAMILY) {
        return Err(super::Error::RowCount);
    }
    for (observed, expected) in rows.iter().zip(frozen_rows(families)) {
        if !is_same_frozen_row(observed, &expected) {
            return Err(super::Error::Cohort);
        }
        if !is_same_frozen_magnitude(observed, &expected) {
            return Err(super::Error::Magnitude);
        }
    }
    debug_assert_eq!(rows.len(), 32);
    Ok(())
}

/// Compare the structural part of two frozen rows.
const fn is_same_frozen_row(observed: &FrozenRow, expected: &FrozenRow) -> bool {
    observed.family == expected.family
        && observed.offset.items() == expected.offset.items()
        && observed.positive_label == expected.positive_label
}

/// Compare the scalar part of two frozen rows, sign included.
///
/// Sign is part of the frozen row, so a positive scalar cannot stand in for a
/// negative row that happens to share a magnitude.
const fn is_same_frozen_magnitude(observed: &FrozenRow, expected: &FrozenRow) -> bool {
    if !observed.scalar.is_finite() || !expected.scalar.is_finite() || observed.scalar == 0.0 {
        return false;
    }
    if observed.scalar.is_sign_negative() != expected.scalar.is_sign_negative() {
        return false;
    }
    observed
        .scalar
        .abs()
        .to_bits()
        .abs_diff(expected.scalar.abs().to_bits())
        <= super::MAGNITUDE_ULP_BOUND
}

/// Nearest retained scalar with stable ordinal ties toward the earlier row.
///
/// This is the explicit-memory arm. For a finite query it refuses any corpus
/// [`admit_dataset`] refuses, with the same error, so it reads only admissible
/// training rows and no held-out scalar or label can be returned.
pub fn nearest_retained(corpus: &[FrozenRow], scalar: f64) -> Result<FrozenRow, super::Error> {
    if !scalar.is_finite() {
        return Err(super::Error::Probability);
    }
    check_dataset(corpus)?;
    let mut best: Option<(FrozenRow, f64)> = None;
    for row in corpus {
        // Admitted scalars are finite and below one in magnitude, so the distance
        // to a finite query cannot overflow.
        let distance = (row.scalar - scalar).abs();
        assert!(distance.is_finite());
        if best.is_none_or(|(_row, current)| distance < current) {
            best = Some((*row, distance));
        }
    }
    debug_assert!(best.is_none() || !corpus.is_empty());
    best.map(|(row, _distance)| row)
        .ok_or(super::Error::RowCount)
}

/// Probability of the admitted explicit-memory answer, which is its label.
///
/// It reads only the label, so it returns the same value in every build.
#[must_use]
pub fn explicit_probability(answer: FrozenRow) -> f64 {
    f64::from(u32::from(answer.positive_label))
}
