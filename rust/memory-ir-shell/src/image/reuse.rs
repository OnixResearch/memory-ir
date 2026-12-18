/// Exact reviewed Animus source revision.
pub const ANIMUS_REVISION: &str = "4f08f89d652a6e6c83b2a41fd9d3c7651daf5d68";

/// One explicit compatibility decision for an Animus contract surface.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Row {
    /// Reviewed contract family.
    pub contract: &'static str,
    /// Compatibility disposition.
    pub disposition: &'static str,
    /// Neural Stream owner that retains domain policy.
    pub authority_owner: &'static str,
    /// Exact revision reviewed.
    pub revision: &'static str,
    /// Scope limit.
    pub non_claim: &'static str,
}

/// Return the reviewed profile, budget, context, eval, and provenance decisions.
#[must_use]
pub fn decisions() -> Vec<Row> {
    vec![
        Row {
            contract: "model-runtime-profile",
            disposition: "shell-projection-compatible",
            authority_owner: "neural-stream-image-policy",
            revision: ANIMUS_REVISION,
            non_claim: "runtime profile does not select or admit memory artifacts",
        },
        Row {
            contract: "retrieval-budget",
            disposition: "pattern-compatible-local-core-owner",
            authority_owner: "neural-stream-image-budget",
            revision: ANIMUS_REVISION,
            non_claim: "similar integer fields do not transfer linker budget policy",
        },
        Row {
            contract: "context-reference",
            disposition: "shell-projection-compatible",
            authority_owner: "neural-stream-image-policy",
            revision: ANIMUS_REVISION,
            non_claim: "context references grant no retrieval or effect authority",
        },
        Row {
            contract: "eval-core",
            disposition: "matched-fixture-pattern-only",
            authority_owner: "neural-stream-benefit-policy",
            revision: ANIMUS_REVISION,
            non_claim: "fixture parity does not establish external benchmark validity",
        },
        Row {
            contract: "provenance-ledger",
            disposition: "identity-linkage-compatible",
            authority_owner: "memory-ir-artifact-owner",
            revision: ANIMUS_REVISION,
            non_claim: "provenance linkage does not prove artifact truth",
        },
    ]
}
