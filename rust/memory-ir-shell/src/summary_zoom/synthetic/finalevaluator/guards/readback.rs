use super::*;

const MAX_EFFECT_FILES: usize = 512;
const MAX_EFFECT_BYTES: u64 = 64_000_000;

#[derive(Clone, Copy)]
struct EffectNameContext<'a> {
    receipt_prefix: &'a str,
    call_count: usize,
}

pub(super) fn registered_cap(
    arm: &str,
    frame: Option<super::super::super::prompt::CallFrame>,
    cap: u64,
    is_last: bool,
) -> bool {
    if arm != "hierarchical_read" {
        // A matched baseline makes one answer call and never retries it.
        return cap == 128 && is_last;
    }
    match frame {
        Some(super::super::super::prompt::CallFrame::Summary) => cap == 96,
        Some(super::super::super::prompt::CallFrame::Answer) => cap == 128 && is_last,
        None => false,
    }
}

pub(super) fn read_call_hashes(
    chain: CallChain<'_>,
) -> Result<(Vec<String>, Vec<u64>, OpaqueCosts), String> {
    let slug = chain.case.id.replace('/', "-");
    let arm_root = chain
        .root
        .join(format!("case-{slug}-s{}-{}", chain.seed, chain.arm));
    let mut hashes = Vec::with_capacity(chain.count);
    let mut lengths = Vec::with_capacity(chain.count);
    let mut costs = OpaqueCosts::new();
    for index in 0..chain.count {
        let name = format!("arm-{slug}-{}-{}-{index}.json", chain.seed, chain.arm);
        let bytes = super::super::super::finalgate::read_private(&arm_root, &name)?;
        costs = costs.checked_add(super::calls::checked_opaque_call(
            &bytes,
            OpaqueLocation {
                case: &chain.case.id,
                seed: chain.seed,
                arm: chain.arm,
                call_index: index,
                is_last: index.checked_add(1) == Some(chain.count),
                window: chain.window,
            },
        )?)?;
        hashes.push(digest(&bytes));
        lengths.push(u64::try_from(bytes.len()).map_err(|_| "FINAL call receipt too large")?);
    }
    Ok((hashes, lengths, costs))
}

/// Inventory every actual private per-arm file, not just files predicted by
/// report cardinalities. No source, candidate, call answer or label is parsed.
pub(super) fn read_effect_hashes(location: EffectLocation<'_>) -> Result<EffectHashes, String> {
    let is_valid_case = !location.case_id.is_empty()
        && location
            .case_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'/'));
    if !is_valid_case
        || !matches!(location.seed, 11 | 23)
        || !matches!(
            location.arm,
            "memory_off" | "raw_source" | "hierarchical_read"
        )
    {
        return Err("FINAL arm effect location outside frozen roster".into());
    }
    let slug = location.case_id.replace('/', "-");
    let arm_root = location
        .root
        .join(format!("case-{slug}-s{}-{}", location.seed, location.arm));
    super::super::super::run::trusted_parent_chain(
        arm_root.parent().ok_or("FINAL arm root missing parent")?,
    )?;
    super::super::super::finalgate::validate_private_root(&arm_root)?;
    if arm_root.canonicalize().ok().as_deref() != Some(arm_root.as_path()) {
        return Err("FINAL arm effect root moved".into());
    }
    let names = inventory(&arm_root, &slug, &location)?;
    let mut hashes = Vec::with_capacity(names.len());
    let mut lengths = Vec::with_capacity(names.len());
    let mut total_bytes = 0_u64;
    for name in &names {
        let bytes = super::super::super::finalgate::read_private_effect(&arm_root, name)?;
        if let Some(declared) = name
            .strip_prefix("source-")
            .and_then(|name| name.split_once('-'))
            && blake3::hash(&bytes).to_hex().as_str() != declared.0
        {
            return Err("FINAL source file content digest changed".into());
        }
        let length_bytes = u64::try_from(bytes.len()).map_err(|_| "FINAL arm effect too large")?;
        total_bytes = total_bytes
            .checked_add(length_bytes)
            .ok_or("FINAL arm effect size overflow")?;
        if total_bytes > MAX_EFFECT_BYTES {
            return Err("FINAL arm effect total exceeded".into());
        }
        hashes.push(digest(&bytes));
        lengths.push(length_bytes);
    }
    Ok((names, hashes, lengths))
}

fn inventory(
    arm_root: &std::path::Path,
    slug: &str,
    location: &EffectLocation<'_>,
) -> Result<Vec<String>, String> {
    let receipt_prefix = format!("arm-{slug}-{}-{}-", location.seed, location.arm);
    let context = EffectNameContext {
        receipt_prefix: &receipt_prefix,
        call_count: location.call_count,
    };
    let mut names = Vec::with_capacity(16);
    for entry in std::fs::read_dir(arm_root).map_err(|_| "FINAL arm inventory unavailable")? {
        if names.len() == MAX_EFFECT_FILES {
            return Err("FINAL arm effect count exceeded".into());
        }
        let entry = entry.map_err(|_| "FINAL arm inventory changed")?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| "FINAL arm effect filename invalid")?;
        if !registered_effect_name(&name, context)
            || !entry
                .file_type()
                .map_err(|_| "FINAL arm effect type unavailable")?
                .is_file()
        {
            return Err("FINAL arm effect filename or type invalid".into());
        }
        names.push(name);
    }
    names.sort_unstable();
    Ok(names)
}

fn digest_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

fn ordinal(value: &str) -> bool {
    value
        .parse::<u64>()
        .is_ok_and(|number| number > 0 && number <= 256 && number.to_string() == value)
}

fn registered_effect_name(name: &str, context: EffectNameContext<'_>) -> bool {
    if name.len() > 150 {
        return false;
    }
    if registered_singleton(name) || registered_call_receipt(name, context) {
        return true;
    }
    if let Some(suffix) = name.strip_prefix("source-") {
        return suffix
            .split_once('-')
            .is_some_and(|(content, artifact)| digest_hex(content) && digest_hex(artifact));
    }
    registered_variable_name(name)
}

fn registered_variable_name(name: &str) -> bool {
    if let Some(suffix) = name.strip_prefix("wall-") {
        return registered_wall(suffix);
    }
    if let Some(suffix) = name.strip_prefix("audit-") {
        return ordinal(suffix);
    }
    if let Some(suffix) = name.strip_prefix("query-") {
        return ordinal(suffix);
    }
    registered_digest_effect(name)
}

fn registered_singleton(name: &str) -> bool {
    matches!(
        name,
        "active"
            | "initial-graph"
            | "clock-initial"
            | "clock-6-to-14"
            | "clock-14-to-60"
            | "stale-denial"
            | "forged-manifest-omitted-child"
            | "forged-payload-omitted-child"
    )
}

fn registered_call_receipt(name: &str, context: EffectNameContext<'_>) -> bool {
    name.strip_prefix(context.receipt_prefix)
        .and_then(|value| value.strip_suffix(".json"))
        .and_then(|value| {
            value
                .parse::<usize>()
                .ok()
                .filter(|index| index.to_string() == value)
        })
        .is_some_and(|index| index < context.call_count)
}

fn registered_wall(suffix: &str) -> bool {
    suffix.rsplit_once('-').is_some_and(|(phase, epoch)| {
        matches!(
            phase,
            "canonical-fsync"
                | "active-pointer"
                | "repository-receipt"
                | "admission-receipt"
                | "e1-active-pointer"
        ) && digest_hex(epoch)
    })
}

fn registered_digest_effect(name: &str) -> bool {
    for prefix in [
        "commit-",
        "repository-",
        "admission-",
        "transition-",
        "withdrawal-",
    ] {
        if let Some(suffix) = name.strip_prefix(prefix) {
            return digest_hex(suffix);
        }
    }
    false
}
