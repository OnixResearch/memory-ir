//! Verify independent H7/H75/H4cc/Hefe disjointness before sealed FINAL custody.

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceCertificate {
    schema: String,
    campaign_id: String,
    historical_sources: [HistoricalCertificate; 4],
    prospective_commit: String,
    prospective_tree: String,
    prospective_cohort_sha256: String,
    prospective_protocol_sha256: String,
    prospective_manifest_sha256: String,
    counts: CertificateCounts,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct HistoricalCertificate {
    source_commit: String,
    source_tree_oid: String,
    cohort_git_blob_oid: String,
    cohort_sha256: String,
    overlaps: CertificateOverlaps,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CertificateOverlaps {
    family_ids: usize,
    subject_fields: usize,
    source_bytes: usize,
    questions: usize,
    memory_off_prompts: usize,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CertificateCounts {
    families_per_cohort: usize,
    subject_fields_per_cohort: usize,
    source_bytes_per_cohort: usize,
    questions_per_cohort: usize,
    memory_off_prompts_per_cohort: usize,
}

struct CertificateSelection<'a> {
    commit: &'a str,
    tree_oid: &'a str,
    cohort_sha256: &'a str,
    protocol_sha256: &'a str,
}

const HISTORICAL_EXPECTED: [(&str, &str, &str, &str); 4] = [
    (
        "7dfe74a4db4d57578cf5283589e01884fca8def6",
        "8ab72ebc4412f82e561173039fd85a089d65bcab",
        "15d7b2b5ab6ede5ae06415ecedb660f1f2c33568",
        "618f533eb32d88f833575793864723fd52e1ef39417055d5705fb99ca0cdb3d2",
    ),
    (
        "75fdebde0081e1ff8f084bfa48d62416a889bd3b",
        "9be8f7ff526f6ff3bf457023dd87c777f6bbc57b",
        "b485cd6ef8367ded1c92b3084255113ca8da40d4",
        "a19960d88eeaa1788bd397ea0ad57df3be3b39c18411bd832fafcc13d32d2799",
    ),
    (
        "4cc3af409156527eba1c4cca487473792f0a536a",
        "80a84dbf03d80b3ed27446dd2b1762aa178b5edc",
        "125ab0d6902397e0fcd3a4b34fe29fd9ac7088f3",
        "941860a46b5a67038f9a2b7cda68cf869b268b61b7db7441209037a71bb45ef1",
    ),
    (
        "efe3c568c9358b0cf5192d35480a71bd6f26751f",
        "0b04a3a1ccede720e252f5d3b7d0b8c49f1febec",
        "630bad1a7ffb494dd2875ff0a872e6ffcd649137",
        "6c7581f7e66e1514c09e849b858409f41bdac9be726701cf343ecb7b971e2520",
    ),
];

fn is_selected_certificate(
    certificate: &SourceCertificate,
    selection: &CertificateSelection<'_>,
) -> bool {
    if certificate.schema != "neural-stream.summary-zoom-source-disjointness.v3" {
        return false;
    }
    if certificate.campaign_id != "summary-zoom-prospective-20261007-d" {
        return false;
    }
    has_historical_bindings(&certificate.historical_sources)
        && has_selected_inputs(certificate, selection)
}

fn has_historical_bindings(sources: &[HistoricalCertificate; 4]) -> bool {
    sources
        .iter()
        .zip(HISTORICAL_EXPECTED)
        .all(|(bound, (commit, tree, blob, sha))| {
            bound.source_commit == commit
                && bound.source_tree_oid == tree
                && bound.cohort_git_blob_oid == blob
                && bound.cohort_sha256 == sha
                && bound.overlaps.family_ids == 0
                && bound.overlaps.subject_fields == 0
                && bound.overlaps.source_bytes == 0
                && bound.overlaps.questions == 0
                && bound.overlaps.memory_off_prompts == 0
        })
}

fn has_selected_inputs(
    certificate: &SourceCertificate,
    selection: &CertificateSelection<'_>,
) -> bool {
    let has_prospective_binding = certificate.prospective_commit == selection.commit
        && certificate.prospective_tree == selection.tree_oid
        && certificate.prospective_cohort_sha256 == selection.cohort_sha256
        && certificate.prospective_protocol_sha256 == selection.protocol_sha256
        && certificate.prospective_manifest_sha256
            == super::super::super::cases::ACTIVE_MANIFEST_SHA256;
    let has_exact_counts = certificate.counts.families_per_cohort == 9
        && certificate.counts.subject_fields_per_cohort == 9
        && certificate.counts.source_bytes_per_cohort == 72
        && certificate.counts.questions_per_cohort == 54
        && certificate.counts.memory_off_prompts_per_cohort == 54;
    has_prospective_binding && has_exact_counts
}

/// Verify the full H7/H75/H4cc/Hefe-vs-prospective comparator, not a plausible
/// certificate fabricated from selected source OIDs.
fn verified_source_certificate(
    checkout: &std::path::Path,
    supervisor_root: &std::path::Path,
    selection: CertificateSelection<'_>,
) -> Result<(String, String), String> {
    let clock_bytes =
        super::super::super::finalgate::read_private(supervisor_root, "campaign-clock.json")?;
    let clock: serde_json::Value =
        serde_json::from_slice(&clock_bytes).map_err(|_| "source certificate clock malformed")?;
    if clock["source_commit"] != selection.commit || clock["source_tree_oid"] != selection.tree_oid
    {
        return Err("source certificate clock differs from selected H/tree".to_string());
    }
    let verifier =
        super::super::super::cases::sourceproof::custody::manifest::verified_build_claim(
            checkout, &clock,
        )?;
    let output = std::process::Command::new(&verifier)
        .args(["--verify", "--campaign-parent"])
        .arg(supervisor_root)
        .output()
        .map_err(|_| "separate source certificate verification unavailable")?;
    let bytes = super::super::super::finalgate::read_private(
        supervisor_root,
        "campaign-source-disjointness.json",
    )?;
    let source_certificate_blake3 = blake3::hash(&bytes).to_hex().to_string();
    if !output.status.success()
        || output.stdout
            != format!("source_certificate_blake3={source_certificate_blake3}\n").as_bytes()
    {
        return Err("independent source disjointness verification failed".to_string());
    }
    let certificate: SourceCertificate =
        serde_json::from_slice(&bytes).map_err(|_| "source disjointness certificate malformed")?;
    if !is_selected_certificate(&certificate, &selection) {
        return Err("source disjointness certificate differs from selected inputs".to_string());
    }
    let manifest_sha256 = clock["source_build_manifest_sha256"]
        .as_str()
        .ok_or("tag-bound build manifest SHA absent")?
        .to_owned();
    Ok((source_certificate_blake3, manifest_sha256))
}

pub(in crate::summary_zoom::synthetic::finalevaluator) struct CertificateInputs<'a> {
    pub(in crate::summary_zoom::synthetic::finalevaluator) cohort: &'a std::path::Path,
    pub(in crate::summary_zoom::synthetic::finalevaluator) protocol: &'a std::path::Path,
    pub(in crate::summary_zoom::synthetic::finalevaluator) checkout: &'a std::path::Path,
    pub(in crate::summary_zoom::synthetic::finalevaluator) supervisor_root: &'a std::path::Path,
    pub(in crate::summary_zoom::synthetic::finalevaluator) revision:
        super::super::opening::SelectedRevision<'a>,
}

pub(in crate::summary_zoom::synthetic::finalevaluator) struct CertifiedInputs {
    pub(in crate::summary_zoom::synthetic::finalevaluator) cases:
        Vec<super::super::super::cases::Case>,
    pub(in crate::summary_zoom::synthetic::finalevaluator) cohort_sha256: String,
    pub(in crate::summary_zoom::synthetic::finalevaluator) protocol_sha256: String,
    pub(in crate::summary_zoom::synthetic::finalevaluator) source_certificate_blake3: String,
    pub(in crate::summary_zoom::synthetic::finalevaluator) source_build_manifest_sha256: String,
}

pub(in crate::summary_zoom::synthetic::finalevaluator) fn certified_final_inputs(
    inputs: CertificateInputs<'_>,
) -> Result<CertifiedInputs, String> {
    let cases = super::super::super::cases::load(
        inputs.cohort,
        inputs.protocol,
        super::super::super::cases::Partition::Final,
    )
    .map_err(|_| "committed final input seal unavailable")?;
    let cohort_sha256 = super::super::digest(
        &std::fs::read(inputs.cohort).map_err(|_| "cohort bytes unavailable")?,
    );
    let protocol_sha256 = super::super::digest(
        &std::fs::read(inputs.protocol).map_err(|_| "protocol bytes unavailable")?,
    );
    let (source_certificate_blake3, source_build_manifest_sha256) = verified_source_certificate(
        inputs.checkout,
        inputs.supervisor_root,
        CertificateSelection {
            commit: inputs.revision.commit,
            tree_oid: inputs.revision.tree_oid,
            cohort_sha256: &cohort_sha256,
            protocol_sha256: &protocol_sha256,
        },
    )?;
    Ok(CertifiedInputs {
        cases,
        cohort_sha256,
        protocol_sha256,
        source_certificate_blake3,
        source_build_manifest_sha256,
    })
}
