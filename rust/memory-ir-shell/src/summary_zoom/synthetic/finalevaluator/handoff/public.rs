//! Project a sealed private FINAL manifest into its redacted public commitment.

use super::*;

pub(super) fn projection(
    manifest: &Manifest,
    private_manifest_blake3: String,
) -> super::super::opening::PublicReceipt<'_> {
    super::super::opening::PublicReceipt {
        schema: "neural-stream.summary-zoom-final-handoff-public.v1",
        selected_source_commit: &manifest.selected_source_commit,
        selected_source_tree_oid: &manifest.selected_source_tree_oid,
        cohort_sha256: &manifest.cohort_sha256,
        protocol_sha256: &manifest.protocol_sha256,
        source_build_manifest_sha256: &manifest.source_build_manifest_sha256,
        selection_witness_sha256: &manifest.selection_witness_sha256,
        final_report_sha256: &manifest.final_report_sha256,
        private_manifest_blake3,
        final_rows: manifest.final_rows,
        final_charged_tokens: manifest.final_charged_tokens,
        campaign_charged_tokens: manifest.campaign_charged_tokens,
        final_arm_wall_ns: manifest.final_arm_wall_ns,
        campaign_arm_wall_ns: manifest.campaign_arm_wall_ns,
        campaign_startup_ns: manifest.campaign_startup_ns,
        non_claims: NON_CLAIMS,
    }
}
