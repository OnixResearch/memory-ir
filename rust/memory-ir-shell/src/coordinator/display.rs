/// Render views as bounded lines; whole lines are dropped past the byte bound.
pub fn render(
    views: &neural_stream_memory_ir_core::coordinator::PolicyViews,
    limit_bytes: u64,
) -> Result<super::Rendered, super::Error> {
    let lines = view_lines(views);
    let mut text = String::new();
    let mut byte_count = 0_u64;
    let mut is_truncated = false;
    for line in &lines {
        let next_bytes = byte_count
            .saturating_add(super::flow::count_u64(line.len())?)
            .saturating_add(1);
        if next_bytes > limit_bytes {
            is_truncated = true;
            break;
        }
        text.push_str(line);
        text.push('\n');
        byte_count = next_bytes;
    }
    debug_assert!(byte_count <= limit_bytes);
    debug_assert!(is_truncated || text.lines().count() == lines.len());
    Ok(super::Rendered {
        text,
        byte_count,
        is_truncated,
    })
}

/// One rendered line per view entry, in Belief, Progress, Experience order.
#[must_use]
pub fn view_lines(views: &neural_stream_memory_ir_core::coordinator::PolicyViews) -> Vec<String> {
    let mut lines = Vec::with_capacity(
        views
            .belief
            .len()
            .saturating_add(views.progress.len())
            .saturating_add(views.experience.len()),
    );
    for entry in &views.belief {
        let standing =
            if entry.standing == neural_stream_memory_ir_core::coordinator::Standing::Verified {
                "verified"
            } else {
                "candidate"
            };
        lines.push(format!(
            "belief {} {standing} confidence_ppm={} provenance={}",
            hex(entry.content_identity),
            entry.confidence.confidence_ppm(),
            entry.provenance.len()
        ));
    }
    for item in &views.progress {
        let state = if item.complete { "complete" } else { "pending" };
        lines.push(format!("progress {} {state}", hex(item.identity)));
    }
    for item in &views.experience {
        lines.push(format!(
            "experience {} tokens={}",
            hex(item.content_identity),
            item.context_tokens
        ));
    }
    debug_assert!(lines.len() <= lines.capacity());
    debug_assert_eq!(
        lines.len(),
        views
            .belief
            .len()
            .saturating_add(views.progress.len())
            .saturating_add(views.experience.len())
    );
    lines
}

/// Lowercase hexadecimal identity text.
#[must_use]
pub fn hex(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> String {
    identity
        .digest_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Parse lowercase hexadecimal identity text.
///
/// Only the 64 digits [`hex`] writes, `0-9a-f`, are accepted: uppercase
/// digits and the sign integer parsing allows are refused.
#[must_use]
pub fn parse_hex(text: &str) -> Option<neural_stream_memory_ir_contracts_core::ContentIdentity> {
    let bytes = text.as_bytes();
    if bytes.len() != 64 {
        return None;
    }
    let mut digest = [0_u8; 32];
    for (slot, pair) in digest.iter_mut().zip(bytes.chunks_exact(2)) {
        let [high, low] = pair else {
            return None;
        };
        *slot = (lowercase_digit(*high)? << 4) | lowercase_digit(*low)?;
    }
    Some(neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(digest))
}

/// Value of one lowercase hexadecimal digit, or `None` for any other byte.
const fn lowercase_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}
