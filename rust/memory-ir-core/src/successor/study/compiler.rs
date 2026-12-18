/// Reject unsupported grammar values before interpretation.
pub const fn admit_program(
    program: super::Program,
) -> Result<super::Program, crate::successor::Error> {
    if program.retrieval >= 3 || program.proposal >= 3 {
        return Err(crate::successor::Error::SurfaceMismatch);
    }
    Ok(program)
}

/// Interpret only the admitted finite grammar over explicit evidence.
pub fn compile(
    program: super::Program,
    input: &super::Input,
) -> Result<super::Output, crate::successor::Error> {
    admit_program(program)?;
    if input.records.is_empty() || input.records.len() > super::MAX_RECORDS {
        return Err(crate::successor::Error::InvalidCount);
    }
    let mut newest: Option<super::Record> = None;
    let mut first_value = None;
    let mut has_conflict = false;
    let mut examinations = 0_u32;
    for record in &input.records {
        examinations = examinations.saturating_add(1);
        if !is_selected(program, input.key, *record) {
            continue;
        }
        if let Some(value) = first_value {
            has_conflict |= value != record.value;
        } else {
            first_value = Some(record.value);
        }
        if newest.is_none_or(|prior| record.sequence > prior.sequence) {
            newest = Some(*record);
        }
    }
    let memory = if program.retrieval == 2 && has_conflict {
        None
    } else {
        newest.map(|record| record.value)
    };
    debug_assert_eq!(
        usize::try_from(examinations).ok(),
        Some(input.records.len())
    );
    debug_assert!(examinations <= 8);
    Ok(super::Output {
        memory,
        answer: memory.map(|value| value % 7),
        examinations,
    })
}

const fn is_selected(program: super::Program, key: u16, record: super::Record) -> bool {
    if key != record.key {
        return false;
    }
    if program.retrieval == 0 {
        return true;
    }
    record.is_verified && !record.is_retracted
}
