pub(super) fn root_bindings(
    roots: neural_stream_memory_ir_core::successor::TrustRoots,
) -> Vec<(String, String)> {
    neural_stream_memory_ir_core::successor::TrustRoot::ALL
        .iter()
        .map(|root| {
            (
                format!("{root:?}"),
                super::super::artifacts::hex(roots.identity(*root)),
            )
        })
        .collect()
}

pub(super) fn roles() -> Vec<(String, String)> {
    ["proposer", "reviewer", "verifier", "judge", "promoter"]
        .iter()
        .map(|role| {
            (
                role.to_string(),
                super::super::artifacts::hex(super::super::artifacts::named(&format!(
                    "lab-role:{role}"
                ))),
            )
        })
        .collect()
}

pub(super) fn non_claims() -> Vec<String> {
    [
        "bounded data-only symbolic cohort, not arbitrary code isolation",
        "logical roles are not independent human or AI reviewers",
        "no production keys or signing interface",
        "successful replay-port calls are counted separately from negative control probes",
        "canonical bytes do not grant authenticity or promotion authority",
        "no unbounded RSI, intelligence growth, neural training, or production recovery claim",
        "surface risk is cohort-bound advisory evidence only",
        "diagnostic merge cannot alter completed productivity metrics",
    ]
    .iter()
    .map(|value| value.to_string())
    .collect()
}
