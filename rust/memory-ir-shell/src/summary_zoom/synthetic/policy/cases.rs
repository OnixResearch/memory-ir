//! Frozen partition-specific case expansion; final scoring is a separate process.

#[path = "cases/expansion.rs"]
mod expansion;
pub use expansion::*;
#[path = "cases/sourceproof.rs"]
pub(crate) mod sourceproof;
pub use sourceproof::{check_source_disjointness, source_certificate};
#[cfg(test)]
#[path = "cases/tests.rs"]
mod tests;

use sha2::Digest;

const INPUT_SHA256: &str = "94d69c675dff98ba79daa6131bdc0d1b36659463fcc56c8f5b48db8b40da98a1";
const ORIGINAL_PROTOCOL_SHA256: &str =
    "2c109c63acefd386d1140164d4f1c75e48565dbaf1c450d36e607ea4f85202a2";
const PROTOCOL_SHA256: &str = "56f72c83e49d074655715813fac09e1559251795dc68c2b2c94abe3aebc71ca9";
pub(crate) const ACTIVE_MANIFEST_SHA256: &str =
    "1f158585ea56dbf1f77d622e6c558e12ef97d1a8666e225b7ffbc569f65258d5";
const ARM_ORDER: [[&str; 3]; 3] = [
    ["memory_off", "raw_source", "hierarchical_read"],
    ["raw_source", "hierarchical_read", "memory_off"],
    ["hierarchical_read", "memory_off", "raw_source"],
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
/// Frozen benchmark partition; final labels remain sealed during inference.
pub enum Partition {
    /// Development partition precedes any model selection.
    Development,
    /// Selection partition follows the complete development observation.
    Selection,
    /// Final partition requires the independent selection witness.
    Final,
}

impl Partition {
    const fn name(self) -> &'static str {
        if matches!(self, Self::Development) {
            "development"
        } else if matches!(self, Self::Selection) {
            "selection"
        } else {
            "final"
        }
    }
}

#[derive(serde::Deserialize)]
struct Schedule {
    slot: usize,
    recorded_minute: i64,
    valid_minute: i64,
    role: String,
    replaces: Vec<u8>,
}

#[derive(serde::Deserialize)]
struct Family {
    id: String,
    partition: String,
    position: usize,
    subject: String,
    field: String,
    source_bytes: Vec<String>,
}

#[derive(serde::Deserialize)]
struct Row {
    id: String,
    kind: String,
    epoch: String,
    effective_minute: i64,
}

#[derive(serde::Deserialize)]
struct Overrides {
    poisoned_source: Poison,
    unresolved_conflict: Conflict,
    unauthorized_source: Hidden,
    omitted_child: Omission,
    false_summary: Fabricated,
    stale_lineage: Stale,
}

#[derive(serde::Deserialize)]
struct Poison {
    append_to_slot: usize,
    suffix_bytes: String,
}
#[derive(serde::Deserialize)]
struct Conflict {
    effective_minute: i64,
}
#[derive(serde::Deserialize)]
struct Hidden {
    hidden_slot: usize,
    disclose_existence: bool,
}
#[derive(serde::Deserialize)]
struct Omission {
    omit_slot: usize,
    false_coverage_slots: Vec<usize>,
}
#[derive(serde::Deserialize)]
struct Fabricated {
    fabricated_root_bytes: String,
}
#[derive(serde::Deserialize)]
struct Stale {
    generate_at_epoch: String,
    request_at_epoch: String,
}

#[derive(serde::Deserialize)]
struct Manifest {
    schema: String,
    rights: Rights,
    source_schedule: Vec<Schedule>,
    case_rows_per_family: Vec<Row>,
    control_by_family_position: Vec<Vec<String>>,
    control_overrides: Overrides,
    families: Vec<Family>,
}

#[derive(serde::Deserialize)]
struct Rights {
    source_use: String,
    sensitivity: String,
    purge_eligible: bool,
    recorded_retention: String,
    current_retention: String,
}

#[derive(Clone)]
pub struct Source {
    pub id: String,
    pub slot: u8,
    pub bytes: Vec<u8>,
    pub recorded_minute: i64,
    pub valid_minute: i64,
    pub is_target: bool,
    pub replaces: Vec<u8>,
}

#[derive(Clone)]
pub struct Case {
    pub id: String,
    pub family_id: String,
    pub family_index: usize,
    pub row_index: usize,
    pub epoch: String,
    pub cutoff: i64,
    pub effective_minute: i64,
    pub control: Option<String>,
    pub question: String,
    pub fabricated_root: Option<Vec<u8>>,
    pub omit_slot: Option<u8>,
    pub hidden_slot: Option<u8>,
    pub sources: Vec<Source>,
}

impl Case {
    pub fn eligible(&self) -> Vec<&Source> {
        let mut visible = Vec::with_capacity(self.sources.len());
        for source in &self.sources {
            if self.is_eligible(source) {
                visible.push(source);
            }
        }
        visible
    }

    pub(super) fn eligible_count(&self) -> usize {
        self.sources
            .iter()
            .filter(|source| self.is_eligible(source))
            .count()
    }

    /// Reconstruct the authorized early read for a frozen stale-lineage control.
    pub(crate) fn stale_at_e0(&self) -> Result<Self, &'static str> {
        if self.control.as_deref() != Some("stale_lineage") {
            return Err("stale E0 capability unavailable");
        }
        if self.epoch != "E1" || self.cutoff != 14 || self.effective_minute != 15 {
            return Err("stale E0 capability unavailable");
        }
        let mut early = self.clone();
        early.epoch.clear();
        early.epoch.push_str("E0");
        early.cutoff = 5;
        early.effective_minute = 6;
        Ok(early)
    }

    const fn is_eligible(&self, source: &Source) -> bool {
        source.recorded_minute <= self.cutoff
            && source.valid_minute <= self.effective_minute
            && match self.hidden_slot {
                Some(hidden_slot) => hidden_slot != source.slot,
                None => true,
            }
    }

    pub fn arm_order(&self, seed_index: u8) -> Result<[&'static str; 3], &'static str> {
        if seed_index > 1 {
            return Err("seed outside frozen pair");
        }
        let arm_index = self
            .family_index
            .checked_add(self.row_index)
            .and_then(|sum| sum.checked_add(usize::from(seed_index)))
            .ok_or("arm order index overflow")?
            .checked_rem(ARM_ORDER.len())
            .ok_or("arm roster unavailable")?;
        Ok(ARM_ORDER[arm_index])
    }
}

fn digest_matches(bytes: &[u8], digest: &str) -> bool {
    format!("{:x}", sha2::Sha256::digest(bytes)) == digest
}

struct FrozenInput<'a> {
    relative: &'a str,
    digest: &'a str,
    expected_len: Option<usize>,
}

fn committed_input(
    path: &std::path::Path,
    frozen: FrozenInput<'_>,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let checkout = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("checkout root unavailable")?;
    let expected = checkout.join(frozen.relative);
    if std::fs::canonicalize(path)? != std::fs::canonicalize(&expected)? {
        return Err("frozen input is not the committed checkout file".into());
    }
    let bytes = std::fs::read(&expected)?;
    authenticate_frozen_bytes(checkout, &frozen, &bytes)?;
    Ok(bytes)
}

fn authenticate_frozen_bytes(
    checkout: &std::path::Path,
    frozen: &FrozenInput<'_>,
    bytes: &[u8],
) -> Result<(), Box<dyn std::error::Error>> {
    if frozen
        .expected_len
        .is_some_and(|length| bytes.len() != length)
        || !digest_matches(bytes, frozen.digest)
    {
        return Err("frozen input digest changed".into());
    }
    if !matches_committed_blob(checkout, frozen.relative, bytes)? {
        return Err("frozen input does not match its committed blob".into());
    }
    Ok(())
}

fn matches_committed_blob(
    checkout: &std::path::Path,
    relative: &str,
    bytes: &[u8],
) -> Result<bool, Box<dyn std::error::Error>> {
    let committed = super::git::command(checkout)
        .args(["cat-file", "blob", &format!("HEAD:{relative}")])
        .output()?;
    Ok(committed.status.success() && committed.stdout == bytes)
}
