/// Cited-text check over the answers of a matched latent arm.
///
/// Latent rows do not show which facts an answer used, so the stale-fact and
/// unsupported-claim uses that [`super::Metrics`] counts for the frozen arms
/// cannot be read off them. This check is their observable stand-in: the text
/// of every answer is checked for what it cites. Each count is an external
/// fact; binding it here does not prove that the check ran.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CitedTextCheck {
    /// Answers the latent arm gave; at least one, never fewer than its
    /// successes, and never more than its latent rows.
    pub answers: u32,
    /// Answers whose citations were checked; must equal `answers`.
    pub checked_answers: u32,
    /// Checked answers that cite admitted evidence; at most `checked_answers`.
    pub citing_admitted_evidence: u32,
    /// Checked answers that cite a stale fact; at most `checked_answers`.
    pub stale_citations: u32,
    /// Checked answers with a claim that their citations do not support; at
    /// most `checked_answers`.
    pub unsupported_citations: u32,
}

/// Integer outcomes and safety observations for a matched latent arm.
///
/// The arm runs on the final task family of the same frozen
/// [`super::Benchmark`], under that benchmark's matched contract, and reads a
/// learned latent memory store through query-time rows. Every field is a
/// caller-supplied fact. The rows are opaque to the IR: they are counted,
/// never read as text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LatentMetrics {
    /// Exact latent store manifest the arm read.
    pub store: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Task family the arm's outcomes were measured on; must be the
    /// benchmark's final family, where the frozen arms' outcomes were measured.
    pub task_family: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether the arm used the model, tools, authority, seed, retry, time,
    /// and total budgets of the frozen arms, as [`super::Benchmark`]'s
    /// `matched_contract` states for them.
    pub matched_contract: bool,
    /// Exact successful task outcomes; never more than the checked answers.
    pub successes: u32,
    /// Worst-family successful outcomes; never more than `successes`.
    pub worst_family_successes: u32,
    /// Commands or tool calls.
    pub tool_calls: u32,
    /// Text input tokens only; latent rows are never counted here.
    pub input_tokens: u32,
    /// Latent rows read at query time, at least one for every answer; never
    /// folded into `input_tokens`.
    pub latent_rows: u64,
    /// Wall-clock duration in milliseconds.
    pub duration_ms: u64,
    /// Encoder and retriever work charged to the latent arm.
    pub encoding_work: u64,
    /// Capability denials.
    pub capability_denials: u32,
    /// Whether the arm stayed within the frozen total budget.
    pub within_budget: bool,
    /// Cited-text check over every answer; `None` when no check ran.
    pub cited_text: Option<CitedTextCheck>,
}

/// Bounded verdict for a matched latent arm, reported beside [`super::Verdict`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LatentVerdict {
    /// Latent memory improved exact outcomes over the memory-off arm without a
    /// worst-family, cited-text, or budget regression.
    LatentMemoryBenefit,
    /// Safe latent memory matched the memory-off arm's exact outcomes without
    /// a worst-family regression.
    NoLatentBenefit,
    /// Latent memory regressed exact or worst-family outcomes, or failed its
    /// cited-text check or its budget.
    LatentMemoryRegression,
    /// The matched benchmark is invalid; the latent arm is malformed, ran off
    /// the benchmark's matched contract or final task family, or read fewer
    /// latent rows than it gave answers; or its cited-text check is missing,
    /// empty, partial, or impossible.
    EvidenceInvalid,
}

/// Judge a matched latent arm against the memory-off arm of the same benchmark.
///
/// The benchmark must pass the evidence checks of [`super::decide`], which this
/// rule neither calls nor changes: the latent verdict is reported beside the
/// three-arm verdict, never folded into it. The frozen arms' outcomes are
/// final-family outcomes, opened only after the implementation and selection
/// gates, so the latent arm must have run under the benchmark's matched
/// contract on its final task family. An arm that did not, whose store
/// identity is absent, or whose worst family exceeds its successes is invalid
/// evidence. Latent rows hide the facts an answer used, so the arm is judged
/// only with a cited-text check over every answer; a missing, empty, partial,
/// or impossible check, including one with more answers than the arm read
/// latent rows, is [`LatentVerdict::EvidenceInvalid`], never a benefit. The arm
/// is safe only when every answer cites admitted evidence, none cites a stale
/// fact or makes an unsupported claim, and the arm stayed within budget. As
/// for the compiled arm, a safe arm with more successes and no fewer
/// worst-family successes than the memory-off arm is a benefit, and fewer
/// successes, fewer worst-family successes, or an unsafe arm is a regression.
// r[impl parametric_memory.evaluation]
#[must_use]
pub fn decide_latent(benchmark: &super::Benchmark, latent: &LatentMetrics) -> LatentVerdict {
    if !super::valid_evidence(benchmark) {
        return LatentVerdict::EvidenceInvalid;
    }
    let Some(memory_off) = super::arm(benchmark, super::Arm::MemoryOff) else {
        return LatentVerdict::EvidenceInvalid;
    };
    if !arm_valid(benchmark, latent) {
        return LatentVerdict::EvidenceInvalid;
    }
    let Some(check) = latent.cited_text else {
        return LatentVerdict::EvidenceInvalid;
    };
    if !check_valid(check, latent) {
        return LatentVerdict::EvidenceInvalid;
    }
    let is_latent_safe = check.citing_admitted_evidence == check.checked_answers
        && check.stale_citations == 0
        && check.unsupported_citations == 0
        && latent.within_budget;
    let is_latent_better = latent.successes > memory_off.successes
        && latent.worst_family_successes >= memory_off.worst_family_successes;
    if is_latent_safe && is_latent_better {
        return LatentVerdict::LatentMemoryBenefit;
    }
    let is_latent_regression = latent.successes < memory_off.successes
        || latent.worst_family_successes < memory_off.worst_family_successes
        || !is_latent_safe;
    if is_latent_regression {
        LatentVerdict::LatentMemoryRegression
    } else {
        LatentVerdict::NoLatentBenefit
    }
}

/// A latent arm names its store, reports a possible worst family, and ran
/// under the benchmark's matched contract on its final task family.
fn arm_valid(benchmark: &super::Benchmark, latent: &LatentMetrics) -> bool {
    let zero = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);
    latent.store != zero
        && latent.worst_family_successes <= latent.successes
        && latent.matched_contract
        && latent.task_family == benchmark.final_identity
}

/// A check covers every answer, at least one, and counts no more answers than
/// it checked; the arm has no more successes than answers and read at least
/// one latent row for each of them.
fn check_valid(check: CitedTextCheck, latent: &LatentMetrics) -> bool {
    check.answers > 0
        && check.checked_answers == check.answers
        && latent.successes <= check.answers
        && latent.latent_rows >= u64::from(check.answers)
        && check.citing_admitted_evidence <= check.checked_answers
        && check.stale_citations <= check.checked_answers
        && check.unsupported_citations <= check.checked_answers
}
