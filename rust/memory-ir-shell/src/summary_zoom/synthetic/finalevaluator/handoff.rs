//! Content-bound, model-free FINAL custody. No final oracle or scorer is reachable here.

use super::*;

mod public;
#[cfg(test)]
mod tests;

const PRIVATE_FILE: &str = "final-handoff.json";
const NON_CLAIMS: [&str; 4] = [
    "unscored",
    "no benefit claim",
    "e177 invalid unchanged",
    "no OS-principal custody proof",
];

#[derive(serde::Serialize)]
struct Manifest {
    schema: &'static str,
    selected_source_commit: String,
    selected_source_tree_oid: String,
    cohort_sha256: String,
    protocol_sha256: String,
    source_certificate_blake3: String,
    source_build_manifest_sha256: String,
    reviewer_role: String,
    reviewer_identity: String,
    selection_witness_sha256: String,
    final_report_sha256: String,
    arm_ledger_name: &'static str,
    arm_ledger_sha256: String,
    arm_ledger_bytes_len: u64,
    arm_ledger_blake3: String,
    arm_ledger_events: usize,
    partition_deadline_boottime_ns: u128,
    campaign_deadline_boottime_ns: u128,
    gguf_sha256: &'static str,
    ollama_executable_sha256: &'static str,
    ollama_import_manifest_sha256: &'static str,
    observed_wall_unix_ns: u128,
    final_rows: usize,
    final_charged_tokens: u64,
    campaign_charged_tokens: u64,
    final_arm_wall_ns: u128,
    campaign_arm_wall_ns: u128,
    campaign_startup_ns: u128,
    /// Binary Merkle root of length-delimited, domain-separated serialized entries.
    ordered_entries_blake3: String,
    entries: Vec<super::opening::Entry>,
}

/// Immutable inputs and separate private/public roots for the opaque FINAL seal.
pub struct FinalPaths<'a> {
    /// Frozen prospective cohort input.
    pub cohort: &'a std::path::Path,
    /// Frozen prospective protocol input.
    pub protocol: &'a std::path::Path,
    /// Owner-private FINAL partition root.
    pub final_root: &'a std::path::Path,
    /// Owner-private campaign supervisor root.
    pub supervisor_root: &'a std::path::Path,
    /// Owner-private independently observed selection witness.
    pub witness: &'a std::path::Path,
    /// Separate evidence checkout for the redacted public commitment.
    pub public_evidence_root: &'a std::path::Path,
}

/// Run ONLY from the clean, detached model-run checkout pinned to the witnessed
/// source OID. The public destination is a distinct checkout at that same OID;
/// subsequent evidence-only commits there must not advance the model-run HEAD.
pub fn seal_final(
    paths: FinalPaths<'_>,
    clock: &impl Fn() -> Result<u128, String>,
) -> Result<std::path::PathBuf, String> {
    let source = checked_source(&paths, clock)?;
    let (manifest, evidence_checkout) = build_manifest(&paths, source, clock)?;
    publish(
        manifest,
        paths.final_root,
        paths.public_evidence_root,
        &evidence_checkout,
    )
}

pub(super) struct BoundSource {
    pub(super) witnessed: super::super::finalgate::Witness,
    pub(super) source_commit: String,
    checkout: std::path::PathBuf,
    evidence_checkout: std::path::PathBuf,
    pub(super) selected_source_tree_oid: String,
    pub(super) supervisor_root: std::path::PathBuf,
}

fn checked_source(
    paths: &FinalPaths<'_>,
    clock: &impl Fn() -> Result<u128, String>,
) -> Result<BoundSource, String> {
    let supervisor_root = super::super::finalgate::checked_campaign_parent(paths.supervisor_root)?;
    fixed_final_paths(&supervisor_root, paths.final_root, paths.witness)?;
    if !paths.final_root.is_absolute()
        || paths
            .final_root
            .canonicalize()
            .map_err(|_| "private FINAL root unavailable")?
            != paths.final_root
    {
        return Err("private FINAL root must be canonical".to_string());
    }
    let source_commit = super::super::run::committed_source_revision()?;
    let evidence_checkout =
        validate_public_destination(paths.public_evidence_root, &source_commit)?;
    let checkout = checkout_root()?;
    ensure_clean_checkout(&checkout)?;
    ensure_detached_checkout(&checkout)?;
    let selected_source_tree_oid = git_revision(&checkout, "HEAD^{tree}")?;
    super::opening::deny_opened_labels(paths.final_root)?;
    let witnessed = super::super::finalgate::verify(paths.witness, clock)?;
    Ok(BoundSource {
        witnessed,
        source_commit,
        checkout,
        evidence_checkout,
        selected_source_tree_oid,
        supervisor_root,
    })
}

fn fixed_final_paths(
    parent: &std::path::Path,
    final_root: &std::path::Path,
    witness: &std::path::Path,
) -> Result<(), String> {
    if final_root != parent.join("partition-final")
        || witness != parent.join("selection-witness/selection-witness.json")
    {
        return Err("FINAL custody paths differ from fixed campaign layout".to_string());
    }
    Ok(())
}

fn build_manifest(
    paths: &FinalPaths<'_>,
    source: BoundSource,
    clock: &impl Fn() -> Result<u128, String>,
) -> Result<(Manifest, std::path::PathBuf), String> {
    let inputs = super::checks::sourceproof::certified_final_inputs(
        super::checks::sourceproof::CertificateInputs {
            cohort: paths.cohort,
            protocol: paths.protocol,
            checkout: &source.checkout,
            supervisor_root: &source.supervisor_root,
            revision: super::opening::SelectedRevision {
                commit: &source.source_commit,
                tree_oid: &source.selected_source_tree_oid,
            },
        },
    )?;
    let readback = super::opening::collect_readback(paths, &source, &inputs.cases, clock)?;
    let observed_wall_unix_ns = verify_after_readback(
        paths,
        &source,
        &readback,
        &inputs.source_certificate_blake3,
        clock,
    )?;
    let ordered_entries_blake3 = super::opening::ordered_tree(&readback.entries)?;
    Ok((
        Manifest {
            schema: "neural-stream.summary-zoom-final-handoff.v1",
            selected_source_commit: source.source_commit,
            selected_source_tree_oid: source.selected_source_tree_oid,
            cohort_sha256: inputs.cohort_sha256,
            protocol_sha256: inputs.protocol_sha256,
            source_certificate_blake3: inputs.source_certificate_blake3,
            source_build_manifest_sha256: inputs.source_build_manifest_sha256,
            reviewer_role: source.witnessed.reviewer_role,
            reviewer_identity: source.witnessed.reviewer_identity,
            selection_witness_sha256: digest(&readback.witness_bytes),
            final_report_sha256: digest(&readback.report_bytes),
            arm_ledger_name: readback.ledger.arm_ledger_name,
            arm_ledger_sha256: readback.ledger.arm_ledger_sha256,
            arm_ledger_bytes_len: readback.ledger.arm_ledger_bytes_len,
            arm_ledger_blake3: readback.ledger.arm_ledger_blake3,
            arm_ledger_events: readback.ledger.arm_ledger_events,
            partition_deadline_boottime_ns: readback.ledger.partition_deadline_boottime_ns,
            campaign_deadline_boottime_ns: readback.ledger.campaign_deadline_boottime_ns,
            gguf_sha256: super::super::model::REVISION_HEX,
            ollama_executable_sha256: super::super::model::EXECUTABLE_HEX,
            ollama_import_manifest_sha256: super::super::model::MANIFEST_HEX,
            observed_wall_unix_ns,
            final_rows: readback.entries.len(),
            final_charged_tokens: readback.charged_tokens,
            campaign_charged_tokens: readback.campaign_charged_tokens,
            final_arm_wall_ns: readback.final_wall_ns,
            campaign_arm_wall_ns: readback.campaign_arm_wall_ns,
            campaign_startup_ns: readback.campaign_startup_ns,
            ordered_entries_blake3,
            entries: readback.entries,
        },
        source.evidence_checkout,
    ))
}

fn verify_after_readback(
    paths: &FinalPaths<'_>,
    source: &BoundSource,
    readback: &super::opening::Readback,
    source_certificate_blake3: &str,
    clock: &impl Fn() -> Result<u128, String>,
) -> Result<u128, String> {
    super::checks::unchanged_private(
        paths.witness.parent().ok_or("witness root missing")?,
        "selection-witness.json",
        &readback.witness_bytes,
    )?;
    super::checks::unchanged_private(
        paths.final_root,
        "partition-summary.json",
        &readback.report_bytes,
    )?;
    let observed_wall_unix_ns =
        super::checks::observed_after_readback(clock, readback.started_readback)?;
    super::opening::unchanged_source(
        &source.checkout,
        &source.evidence_checkout,
        super::opening::SelectedRevision {
            commit: &source.source_commit,
            tree_oid: &source.selected_source_tree_oid,
        },
    )?;
    ensure_certificate_unchanged(&source.supervisor_root, source_certificate_blake3)?;
    Ok(observed_wall_unix_ns)
}

fn ensure_certificate_unchanged(
    supervisor_root: &std::path::Path,
    source_certificate_blake3: &str,
) -> Result<(), String> {
    let certificate_bytes = super::super::finalgate::read_private(
        supervisor_root,
        "campaign-source-disjointness.json",
    )?;
    if blake3::hash(&certificate_bytes).to_hex().as_str() != source_certificate_blake3 {
        return Err("source certificate changed during FINAL readback".to_string());
    }
    Ok(())
}

fn publish(
    manifest: Manifest,
    final_root: &std::path::Path,
    public_evidence_root: &std::path::Path,
    evidence_checkout: &std::path::Path,
) -> Result<std::path::PathBuf, String> {
    let private_bytes = serde_json::to_vec(&manifest).map_err(|_| "handoff encoding failed")?;
    let private_manifest_blake3 = blake3::hash(&private_bytes).to_hex().to_string();
    let public = public::projection(&manifest, private_manifest_blake3);
    let public_bytes =
        serde_json::to_vec_pretty(&public).map_err(|_| "public receipt encoding failed")?;
    // All 108 rows and exact calls were authenticated and read back before either
    // publication. An existing private manifest or public directory is never restamped.
    let directory = private_directory(final_root)?;
    super::collection::verify_effects(final_root, &manifest.entries)?;
    let now = super::super::clock::boottime_now_ns()?;
    if now >= manifest.partition_deadline_boottime_ns
        || now >= manifest.campaign_deadline_boottime_ns
    {
        return Err("FINAL effects could not be double-read before supervisor deadline".into());
    }
    super::super::audit::write_private(&directory, PRIVATE_FILE, &private_bytes)
        .map_err(|_| "private FINAL handoff already sealed or readback failed")?;
    if super::super::run::committed_source_revision()? != manifest.selected_source_commit
        || git_revision(evidence_checkout, "HEAD")? != manifest.selected_source_commit
    {
        return Err("source or evidence checkout moved before public receipt".to_string());
    }
    publish_public(public_evidence_root, &public_bytes)?;
    Ok(public_evidence_root.join(PUBLIC_FILE))
}
