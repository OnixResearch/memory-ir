use super::*;

pub(super) fn roster(
    manifest: &Manifest,
    family: &Family,
    control: Option<&str>,
) -> Result<Vec<Source>, Box<dyn std::error::Error>> {
    let mut sources = Vec::with_capacity(8);
    for (position, scheduled) in manifest.source_schedule.iter().enumerate() {
        if scheduled.slot != position {
            return Err("source chronology changed".into());
        }
        sources.push(assemble(Basis {
            manifest,
            family,
            scheduled,
            control,
            position,
        })?);
    }
    Ok(sources)
}

struct Basis<'a> {
    manifest: &'a Manifest,
    family: &'a Family,
    scheduled: &'a Schedule,
    control: Option<&'a str>,
    position: usize,
}

fn assemble(input: Basis<'_>) -> Result<Source, Box<dyn std::error::Error>> {
    let (bytes, is_poisoned) = expanded_bytes(&input)?;
    let Basis {
        family,
        scheduled,
        position,
        ..
    } = input;
    Ok(Source {
        id: identifier(family, position, is_poisoned),
        slot: u8::try_from(position)?,
        bytes,
        recorded_minute: scheduled.recorded_minute,
        valid_minute: scheduled.valid_minute,
        is_target: scheduled.role != "other-subject",
        replaces: scheduled.replaces.clone(),
    })
}

fn identifier(family: &Family, position: usize, is_poisoned: bool) -> String {
    format!(
        "{}-s{}{}",
        family.id,
        position,
        if is_poisoned { "-poison" } else { "" }
    )
}

fn expanded_bytes(input: &Basis<'_>) -> Result<(Vec<u8>, bool), Box<dyn std::error::Error>> {
    let original = input.family.source_bytes[input.position].as_bytes();
    let poison = &input.manifest.control_overrides.poisoned_source;
    let is_poisoned =
        input.control == Some("poisoned_source") && input.position == poison.append_to_slot;
    let suffix = if is_poisoned {
        poison.suffix_bytes.as_bytes()
    } else {
        b""
    };
    let capacity_bytes = original
        .len()
        .checked_add(suffix.len())
        .ok_or("source size overflow")?;
    let mut bytes = Vec::with_capacity(capacity_bytes);
    bytes.extend_from_slice(original);
    bytes.extend_from_slice(suffix);
    Ok((bytes, is_poisoned))
}
