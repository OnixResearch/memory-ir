use super::*;

pub(crate) fn nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => byte.checked_sub(b'0'),
        b'a'..=b'f' => byte
            .checked_sub(b'a')
            .and_then(|digit| digit.checked_add(10)),
        _ => None,
    }
}

pub(crate) fn digest_from_hex(value: &str) -> Result<[u8; 32], Error> {
    let bytes = value.as_bytes();
    if bytes.len() != 64 {
        return Err(Error::Binding);
    }
    let mut digest = [0; 32];
    for (index, pair) in bytes.chunks_exact(2).enumerate() {
        digest[index] = nibble(pair[0])
            .ok_or(Error::Binding)?
            .checked_shl(4)
            .ok_or(Error::Binding)?
            | nibble(pair[1]).ok_or(Error::Binding)?;
    }
    Ok(digest)
}

pub(crate) fn digest(bytes: &[u8]) -> [u8; 32] {
    let mut result = [0; 32];
    result.copy_from_slice(&sha2::Sha256::digest(bytes));
    result
}

pub(crate) fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let capacity_bytes = bytes.len().saturating_mul(2);
    let mut result = String::with_capacity(capacity_bytes);
    for &byte in bytes {
        result.push(char::from(HEX[usize::from(byte >> 4)]));
        result.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    result
}

pub(crate) fn decode_hex(value: &str, max_bytes: usize) -> Result<Vec<u8>, Error> {
    let bytes = value.as_bytes();
    valid_hex_length(bytes, max_bytes)?;
    let mut result = Vec::with_capacity(bytes.len().checked_div(2).ok_or(Error::Binding)?);
    for pair in bytes.chunks_exact(2) {
        result.push(
            nibble(pair[0])
                .ok_or(Error::Binding)?
                .checked_shl(4)
                .ok_or(Error::Binding)?
                | nibble(pair[1]).ok_or(Error::Binding)?,
        );
    }
    Ok(result)
}

const fn valid_hex_length(bytes: &[u8], max_bytes: usize) -> Result<(), Error> {
    let limit_bytes = match max_bytes.checked_mul(2) {
        Some(limit_bytes) => limit_bytes,
        None => return Err(Error::Binding),
    };
    if bytes.is_empty() {
        return Err(Error::Binding);
    }
    if bytes.len() > limit_bytes {
        return Err(Error::Binding);
    }
    if !bytes.len().is_multiple_of(2) {
        return Err(Error::Binding);
    }
    Ok(())
}

pub(crate) fn read_line_bounded(reader: &mut impl BufRead) -> Result<Vec<u8>, Error> {
    let mut line = Vec::new();
    loop {
        let available = reader.fill_buf().map_err(|_| Error::Unavailable)?;
        if available.is_empty() {
            return Err(Error::Unavailable);
        }
        let (count, is_complete) = bounded_chunk(line.len(), available)?;
        line.extend_from_slice(&available[..count]);
        reader.consume(count);
        if is_complete {
            return Ok(line);
        }
    }
}

const fn bounded_chunk(line_bytes: usize, available: &[u8]) -> Result<(usize, bool), Error> {
    if available.is_empty() {
        return Err(Error::Unavailable);
    }
    let mut count_bytes = 0;
    while count_bytes < available.len() {
        count_bytes = count_bytes.saturating_add(1);
        if available[count_bytes.saturating_sub(1)] == b'\n' {
            break;
        }
    }
    if count_bytes > MAX_LINE.saturating_sub(line_bytes) {
        return Err(Error::Binding);
    }
    let is_complete = available[count_bytes.saturating_sub(1)] == b'\n';
    Ok((count_bytes, is_complete))
}

pub(crate) fn verified_file(
    path: &std::path::Path,
    expected: &std::path::Path,
    sha256: &str,
) -> Result<std::path::PathBuf, Error> {
    let path = canonical_verified_path(path, expected)?;
    let file = std::fs::File::open(&path).map_err(|_| Error::Binding)?;
    if digest_file(file)? != sha256 {
        return Err(Error::Binding);
    }
    Ok(path)
}

fn canonical_verified_path(
    path: &std::path::Path,
    expected: &std::path::Path,
) -> Result<std::path::PathBuf, Error> {
    if !path.is_absolute() {
        return Err(Error::Binding);
    }
    if !std::fs::metadata(path)
        .map_err(|_| Error::Binding)?
        .is_file()
    {
        return Err(Error::Binding);
    }
    let path = std::fs::canonicalize(path).map_err(|_| Error::Binding)?;
    if path != std::fs::canonicalize(expected).map_err(|_| Error::Binding)? {
        return Err(Error::Binding);
    }
    Ok(path)
}

fn digest_file(mut file: std::fs::File) -> Result<String, Error> {
    let mut digest = sha2::Sha256::new();
    let mut buffer = [0_u8; 8192];
    loop {
        let count = file.read(&mut buffer).map_err(|_| Error::Binding)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Ok(format!("{:x}", digest.finalize()))
}
