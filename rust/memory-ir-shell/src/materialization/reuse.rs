//! Reviewed cohort bindings for the parametric-memory pilot.
//!
//! Admission here is a recorded reviewed decision with its activation gate
//! preserved. It grants no native execution, issuer authenticity, GPU
//! authority, deployment, or operator decision.

/// Owned bounded Animus host cohort pinned by the shell manifest.
pub const ANIMUS_HOST_REVISION: &str = "eff17736a6330cfe8f5d8fec2d986b65ff885f8d";
/// Admitted Animus session/capability cohort pinned by the shell manifest.
pub const ANIMUS_CONTRACT_REVISION: &str = "4f08f89d652a6e6c83b2a41fd9d3c7651daf5d68";
/// Reviewed native-tested Mantle revision from the component registry.
pub const MANTLE_NATIVE_REVISION: &str = "7126fc98b86c6b49ff1247aeaf39bf92e0fb89ac";
/// Inspection-only Mantle contract revision pinned by the shell manifest.
pub const MANTLE_INTERCHANGE_REVISION: &str = "7dfd37f155dab6e47c18dfd4b3e23f6320459e5a";
/// Qualified child-process mechanics cohort.
pub const BOUNDED_EXEC_REVISION: &str = "29dac88ecded94457572db3fdfaaaab95fa91525";
/// Qualified OnixOS operator-configuration cohort.
pub const ONIXOS_REVISION: &str = "709d66ebe398277fc6591ca27c17551983713f05";
/// Qualified Onix Artifact cohort, retained without an activation request.
pub const ONIX_ARTIFACT_REVISION: &str = "e41340bec587b6d049b5cc518ec7db925dde84be";

/// One reviewed cohort decision. Every row keeps an open activation gate.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Row {
    /// Reviewed mechanism family.
    pub mechanism: &'static str,
    /// Exact published revision, or the unchanged deferred revision.
    pub revision: &'static str,
    /// Registry decision observed for this component.
    pub decision: &'static str,
    /// Neural Stream owner that retains domain policy.
    pub authority_owner: &'static str,
    /// Whether this slice activates the mechanism.
    pub activated: bool,
    /// Exact activation gate that remains open.
    pub activation_gate: &'static str,
    /// Scope limit for this row.
    pub non_claim: &'static str,
}

/// Animus, Bounded Exec, and Mantle reviewed rows.
#[must_use]
pub fn animus_rows() -> Vec<Row> {
    vec![
        Row {
            mechanism: "animus-runtime-contracts",
            revision: ANIMUS_HOST_REVISION,
            decision: "admitted",
            authority_owner: "neural-stream-application-shell",
            activated: false,
            activation_gate: "an owning shell must supply the exact child-process request, resource limits, and captured-output meaning",
            non_claim: "source identity does not grant native authenticity or input admission",
        },
        Row {
            mechanism: "animus-session-and-capability-contracts",
            revision: ANIMUS_CONTRACT_REVISION,
            decision: "admitted",
            authority_owner: "neural-stream-application-shell",
            activated: false,
            activation_gate: "a live authorization service must authenticate the exact seal and retain revocation custody",
            non_claim: "a sealed planning decision does not prove execution or effect enforcement",
        },
        Row {
            mechanism: "bounded-exec",
            revision: BOUNDED_EXEC_REVISION,
            decision: "qualified",
            authority_owner: "neural-stream-application-shell",
            activated: false,
            activation_gate: "an owning shell defines an exact child-process request and output meaning",
            non_claim: "bounded child mechanics do not prove sandbox, authorization, or materialization",
        },
        Row {
            mechanism: "mantle-materialization",
            revision: MANTLE_NATIVE_REVISION,
            decision: "qualified",
            authority_owner: "neural-stream-materialization-policy",
            activated: false,
            activation_gate: "the native adapter resolves all nine request bindings and verifies current executable, worker, store, and observed output contents",
            non_claim: "a native-tested fixture pass is not consumer-store or fresh-training evidence",
        },
        Row {
            mechanism: "mantle-inspection-contract",
            revision: MANTLE_INTERCHANGE_REVISION,
            decision: "qualified",
            authority_owner: "neural-stream-materialization-policy",
            activated: false,
            activation_gate: "an authenticated execution witness must bind the exact request, outputs, and resource limits",
            non_claim: "interchange validation reads no product and issues no witness",
        },
    ]
}

/// Cap Root, publication, deployment, and Artifact reviewed rows.
#[must_use]
pub fn effect_rows() -> Vec<Row> {
    let rows = vec![
        Row {
            mechanism: "cap-root-lexical-admission",
            revision: ANIMUS_CONTRACT_REVISION,
            decision: "qualified",
            authority_owner: "neural-stream-filesystem-shell",
            activated: false,
            activation_gate: "a shell owns a capability directory handle and exact mutation policy",
            non_claim: "single-leaf path admission does not enumerate or register a store",
        },
        Row {
            mechanism: "durable-file-publication",
            revision: ANIMUS_CONTRACT_REVISION,
            decision: "qualified",
            authority_owner: "neural-stream-publication-shell",
            activated: false,
            activation_gate: "one manifest, receipt, active pointer, or invocation intent needs durable publication under an admitted directory",
            non_claim: "one-file publication is not a transaction, root registry, or global replay proof",
        },
        Row {
            mechanism: "onixos-deployment",
            revision: ONIXOS_REVISION,
            decision: "qualified",
            authority_owner: "deployment-operator",
            activated: false,
            activation_gate: "an operator selects a concrete OnixOS deployment",
            non_claim: "this slice performs no deployment, GPU placement, or credential scope change",
        },
        Row {
            mechanism: "onix-artifact",
            revision: ONIX_ARTIFACT_REVISION,
            decision: "qualified",
            authority_owner: "neural-stream-release-policy",
            activated: false,
            activation_gate: "an exact signature binding or transfer contract is required",
            non_claim: "no signature or transfer contract is required by this pilot",
        },
    ];
    assert_eq!(rows.len(), 4);
    assert!(rows.iter().all(|row| !row.activated));
    rows
}

/// Return the reviewed mechanism rows in frozen order.
#[must_use]
pub fn decisions() -> Vec<Row> {
    let mut rows = animus_rows();
    rows.extend(effect_rows());
    assert_eq!(rows.len(), 9);
    rows
}
