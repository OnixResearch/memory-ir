mod latent;

fn metrics(
    arm: neural_stream_memory_ir_core::memory_benefit::Arm,
) -> neural_stream_memory_ir_core::memory_benefit::Metrics {
    neural_stream_memory_ir_core::memory_benefit::Metrics {
        arm,
        successes: 10,
        worst_family_successes: 3,
        tool_calls: 20,
        input_tokens: 1_000,
        duration_ms: 500,
        compiler_work: u64::from(matches!(
            arm,
            neural_stream_memory_ir_core::memory_benefit::Arm::CompiledMemory
        )),
        stale_fact_uses: 0,
        unsupported_claim_uses: neural_stream_memory_ir_contracts_core::ItemCount::from_items(0),
        capability_denials: 0,
        within_budget: true,
    }
}

fn benchmark() -> neural_stream_memory_ir_core::memory_benefit::Benchmark {
    neural_stream_memory_ir_core::memory_benefit::Benchmark {
        development_identity: identity(90),
        selection_identity: identity(91),
        final_identity: identity(92),
        partitions_disjoint: true,
        final_frozen_before_selection: true,
        final_opened_after_gates: true,
        matched_contract: true,
        artifact_gates_passed: true,
        arms: vec![
            metrics(neural_stream_memory_ir_core::memory_benefit::Arm::MemoryOff),
            metrics(neural_stream_memory_ir_core::memory_benefit::Arm::RawEpisodeBaseline),
            metrics(neural_stream_memory_ir_core::memory_benefit::Arm::CompiledMemory),
        ],
    }
}

const fn identity(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

// r[verify task_memory_image.benchmark.final_leakage_invalidates_selection]
#[test]
fn preregistered_benchmark_allows_neutral_and_rejects_final_leakage() {
    let observed = benchmark();
    assert_eq!(
        neural_stream_memory_ir_core::memory_benefit::decide(&observed),
        neural_stream_memory_ir_core::memory_benefit::Verdict::NoMemoryBenefit
    );
    let mut leaked = observed;
    leaked.final_frozen_before_selection = false;
    assert_eq!(
        neural_stream_memory_ir_core::memory_benefit::decide(&leaked),
        neural_stream_memory_ir_core::memory_benefit::Verdict::EvidenceInvalid
    );
}

#[test]
fn unsafe_compiled_arm_cannot_claim_memory_benefit() {
    let mut observed = benchmark();
    observed.arms[2].successes = 11;
    observed.arms[2].unsupported_claim_uses =
        neural_stream_memory_ir_contracts_core::ItemCount::from_items(1);
    assert_eq!(
        neural_stream_memory_ir_core::memory_benefit::decide(&observed),
        neural_stream_memory_ir_core::memory_benefit::Verdict::MemoryCompilationRegression
    );
    observed.arms[2].unsupported_claim_uses =
        neural_stream_memory_ir_contracts_core::ItemCount::from_items(0);
    assert_eq!(
        neural_stream_memory_ir_core::memory_benefit::decide(&observed),
        neural_stream_memory_ir_core::memory_benefit::Verdict::CompiledMemoryBenefit
    );
}

// Every branch of the preregistered rule is a separate refusal: raw sufficiency
// needs its own safety, a raw win never masks a compiled regression, a worse
// worst-family outcome is a regression even with more successes, and the
// evidence shape itself is checked.
#[test]
fn preregistered_verdicts_cover_raw_sufficiency_and_regressions() {
    use neural_stream_memory_ir_core::memory_benefit::{decide, Arm, Verdict};

    let mut raw_wins = benchmark();
    raw_wins.arms[1].successes = 12;
    assert_eq!(decide(&raw_wins), Verdict::RawEpisodesSufficient);

    let mut unsafe_raw = benchmark();
    unsafe_raw.arms[1].successes = 12;
    unsafe_raw.arms[1].stale_fact_uses = 1;
    assert_eq!(decide(&unsafe_raw), Verdict::NoMemoryBenefit);

    let mut unsupported_raw = benchmark();
    unsupported_raw.arms[1].successes = 12;
    unsupported_raw.arms[1].unsupported_claim_uses =
        neural_stream_memory_ir_contracts_core::ItemCount::from_items(1);
    assert_eq!(decide(&unsupported_raw), Verdict::NoMemoryBenefit);

    let mut raw_over_budget = benchmark();
    raw_over_budget.arms[1].successes = 12;
    raw_over_budget.arms[1].within_budget = false;
    assert_eq!(decide(&raw_over_budget), Verdict::NoMemoryBenefit);

    let mut over_budget = raw_wins;
    over_budget.arms[2].within_budget = false;
    assert_eq!(decide(&over_budget), Verdict::MemoryCompilationRegression);

    let mut worse_family = benchmark();
    worse_family.arms[2].successes = 11;
    worse_family.arms[2].worst_family_successes = 2;
    assert_eq!(decide(&worse_family), Verdict::MemoryCompilationRegression);

    let mut duplicated = benchmark();
    duplicated.arms[2].arm = Arm::MemoryOff;
    assert_eq!(decide(&duplicated), Verdict::EvidenceInvalid);

    let mut shared_selection = benchmark();
    shared_selection.selection_identity = shared_selection.final_identity;
    assert_eq!(decide(&shared_selection), Verdict::EvidenceInvalid);

    let mut shared_development_selection = benchmark();
    shared_development_selection.selection_identity =
        shared_development_selection.development_identity;
    assert_eq!(
        decide(&shared_development_selection),
        Verdict::EvidenceInvalid
    );

    let mut shared_development_final = benchmark();
    shared_development_final.final_identity = shared_development_final.development_identity;
    assert_eq!(decide(&shared_development_final), Verdict::EvidenceInvalid);

    let invalid_protocols: [fn(&mut neural_stream_memory_ir_core::memory_benefit::Benchmark); 4] = [
        |candidate: &mut neural_stream_memory_ir_core::memory_benefit::Benchmark| {
            candidate.partitions_disjoint = false;
        },
        |candidate: &mut neural_stream_memory_ir_core::memory_benefit::Benchmark| {
            candidate.final_opened_after_gates = false;
        },
        |candidate: &mut neural_stream_memory_ir_core::memory_benefit::Benchmark| {
            candidate.matched_contract = false;
        },
        |candidate: &mut neural_stream_memory_ir_core::memory_benefit::Benchmark| {
            candidate.artifact_gates_passed = false;
        },
    ];
    for invalid in invalid_protocols {
        let mut candidate = benchmark();
        invalid(&mut candidate);
        assert_eq!(decide(&candidate), Verdict::EvidenceInvalid);
    }

    let mut extra_duplicate_arm = benchmark();
    let duplicate_arm = extra_duplicate_arm.arms[0];
    extra_duplicate_arm.arms.push(duplicate_arm);
    assert_eq!(decide(&extra_duplicate_arm), Verdict::EvidenceInvalid);

    let mut absent = benchmark();
    absent.development_identity = identity(0);
    assert_eq!(decide(&absent), Verdict::EvidenceInvalid);
}

// A stale fact use is a safety regression even when the compiled arm wins on
// successes, and fewer exact successes is a regression even with tied
// worst-family outcomes.
#[test]
fn stale_compiled_facts_and_lower_success_counts_are_regressions() {
    use neural_stream_memory_ir_core::memory_benefit::{decide, Verdict};

    let mut stale = benchmark();
    stale.arms[2].successes = 11;
    stale.arms[2].stale_fact_uses = 1;
    assert_eq!(decide(&stale), Verdict::MemoryCompilationRegression);

    let mut fewer = benchmark();
    fewer.arms[2].successes = 9;
    assert_eq!(decide(&fewer), Verdict::MemoryCompilationRegression);
}

// No arm can have more worst-family successes than successes. Such a row is
// impossible evidence and is refused in every arm: in the compiled arm it would
// claim a benefit, and in the memory-off arm it would set the worst-family
// outcome the compiled arm must reach. Each case first shows the verdict the
// same arm reaches with its worst family at the bound, equal to its successes.
#[test]
fn a_worst_family_count_above_successes_is_invalid_evidence() {
    use neural_stream_memory_ir_core::memory_benefit::{decide, Verdict};

    let cases = [
        (0, 10, Verdict::MemoryCompilationRegression),
        (1, 12, Verdict::RawEpisodesSufficient),
        (2, 11, Verdict::CompiledMemoryBenefit),
    ];
    for (index, successes, at_bound) in cases {
        let mut bound = benchmark();
        bound.arms[index].successes = successes;
        bound.arms[index].worst_family_successes = successes;
        assert_eq!(decide(&bound), at_bound, "arm {index}");
        let mut above = bound;
        above.arms[index].worst_family_successes = successes + 1;
        assert_eq!(decide(&above), Verdict::EvidenceInvalid, "arm {index}");
    }
}
