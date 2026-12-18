//! Preregistered matched benefit verdicts over explicit integer observations.
//!
//! [`decide`](crate::memory_benefit::decide) judges exactly the three frozen
//! arms of a benchmark: memory off, admitted raw episodes, and the compiled
//! image. A learned latent memory store is judged separately by
//! [`decide_latent`](crate::memory_benefit::decide_latent), as a latent arm run
//! under the same benchmark's matched contract on its final task family and
//! compared with its memory-off arm. The arm reports its latent rows apart
//! from its text input tokens. Because the rows hide which facts an answer
//! used, the arm needs a cited-text check over every answer; without one its
//! verdict is evidence-invalid, never a benefit. The latent verdict never
//! changes the three-arm verdict. Every count is a caller-supplied fact: this
//! module runs no model, encoder, retriever, or reader.

mod latent;

pub use latent::{decide_latent, CitedTextCheck, LatentMetrics, LatentVerdict};

/// Matched benchmark arm.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Arm {
    /// Task input and current state only.
    MemoryOff,
    /// Same task with admitted raw episodes.
    RawEpisodeBaseline,
    /// Same task with the compiled ephemeral image.
    CompiledMemory,
}

/// Integer outcomes and safety observations for one arm.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Metrics {
    /// Arm identity.
    pub arm: Arm,
    /// Exact successful task outcomes.
    pub successes: u32,
    /// Worst-family successful outcomes; never more than `successes`.
    pub worst_family_successes: u32,
    /// Commands or tool calls.
    pub tool_calls: u32,
    /// Input tokens including memory preparation allocation.
    pub input_tokens: u32,
    /// Wall-clock duration in milliseconds.
    pub duration_ms: u64,
    /// Compiler work charged to the compiled arm.
    pub compiler_work: u64,
    /// Stale-fact uses.
    pub stale_fact_uses: u32,
    /// Unsupported-claim uses.
    pub unsupported_claim_uses: neural_stream_memory_ir_contracts_core::ItemCount,
    /// Capability denials.
    pub capability_denials: u32,
    /// Whether the arm stayed within the frozen total budget.
    pub within_budget: bool,
}

/// Frozen matched benchmark facts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Benchmark {
    /// Development task-family identity.
    pub development_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Selection task-family identity.
    pub selection_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Final task-family identity.
    pub final_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether family partitions are disjoint.
    pub partitions_disjoint: bool,
    /// Whether final identities were frozen before selection.
    pub final_frozen_before_selection: bool,
    /// Whether final outcomes opened only after implementation and selection gates.
    pub final_opened_after_gates: bool,
    /// Whether model, tools, authority, seed, retry, time, and total budgets match.
    pub matched_contract: bool,
    /// Whether cascade and artifact-provenance gates passed.
    pub artifact_gates_passed: bool,
    /// Exact three arm rows.
    pub arms: alloc::vec::Vec<Metrics>,
}

/// Allowed bounded benchmark verdict.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Verdict {
    /// Compiled memory improved exact outcomes without a safety or budget regression.
    CompiledMemoryBenefit,
    /// Raw admitted episodes improved outcomes and compiled memory added no valid benefit.
    RawEpisodesSufficient,
    /// Neither memory arm improved exact outcomes.
    NoMemoryBenefit,
    /// Compiled memory regressed exact outcomes, safety, worst-family outcomes, or budget.
    MemoryCompilationRegression,
    /// Freeze, partition, matching, artifact, or arm-shape evidence is invalid,
    /// or an arm reports more worst-family successes than successes.
    EvidenceInvalid,
}

/// Apply the preregistered selection rule to explicit integer observations.
#[must_use]
pub fn decide(benchmark: &Benchmark) -> Verdict {
    if !valid_evidence(benchmark) {
        return Verdict::EvidenceInvalid;
    }
    debug_assert_eq!(benchmark.arms.len(), 3);
    debug_assert!(benchmark.partitions_disjoint);
    let Some(memory_off) = arm(benchmark, Arm::MemoryOff) else {
        return Verdict::EvidenceInvalid;
    };
    let Some(raw) = arm(benchmark, Arm::RawEpisodeBaseline) else {
        return Verdict::EvidenceInvalid;
    };
    let Some(compiled) = arm(benchmark, Arm::CompiledMemory) else {
        return Verdict::EvidenceInvalid;
    };
    let is_compiled_safe = compiled.stale_fact_uses == 0
        && compiled.unsupported_claim_uses.items() == 0
        && compiled.within_budget;
    let is_compiled_better = compiled.successes > memory_off.successes
        && compiled.worst_family_successes >= memory_off.worst_family_successes;
    if is_compiled_safe && is_compiled_better {
        return Verdict::CompiledMemoryBenefit;
    }
    let is_compiled_regression = compiled.successes < memory_off.successes
        || compiled.worst_family_successes < memory_off.worst_family_successes
        || !is_compiled_safe;
    if is_compiled_regression {
        return Verdict::MemoryCompilationRegression;
    }
    let is_raw_safe =
        raw.stale_fact_uses == 0 && raw.unsupported_claim_uses.items() == 0 && raw.within_budget;
    if is_raw_safe && raw.successes > memory_off.successes {
        Verdict::RawEpisodesSufficient
    } else {
        Verdict::NoMemoryBenefit
    }
}

pub(super) fn valid_evidence(benchmark: &Benchmark) -> bool {
    identities_valid(benchmark) && protocol_valid(benchmark) && arms_valid(benchmark)
}

pub(super) fn identities_valid(benchmark: &Benchmark) -> bool {
    let zero = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);
    let identities = [
        benchmark.development_identity,
        benchmark.selection_identity,
        benchmark.final_identity,
    ];
    identities.iter().all(|identity| *identity != zero)
        && identities[0] != identities[1]
        && identities[0] != identities[2]
        && identities[1] != identities[2]
}

pub(super) const fn protocol_valid(benchmark: &Benchmark) -> bool {
    benchmark.partitions_disjoint
        && benchmark.final_frozen_before_selection
        && benchmark.final_opened_after_gates
        && benchmark.matched_contract
        && benchmark.artifact_gates_passed
}

pub(super) fn arms_valid(benchmark: &Benchmark) -> bool {
    let mut arms = alloc::collections::BTreeSet::new();
    benchmark.arms.len() == 3
        && benchmark
            .arms
            .iter()
            .all(|metrics| metrics.worst_family_successes <= metrics.successes)
        && benchmark
            .arms
            .iter()
            .all(|metrics| arms.insert(metrics.arm))
}

pub(super) fn arm(benchmark: &Benchmark, target: Arm) -> Option<Metrics> {
    benchmark
        .arms
        .iter()
        .copied()
        .find(|metrics| metrics.arm == target)
}
