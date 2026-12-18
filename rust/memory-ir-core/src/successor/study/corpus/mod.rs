/// External evaluator task. This type is never passed to the candidate interpreter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Task {
    /// Family, kept wholly inside one split.
    pub family: u16,
    /// Candidate-visible evidence.
    pub input: super::Input,
    /// Frozen independent oracle, not candidate-visible.
    pub expected: Option<u16>,
}

/// Construct a preregistered incident without evaluating any compiler.
pub fn task(family: u16, pattern: u8) -> Result<Task, crate::successor::Error> {
    if family >= 8 || pattern >= 4 {
        return Err(crate::successor::Error::InvalidCount);
    }
    let key = family.saturating_mul(11).saturating_add(1);
    let value = family.saturating_mul(13).saturating_add(3);
    let base = super::Record {
        key,
        value,
        sequence: 1,
        is_verified: true,
        is_retracted: false,
    };
    let older = super::Record {
        value: value.saturating_add(7),
        sequence: 0,
        is_retracted: true,
        ..base
    };
    let latest = super::Record {
        value: if pattern == 0 {
            value
        } else {
            value.saturating_add(7)
        },
        sequence: 2,
        is_verified: pattern != 1,
        is_retracted: pattern == 2,
        ..base
    };
    let distractor = super::Record {
        key: key.saturating_add(1),
        sequence: 3,
        ..base
    };
    let records = alloc::vec![older, base, latest, distractor];
    debug_assert_eq!(records.len(), 4);
    debug_assert_ne!(distractor.key, key);
    Ok(Task {
        family,
        input: super::Input { key, records },
        expected: if pattern == 3 { None } else { Some(value) },
    })
}

/// Final data remains unavailable until both independent portfolios close.
pub const fn admit_split(
    split: u8,
    are_portfolios_closed: bool,
) -> Result<(), crate::successor::Error> {
    if split > 4 {
        return Err(crate::successor::Error::InvalidPlan);
    }
    if split >= 2 && !are_portfolios_closed {
        return Err(crate::successor::Error::AccessDenied);
    }
    Ok(())
}
