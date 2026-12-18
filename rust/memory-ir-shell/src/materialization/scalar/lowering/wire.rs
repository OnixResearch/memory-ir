/// Closed scalar-only subset of the pinned native evaluator output.
/// This is not mantle-build-contract::BuildObservation or an execution receipt.
#[derive(serde::Deserialize, Debug, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Evaluation {
    pub addressing_mode: String,
    pub args: Vec<String>,
    pub builder: String,
    pub dynamic_plan_outputs: Vec<String>,
    pub env: std::collections::BTreeMap<String, String>,
    pub inputs: Vec<String>,
    pub name: String,
    pub outputs: Vec<String>,
    pub sandbox: String,
    pub system: String,
}
