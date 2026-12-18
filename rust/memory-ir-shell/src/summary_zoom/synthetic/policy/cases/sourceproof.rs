//! Model-free proof that the new cohort is disjoint from all four historical cohorts.

use super::*;
#[path = "sourceproof/custody.rs"]
pub(crate) mod custody;
pub use custody::{check_source_disjointness, source_certificate};
#[path = "sourceproof/freeze.rs"]
mod freeze;
#[path = "sourceproof/historical.rs"]
mod historical;
#[cfg(test)]
#[path = "sourceproof/issuance/tests.rs"]
mod issuance;

const CAMPAIGN_ID: &str = "summary-zoom-prospective-20261007-d";
const PROSPECTIVE_COHORT: &str =
    "research/current/epoch_bound_summary_zoom_prospective_d/COHORT.json";
const PROSPECTIVE_PROTOCOL: &str =
    "research/current/epoch_bound_summary_zoom_prospective_d/PREREGISTRATION_V2.md";
const ORIGINAL_PROTOCOL: FrozenInput<'static> = FrozenInput {
    relative: "research/current/epoch_bound_summary_zoom_prospective_d/PREREGISTRATION.md",
    digest: ORIGINAL_PROTOCOL_SHA256,
    expected_len: Some(14322),
};
const FROZEN_FREEZE: FrozenInput<'static> = FrozenInput {
    relative: "research/current/epoch_bound_summary_zoom_prospective_d/FREEZE_MANIFEST.json",
    digest: "d96e89f3ab54759ed47d8a7152aa4b7c3adddb3358e29ae16da4a9d2a8457955",
    expected_len: Some(3676),
};
const ACTIVE_FREEZE: FrozenInput<'static> = FrozenInput {
    relative: "research/current/epoch_bound_summary_zoom_prospective_d/FREEZE_MANIFEST_V2.json",
    digest: ACTIVE_MANIFEST_SHA256,
    expected_len: Some(2519),
};
const CERTIFICATE_NAME: &str = "campaign-source-disjointness.json";
const SCHEMA: &str = "neural-stream.summary-zoom-source-disjointness.v3";

#[derive(serde::Serialize)]
struct Counts {
    families_per_cohort: usize,
    subject_fields_per_cohort: usize,
    source_bytes_per_cohort: usize,
    questions_per_cohort: usize,
    memory_off_prompts_per_cohort: usize,
}

#[derive(serde::Serialize)]
struct Overlaps {
    family_ids: usize,
    subject_fields: usize,
    source_bytes: usize,
    questions: usize,
    memory_off_prompts: usize,
}

#[derive(serde::Serialize)]
struct HistoricalBinding {
    source_commit: &'static str,
    source_tree_oid: &'static str,
    cohort_git_blob_oid: &'static str,
    cohort_sha256: &'static str,
    overlaps: Overlaps,
}

#[derive(serde::Serialize)]
struct SourceBinding {
    schema: &'static str,
    campaign_id: &'static str,
    historical_sources: [HistoricalBinding; 4],
    prospective_commit: String,
    prospective_tree: String,
    prospective_cohort_sha256: &'static str,
    prospective_protocol_sha256: &'static str,
    prospective_manifest_sha256: &'static str,
    counts: Counts,
}

struct Identity<'a> {
    family_ids: std::collections::BTreeSet<&'a str>,
    subject_fields: std::collections::BTreeSet<(&'a str, &'a str)>,
    source_bytes: std::collections::BTreeSet<&'a [u8]>,
    expanded_rows_count: usize,
    questions: std::collections::BTreeSet<String>,
    memory_off_prompts: std::collections::BTreeSet<Vec<u8>>,
}

impl<'a> Identity<'a> {
    fn from_manifest(manifest: &'a Manifest) -> Result<Self, Box<dyn std::error::Error>> {
        let mut identity = Self {
            family_ids: std::collections::BTreeSet::new(),
            subject_fields: std::collections::BTreeSet::new(),
            source_bytes: std::collections::BTreeSet::new(),
            expanded_rows_count: 0,
            questions: std::collections::BTreeSet::new(),
            memory_off_prompts: std::collections::BTreeSet::new(),
        };
        for (family_index, family) in manifest.families.iter().enumerate() {
            identity.family_ids.insert(family.id.as_str());
            identity
                .subject_fields
                .insert((family.subject.as_str(), family.field.as_str()));
            identity
                .source_bytes
                .extend(family.source_bytes.iter().map(|bytes| bytes.as_bytes()));
            for (row_index, row) in manifest.case_rows_per_family.iter().enumerate() {
                let question = expansion::expanded_question(
                    manifest,
                    family,
                    row,
                    expansion::CasePosition {
                        family_index,
                        row_index,
                    },
                )?;
                let prompt =
                    super::super::prompt::answer(super::super::arm::MEMORY_OFF_CONTEXT, &question)?;
                identity.expanded_rows_count = identity.expanded_rows_count.saturating_add(1);
                identity.questions.insert(question);
                identity.memory_off_prompts.insert(prompt);
            }
        }
        // The 54 case rows contain intentional repeated control questions:
        // compare every production-expanded input, but expect 39 unique
        // question/prompt bytes, not 54 distinct strings.
        if !identity.has_expected_roster_cardinality() || !identity.has_expected_input_cardinality()
        {
            return Err("source certificate cohort cardinality changed".into());
        }
        Ok(identity)
    }

    fn has_expected_roster_cardinality(&self) -> bool {
        self.family_ids.len() == 9
            && self.subject_fields.len() == 9
            && self.source_bytes.len() == 72
    }

    fn has_expected_input_cardinality(&self) -> bool {
        self.expanded_rows_count == 54
            && self.questions.len() == 39
            && self.memory_off_prompts.len() == 39
    }
}

fn no_overlap(
    historical: &Identity<'_>,
    prospective: &Identity<'_>,
) -> Result<Overlaps, Box<dyn std::error::Error>> {
    let overlaps = Overlaps {
        family_ids: historical
            .family_ids
            .intersection(&prospective.family_ids)
            .count(),
        subject_fields: historical
            .subject_fields
            .intersection(&prospective.subject_fields)
            .count(),
        source_bytes: historical
            .source_bytes
            .intersection(&prospective.source_bytes)
            .count(),
        questions: historical
            .questions
            .intersection(&prospective.questions)
            .count(),
        memory_off_prompts: historical
            .memory_off_prompts
            .intersection(&prospective.memory_off_prompts)
            .count(),
    };
    if overlaps.family_ids != 0 || overlaps.subject_fields != 0 || overlaps.source_bytes != 0 {
        return Err("prospective cohort overlaps a historical committed cohort".into());
    }
    if overlaps.questions != 0 || overlaps.memory_off_prompts != 0 {
        return Err("prospective cohort overlaps a historical committed cohort".into());
    }
    Ok(overlaps)
}

fn git_output(
    checkout: &std::path::Path,
    args: &[&str],
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let output = super::super::git::command(checkout).args(args).output()?;
    if !output.status.success() {
        return Err("committed source object unavailable".into());
    }
    Ok(output.stdout)
}

fn historical_binding(
    checkout: &std::path::Path,
    historical: historical::Input,
    prospective: &Identity<'_>,
) -> Result<HistoricalBinding, Box<dyn std::error::Error>> {
    if freeze::tree_oid(checkout, historical.commit)? != historical.tree {
        return Err("historical committed tree changed".into());
    }
    let blob = git_output(
        checkout,
        &[
            "rev-parse",
            "--verify",
            &format!("{}:{}", historical.commit, historical.cohort),
        ],
    )?;
    if std::str::from_utf8(&blob)?.trim() != historical.blob {
        return Err("historical committed blob changed".into());
    }
    let bytes = git_output(
        checkout,
        &[
            "cat-file",
            "blob",
            &format!("{}:{}", historical.commit, historical.cohort),
        ],
    )?;
    if bytes.len() != historical.length_bytes || !digest_matches(&bytes, historical.sha256) {
        return Err("historical committed cohort changed".into());
    }
    let manifest: Manifest = serde_json::from_slice(&bytes)?;
    expansion::validate_manifest(&manifest)?;
    let old = Identity::from_manifest(&manifest)?;
    Ok(HistoricalBinding {
        source_commit: historical.commit,
        source_tree_oid: historical.tree,
        cohort_git_blob_oid: historical.blob,
        cohort_sha256: historical.sha256,
        overlaps: no_overlap(&old, prospective)?,
    })
}

fn expected_receipt_bytes(
    checkout: &std::path::Path,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    // This checks every source-bound path, including the generator and supervisor,
    // against HEAD. It cannot issue a certificate from a dirty pre-freeze tree.
    let prospective_commit = super::super::run::committed_source_revision()?;
    freeze::validate_committed_inputs(checkout)?;
    let prospective_dir = checkout.join("research/current/epoch_bound_summary_zoom_prospective_d");
    let prospective_blob = git_output(
        checkout,
        &[
            "cat-file",
            "blob",
            &format!("{prospective_commit}:{PROSPECTIVE_COHORT}"),
        ],
    )?;
    let protocol_blob = git_output(
        checkout,
        &[
            "cat-file",
            "blob",
            &format!("{prospective_commit}:{PROSPECTIVE_PROTOCOL}"),
        ],
    )?;
    if !digest_matches(&prospective_blob, INPUT_SHA256)
        || !digest_matches(&protocol_blob, PROTOCOL_SHA256)
    {
        return Err("prospective committed input identity changed".into());
    }
    let prospective_manifest = expansion::load_manifest(
        &prospective_dir.join("COHORT.json"),
        &prospective_dir.join("PREREGISTRATION_V2.md"),
    )?;
    let prospective = Identity::from_manifest(&prospective_manifest)?;
    let historical_sources = [
        historical_binding(checkout, historical::INPUTS[0], &prospective)?,
        historical_binding(checkout, historical::INPUTS[1], &prospective)?,
        historical_binding(checkout, historical::INPUTS[2], &prospective)?,
        historical_binding(checkout, historical::INPUTS[3], &prospective)?,
    ];
    if prospective_commit != super::super::run::committed_source_revision()? {
        return Err("committed source changed during certificate verification".into());
    }
    let certificate = SourceBinding {
        schema: SCHEMA,
        campaign_id: CAMPAIGN_ID,
        historical_sources,
        prospective_commit: prospective_commit.clone(),
        prospective_tree: freeze::tree_oid(checkout, &prospective_commit)?,
        prospective_cohort_sha256: INPUT_SHA256,
        prospective_protocol_sha256: PROTOCOL_SHA256,
        prospective_manifest_sha256: ACTIVE_FREEZE.digest,
        counts: Counts {
            families_per_cohort: 9,
            subject_fields_per_cohort: 9,
            source_bytes_per_cohort: 72,
            questions_per_cohort: 54,
            memory_off_prompts_per_cohort: 54,
        },
    };
    Ok(serde_json::to_vec(&certificate)?)
}

#[cfg(test)]
#[path = "sourceproof/tests.rs"]
mod tests;
