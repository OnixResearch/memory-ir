/// Explicit shell or domain failure, never an empirical success verdict.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Error {
    /// Deterministic policy rejection.
    Domain(neural_stream_memory_ir_core::successor::Error),
    /// Canonical bytes or content identity did not match.
    Binding,
    /// An external input or isolated control failed.
    Control(&'static str),
    /// Exact failed bounded control observations.
    FailedControls(Vec<String>),
}

impl From<neural_stream_memory_ir_core::successor::Error> for Error {
    fn from(error: neural_stream_memory_ir_core::successor::Error) -> Self {
        Self::Domain(error)
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct ReplayRow {
    pub program: [u8; 2],
    pub split: u8,
    pub binding: String,
    pub tasks_binding: String,
    pub budget: [u64; 2],
    pub outputs: Vec<(Option<u16>, Option<u16>, u32)>,
    pub work: [u32; 4],
    pub score: [u32; 3],
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct BranchRow {
    pub artifact: String,
    pub parent: String,
    pub program: [u8; 2],
    pub generation: u8,
    pub slot: u8,
    pub family: String,
    pub proposer_view: Vec<(String, Option<(u32, u32)>)>,
    pub prescreen: ReplayRow,
    pub development: Option<ReplayRow>,
    pub regression: bool,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct PortfolioRow {
    pub root: String,
    pub program: [u8; 2],
    pub best: [u8; 2],
    pub root_development: ReplayRow,
    pub branches: Vec<BranchRow>,
    pub productivity: u32,
    pub denominator: u32,
    pub best_gain: u32,
    pub rejected: u32,
    pub advisory_risk: Vec<(String, String, u32, u32)>,
    pub selection: ReplayRow,
    pub final_rows: ReplayRow,
    pub best_selection: ReplayRow,
    pub best_final: ReplayRow,
}

/// Actual bounded experiment observations, never runtime promotion authority.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "successor-campaign")]
pub struct Campaign {
    pub(super) schema: String,
    pub(super) preregistration: String,
    pub(super) portfolios: Vec<PortfolioRow>,
    pub(super) artifacts: Vec<(String, Vec<u8>)>,
    pub(super) merge: ReplayRow,
    pub(super) merge_sources: [String; 2],
    pub(super) trace_views: Vec<(String, Option<(u32, u32)>)>,
    pub(super) controls: Vec<(String, bool, String)>,
    pub(super) empirical_verdict: String,
    pub(super) release_state: String,
    pub(super) promotion_denial: String,
    pub(super) evaluation_calls: u32,
    pub(super) verification_calls: u32,
    pub(super) roots: Vec<(String, String)>,
    pub(super) roles: Vec<(String, String)>,
    pub(super) non_claims: Vec<String>,
}

impl Campaign {
    /// Count retained descendants, rejecting out-of-range inspection input.
    pub fn branch_count(&self) -> Result<u32, Error> {
        self.portfolios.iter().try_fold(0_u32, |count, row| {
            let next = u32::try_from(row.branches.len()).map_err(|_| Error::Binding)?;
            count.checked_add(next).ok_or(Error::Binding)
        })
    }
    /// Every frozen positive and negative control must be present exactly once,
    /// in any order, and every row must pass.
    #[must_use]
    pub fn controls_passed(&self) -> bool {
        let names = self
            .controls
            .iter()
            .map(|row| row.0.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        self.controls.len() == super::controls::NAMES.len()
            && names == super::controls::NAMES.into_iter().collect()
            && self.controls.iter().all(|row| row.1)
    }
    /// Empirical result, separate from current production release authority.
    #[must_use]
    pub fn verdict(&self) -> &str {
        &self.empirical_verdict
    }
    /// Release remains controlled by external authority.
    #[must_use]
    pub fn release_state(&self) -> &str {
        &self.release_state
    }
}
