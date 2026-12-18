//! Exact ASCII child-line serialization for source-bound model prompts.

/// Immutable source coordinates for one authorized exact source-byte span.
pub struct SourceLine<'a> {
    /// Repository-authorized source identifier, never model-provided.
    pub id: &'a str,
    /// Recorded minute in the bound epoch.
    pub recorded_minute: i64,
    /// Valid minute in the bound epoch.
    pub valid_minute: i64,
    /// Exact UTF-8 source payload.
    pub bytes: &'a [u8],
}

/// Authorized candidate identity and observed output for an admitted child.
pub struct AdmittedLine<'a> {
    /// Repository-authorized node identifier.
    pub id: &'a str,
    /// Ordered distinct authorized child identifiers from its canonical
    /// manifest, never `id` itself.
    pub children: &'a [&'a str],
    /// Exact observed generated candidate text, never invented by a caller.
    pub bytes: &'a [u8],
}

/// Invalid or oversized exact child serialization.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// An identifier cannot be unambiguously serialized, or an admitted line
    /// names one child identifier twice or names its own node as a child.
    Identity,
    /// Source or candidate bytes are not UTF-8.
    Encoding,
    /// Child output exceeds the bounded renderer.
    Bounds,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'/'))
}

fn append_bounded(
    mut out: alloc::vec::Vec<u8>,
    bytes: &[u8],
) -> Result<alloc::vec::Vec<u8>, Error> {
    let remaining = super::MAX_BYTES
        .checked_sub(out.len())
        .ok_or(Error::Bounds)?;
    if bytes.len() > remaining {
        return Err(Error::Bounds);
    }
    out.extend_from_slice(bytes);
    Ok(out)
}

fn push_hex(mut out: alloc::vec::Vec<u8>, value: u16) -> Result<alloc::vec::Vec<u8>, Error> {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    if out.len() > super::MAX_BYTES.saturating_sub(6) {
        return Err(Error::Bounds);
    }
    out.extend_from_slice(b"\\u");
    for shift in [12, 8, 4, 0] {
        out.push(HEX[usize::from((value >> shift) & 15)]);
    }
    Ok(out)
}

fn decimal(mut out: alloc::vec::Vec<u8>, minute: i64) -> Result<alloc::vec::Vec<u8>, Error> {
    let mut digits = [0_u8; 20];
    let mut count = 0;
    let mut magnitude = minute.unsigned_abs();
    loop {
        let digit = u8::try_from(magnitude % 10).map_err(|_| Error::Bounds)?;
        digits[count] = b'0'.checked_add(digit).ok_or(Error::Bounds)?;
        count += 1;
        magnitude /= 10;
        if magnitude == 0 {
            break;
        }
    }
    let width = count.saturating_add(usize::from(minute < 0));
    if width > super::MAX_BYTES.saturating_sub(out.len()) {
        return Err(Error::Bounds);
    }
    if minute < 0 {
        out.push(b'-');
    }
    out.extend(digits[..count].iter().rev());
    Ok(out)
}

fn json_string(mut out: alloc::vec::Vec<u8>, text: &str) -> Result<alloc::vec::Vec<u8>, Error> {
    out = append_bounded(out, b"\"")?;
    debug_assert_eq!(out.last(), Some(&b'"'));
    for character in text.chars() {
        match character {
            '"' => out = append_bounded(out, b"\\\"")?,
            '\\' => out = append_bounded(out, b"\\\\")?,
            '\n' => out = append_bounded(out, b"\\n")?,
            '\r' => out = append_bounded(out, b"\\r")?,
            '\t' => out = append_bounded(out, b"\\t")?,
            c if c < '\u{20}' => out = push_hex(out, c as u16)?,
            c if c.is_ascii() => out = append_bounded(out, &[c as u8])?,
            c if (c as u32) <= 0xffff => out = push_hex(out, c as u16)?,
            c => {
                let scalar = (c as u32).checked_sub(0x10000).ok_or(Error::Encoding)?;
                let high = u16::try_from(scalar >> 10).map_err(|_| Error::Encoding)?;
                let low = u16::try_from(scalar & 0x3ff).map_err(|_| Error::Encoding)?;
                out = push_hex(out, 0xd800 | high)?;
                out = push_hex(out, 0xdc00 | low)?;
            }
        }
        debug_assert!(out.len() <= super::MAX_BYTES);
    }
    out = append_bounded(out, b"\"\n")?;
    debug_assert!(out.len() <= super::MAX_BYTES);
    Ok(out)
}

/// Serialize the exact bound raw source as one ASCII line.
pub fn source_line(source: SourceLine<'_>) -> Result<alloc::vec::Vec<u8>, Error> {
    if !valid_id(source.id) {
        return Err(Error::Identity);
    }
    debug_assert!(valid_id(source.id));
    let text = core::str::from_utf8(source.bytes).map_err(|_| Error::Encoding)?;
    let lower_bound_bytes = source.id.len().saturating_add(source.bytes.len());
    if lower_bound_bytes > super::MAX_BYTES {
        return Err(Error::Bounds);
    }
    let mut out =
        alloc::vec::Vec::with_capacity(lower_bound_bytes.saturating_add(80).min(super::MAX_BYTES));
    out = append_bounded(out, source.id.as_bytes())?;
    out = append_bounded(out, b" recorded=")?;
    out = decimal(out, source.recorded_minute)?;
    out = append_bounded(out, b" valid=")?;
    out = decimal(out, source.valid_minute)?;
    out = append_bounded(out, b" bytes=")?;
    out = json_string(out, text)?;
    debug_assert!(out.len() <= super::MAX_BYTES);
    Ok(out)
}

/// Serialize the exact admitted generated summary as one ASCII line.
pub fn admitted_line(summary: AdmittedLine<'_>) -> Result<alloc::vec::Vec<u8>, Error> {
    if !valid_id(summary.id)
        || summary.children.is_empty()
        || summary.children.iter().any(|child| !valid_id(child))
    {
        return Err(Error::Identity);
    }
    let mut children = alloc::collections::BTreeSet::new();
    if summary.children.contains(&summary.id)
        || !summary.children.iter().all(|child| children.insert(*child))
    {
        return Err(Error::Identity);
    }
    debug_assert!(!summary.children.is_empty());
    let text = core::str::from_utf8(summary.bytes).map_err(|_| Error::Encoding)?;
    let children_bytes = summary
        .children
        .iter()
        .fold(0_usize, |bytes, id| bytes.saturating_add(id.len()));
    let lower_bound_bytes = summary
        .id
        .len()
        .saturating_add(children_bytes)
        .saturating_add(summary.bytes.len());
    if lower_bound_bytes > super::MAX_BYTES {
        return Err(Error::Bounds);
    }
    let mut out =
        alloc::vec::Vec::with_capacity(lower_bound_bytes.saturating_add(32).min(super::MAX_BYTES));
    out = append_bounded(out, summary.id.as_bytes())?;
    out = append_bounded(out, b" children=")?;
    for (index, id) in summary.children.iter().enumerate() {
        if index != 0 {
            out = append_bounded(out, b",")?;
        }
        out = append_bounded(out, id.as_bytes())?;
    }
    out = append_bounded(out, b" bytes=")?;
    out = json_string(out, text)?;
    debug_assert!(out.len() <= super::MAX_BYTES);
    Ok(out)
}
