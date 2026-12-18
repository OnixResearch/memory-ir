//! Pre-release FINAL call metadata only: never deserialize prompt/response bytes.

use super::*;
#[path = "guards/calls.rs"]
mod calls;
#[cfg(test)]
#[path = "guards/custody.rs"]
mod custody;
#[path = "guards/readback.rs"]
mod readback;
#[path = "guards/roster.rs"]
mod roster;

type EffectHashes = (Vec<String>, Vec<String>, Vec<u64>);

pub(super) struct EffectLocation<'a> {
    pub root: &'a std::path::Path,
    pub case_id: &'a str,
    pub seed: u64,
    pub arm: &'a str,
    pub call_count: usize,
}

/// Require a present JSON null without interpreting a prospective oracle field.
pub(super) struct NullOnly;

impl<'de> serde::Deserialize<'de> for NullOnly {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value: Option<serde::de::IgnoredAny> = serde::Deserialize::deserialize(deserializer)?;
        if value.is_some() {
            return Err(serde::de::Error::custom("FINAL label opened early"));
        }
        Ok(Self)
    }
}

pub(super) struct OpaqueLocation<'a> {
    pub case: &'a str,
    pub seed: u64,
    pub arm: &'a str,
    pub call_index: usize,
    pub is_last: bool,
    pub window: CampaignWindow,
}

/// A partition report's observed start (exclusive) and completion
/// (inclusive), bounding every model call of its arms.
#[derive(Clone, Copy)]
pub(crate) struct CampaignWindow {
    pub started_wall_unix_ns: u128,
    pub completed_wall_unix_ns: u128,
}

#[derive(Clone, Copy)]
pub(super) struct OpaqueCosts {
    pub prompt_tokens: u64,
    pub output_tokens: u64,
    pub cached_prompt_tokens: u64,
    budget: neural_stream_memory_ir_core::summary_zoom::evaluation::Budget,
}

impl OpaqueCosts {
    pub const fn new() -> Self {
        Self {
            prompt_tokens: 0,
            output_tokens: 0,
            cached_prompt_tokens: 0,
            budget: neural_stream_memory_ir_core::summary_zoom::evaluation::Budget::new(),
        }
    }

    pub fn checked_add(self, other: Self) -> Result<Self, String> {
        let count = |tokens: u64| {
            u32::try_from(tokens).map_err(|_| "opaque model-call token count overflow".to_string())
        };
        let budget = self
            .budget
            .charge(
                Some(count(other.prompt_tokens)?),
                Some(count(other.output_tokens)?),
                Some(count(other.cached_prompt_tokens)?),
            )
            .map_err(|_| "opaque model-call exceeds frozen per-arm budget")?;
        Ok(Self {
            prompt_tokens: u64::from(budget.prompt_tokens),
            output_tokens: u64::from(budget.output_tokens),
            cached_prompt_tokens: u64::from(budget.cached_prompt_tokens),
            budget,
        })
    }
}

struct CallChain<'a> {
    root: &'a std::path::Path,
    case: &'a super::super::cases::Case,
    seed: u64,
    arm: &'a str,
    count: usize,
    window: CampaignWindow,
}

struct EntryLocation<'a> {
    root: &'a std::path::Path,
    case: &'a super::super::cases::Case,
    seed: u64,
    arm: &'static str,
    ordinal: usize,
    window: CampaignWindow,
}

pub(super) fn collect_exact_hashes(
    cases: &[super::super::cases::Case],
    rows: &[super::collection::OpaqueRow],
    root: &std::path::Path,
    window: CampaignWindow,
) -> Result<(Vec<super::opening::Entry>, u64, u128), String> {
    let mut entries = Vec::with_capacity(108);
    let mut charged_tokens = 0_u64;
    let mut wall_ns = 0_u128;
    for case in cases {
        for (seed_index, seed) in [(0_u8, 11_u64), (1, 23)] {
            for arm in case.arm_order(seed_index).map_err(str::to_string)? {
                let ordinal = entries.len();
                let row = rows.get(ordinal).ok_or("FINAL row absent")?;
                let (entry, row_tokens, row_wall_ns) = checked_entry(
                    EntryLocation {
                        root,
                        case,
                        seed,
                        arm,
                        ordinal,
                        window,
                    },
                    row,
                )?;
                charged_tokens = charged_tokens
                    .checked_add(row_tokens)
                    .ok_or("FINAL charged token total overflow")?;
                wall_ns = wall_ns
                    .checked_add(u128::from(row_wall_ns))
                    .ok_or("FINAL wall total overflow")?;
                entries.push(entry);
            }
        }
    }
    if entries.len() != 108 {
        return Err("FINAL case/seed/arm coverage changed".to_string());
    }
    Ok((entries, charged_tokens, wall_ns))
}

fn checked_entry(
    location: EntryLocation<'_>,
    row: &super::collection::OpaqueRow,
) -> Result<(super::opening::Entry, u64, u64), String> {
    let EntryLocation {
        root,
        case,
        seed,
        arm,
        ordinal,
        window,
    } = location;
    let row_bytes = super::super::finalgate::read_private(root, &format!("row-{ordinal:03}.json"))?;
    let exact: super::collection::OpaqueRow =
        serde_json::from_slice(&row_bytes).map_err(|_| "private FINAL row malformed")?;
    let is_expected_row = row.case == case.id && row.seed == seed && row.arm == arm;
    if !exact.has_same_metadata(row) || !is_expected_row {
        return Err("FINAL row identity or unopened label changed".to_string());
    }
    let count = row.model_calls;
    if count > 8 || row.model_call_receipts != count {
        return Err("FINAL call receipt count changed".to_string());
    }
    let (call_receipt_sha256, call_receipt_bytes_len, costs) =
        readback::read_call_hashes(CallChain {
            root,
            case,
            seed,
            arm,
            count: usize::try_from(count).map_err(|_| "FINAL call receipt count changed")?,
            window,
        })?;
    let (effect_names, effect_sha256, effect_bytes_len) =
        readback::read_effect_hashes(EffectLocation {
            root,
            case_id: &case.id,
            seed,
            arm,
            call_count: usize::try_from(count).map_err(|_| "FINAL effect call count invalid")?,
        })?;
    roster::verify(roster::ArmEffects {
        root,
        case,
        seed,
        arm,
        row,
        names: &effect_names,
    })?;
    let (row_tokens, row_wall_ns) = calls::checked_opaque_row(row, costs)?;
    Ok((
        super::opening::Entry {
            ordinal,
            case: case.id.clone(),
            seed,
            arm,
            row_sha256: digest(&row_bytes),
            row_bytes_len: u64::try_from(row_bytes.len()).map_err(|_| "FINAL row too large")?,
            call_receipt_sha256,
            call_receipt_bytes_len,
            effect_names,
            effect_sha256,
            effect_bytes_len,
        },
        row_tokens,
        row_wall_ns,
    ))
}

#[cfg(test)]
pub(crate) fn verify_real_arm_effects(
    root: &std::path::Path,
    case: &super::super::cases::Case,
    seed: u64,
    arm: &str,
    ordinal: usize,
) -> Result<(), String> {
    let raw = super::super::finalgate::read_private(root, &format!("row-{ordinal:03}.json"))?;
    let mut opened: serde_json::Value =
        serde_json::from_slice(&raw).map_err(|_| "model-free real row JSON invalid")?;
    if !opened["evidence_invalid"].is_null() {
        return Err("model-free real arm terminal invalid".into());
    }
    // DEV test rows have already been scored; exercise the FINAL unopened
    // metadata parser after removing the outcome label, not changing counts.
    opened["exact"] = serde_json::Value::Null;
    let row: super::collection::OpaqueRow =
        serde_json::from_value(opened).map_err(|_| "model-free real row metadata invalid")?;
    let names = read_effect_hashes(EffectLocation {
        root,
        case_id: &case.id,
        seed,
        arm,
        call_count: usize::try_from(row.model_calls)
            .map_err(|_| "real model call count unbounded")?,
    })?
    .0;
    roster::verify(roster::ArmEffects {
        root,
        case,
        seed,
        arm,
        row: &row,
        names: &names,
    })
}

pub(super) fn read_effect_hashes(location: EffectLocation<'_>) -> Result<EffectHashes, String> {
    readback::read_effect_hashes(location)
}
