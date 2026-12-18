#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PolicyWire {
    pub schema: String,
    pub source_scopes: Vec<SourceScopeWire>,
    pub temporal: TemporalWire,
    pub conflict: ConflictWire,
    pub resolver_capabilities: Vec<String>,
    pub abstention: AbstentionWire,
    pub reopening: ReopeningWire,
    pub stable_ordering: String,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SourceScopeWire {
    pub authority: String,
    pub scope: String,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TemporalWire {
    pub max_age_seconds: i64,
    pub require_current_time: bool,
}

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(transparent)]
pub(super) struct WireSupportCount(u16);

impl WireSupportCount {
    pub(super) const fn count(self) -> u16 {
        self.0
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ConflictWire {
    pub grouping: String,
    pub equivalence: String,
    pub minimum_support: WireSupportCount,
    pub counterexample_veto: bool,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AbstentionWire {
    pub on_equal_support: bool,
    pub on_insufficient_support: bool,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReopeningWire {
    pub on_evidence_retraction: bool,
    pub on_support_invalidation: bool,
    pub on_temporal_expiry: bool,
    pub on_policy_drift: bool,
}

/// Nickel Export manifest.
///
/// The exporter derives `manifest_identity` as BLAKE3 of the manifest's
/// compact JSON without that field. The manifest structs declare their fields
/// in the exporter's order and serialize every field but that one, so
/// serializing this value with `serde_json::to_vec` reproduces those bytes.
#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ExportManifestWire {
    pub schema: String,
    pub generator: String,
    pub evaluator: EvaluatorWire,
    pub exports: Vec<ExportReceiptWire>,
    #[serde(skip_serializing)]
    pub manifest_identity: String,
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ExportReceiptWire {
    pub schema: String,
    pub family_id: String,
    pub source: FileIdentityWire,
    pub dependencies: Vec<FileIdentityWire>,
    pub import_paths: Vec<String>,
    pub selector: String,
    pub contract: String,
    pub format: String,
    pub output: FileIdentityWire,
    pub evaluator: EvaluatorWire,
    pub diagnostics: Vec<serde_json::Value>,
    pub non_claim: String,
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FileIdentityWire {
    pub path: String,
    pub identity: String,
    pub bytes: u64,
}

#[derive(serde::Deserialize, serde::Serialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct EvaluatorWire {
    pub identity: String,
    pub version: String,
    pub options: Vec<String>,
    pub import_path_policy: String,
}
