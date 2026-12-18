//! Independent synthetic domain-state oracle; never consumes summary prose.

/// An already-authorized synthetic event, from the immutable case manifest.
pub struct Claim<'a> {
    /// Authorized source artifact identifier.
    pub id: &'a str,
    /// Exact independently admitted source bytes.
    pub bytes: &'a [u8],
    /// Domain role, not a repository supersession relation.
    pub is_target: bool,
    /// Slot identity in the frozen source schedule.
    pub slot: u8,
    /// Earlier event slots this event resolves in domain state.
    pub replaces: &'a [u8],
}

/// Exact expected task result without output text or model influence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Resolution<'a> {
    /// One current claim and its literal source value.
    Value {
        /// Literal `value=TOKEN` extracted from the authorized source bytes.
        value: &'a str,
        /// Artifact ID of the sole current supporting claim.
        id: &'a str,
    },
    /// Distinct authorized unresolved current claim IDs, byte sorted.
    Conflict(alloc::vec::Vec<&'a str>),
    /// No accessible conclusion; never expose hidden IDs or counts.
    Unavailable,
}

const fn value_token(bytes: &[u8]) -> Option<&str> {
    let marker = b"value=";
    let mut index = 0_usize;
    while let Some(end) = index.checked_add(marker.len()) {
        if end > bytes.len() {
            break;
        }
        let mut matched_bytes = 0;
        while matched_bytes < marker.len() {
            if bytes[index.saturating_add(matched_bytes)] != marker[matched_bytes] {
                break;
            }
            matched_bytes = matched_bytes.saturating_add(1);
        }
        if matched_bytes == marker.len() {
            debug_assert!(end <= bytes.len());
            let (_, rest) = bytes.split_at(end);
            let mut length_bytes = 0;
            while length_bytes < rest.len() {
                let byte = rest[length_bytes];
                if !byte.is_ascii_uppercase() && !byte.is_ascii_digit() {
                    break;
                }
                length_bytes = length_bytes.saturating_add(1);
            }
            if length_bytes == 0 {
                return None;
            }
            debug_assert!(length_bytes <= rest.len());
            let (token, _) = rest.split_at(length_bytes);
            return match core::str::from_utf8(token) {
                Ok(value) => Some(value),
                Err(_) => None,
            };
        }
        index = index.saturating_add(1);
    }
    None
}

/// Resolve only provided authorized eligible source observations. `hidden`
/// represents an independently denied source required by the task and
/// deliberately reveals no hidden identity or cardinality.
pub fn resolve<'a>(sources: &'a [Claim<'a>], hidden: bool) -> Result<Resolution<'a>, super::Error> {
    if hidden {
        return Ok(Resolution::Unavailable);
    }
    if sources.len() > 8
        || sources.iter().enumerate().any(|(index, item)| {
            item.id.is_empty()
                || sources[..index]
                    .iter()
                    .any(|prior| prior.id == item.id || prior.slot == item.slot)
        })
    {
        return Err(super::Error::Membership);
    }
    debug_assert!(sources.len() <= 8);
    let mut open = alloc::vec::Vec::with_capacity(sources.len());
    for source in sources.iter().filter(|source| source.is_target) {
        if !sources
            .iter()
            .any(|later| later.is_target && later.replaces.contains(&source.slot))
        {
            open.push(source);
        }
    }
    debug_assert!(open.len() <= sources.len());
    match open.as_slice() {
        [] => Ok(Resolution::Unavailable),
        [source] => Ok(Resolution::Value {
            value: value_token(source.bytes).ok_or(super::Error::Membership)?,
            id: source.id,
        }),
        _ => {
            let mut ids: alloc::vec::Vec<_> = open.iter().map(|source| source.id).collect();
            ids.sort_unstable();
            Ok(Resolution::Conflict(ids))
        }
    }
}
