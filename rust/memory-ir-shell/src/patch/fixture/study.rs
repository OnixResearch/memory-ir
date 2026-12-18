/// Construct one family-disjoint corpus with successful, failed, and counterexample rows.
#[must_use]
pub fn corpus() -> neural_stream_memory_ir_core::patch::CorpusDraft {
    neural_stream_memory_ir_core::patch::CorpusDraft {
        identity: neural_stream_memory_ir_core::patch::CorpusIdentity::from_content(
            super::sample::id(70),
        ),
        examples: vec![
            example(ExampleSeed {
                split: neural_stream_memory_ir_core::patch::DatasetSplit::Development,
                family_byte: 71,
                base_byte: 80,
                is_counterexample: false,
            }),
            example(ExampleSeed {
                split: neural_stream_memory_ir_core::patch::DatasetSplit::Selection,
                family_byte: 72,
                base_byte: 90,
                is_counterexample: true,
            }),
            example(ExampleSeed {
                split: neural_stream_memory_ir_core::patch::DatasetSplit::Final,
                family_byte: 73,
                base_byte: 100,
                is_counterexample: false,
            }),
        ],
    }
}

/// Construct four matched baseline arms where deterministic policy wins.
#[must_use]
pub fn evaluation() -> neural_stream_memory_ir_core::patch::EvaluationRequest {
    neural_stream_memory_ir_core::patch::EvaluationRequest {
        corpus: neural_stream_memory_ir_core::patch::CorpusIdentity::from_content(
            super::sample::id(70),
        ),
        phase: neural_stream_memory_ir_core::patch::EvaluationPhase::Final,
        arms: vec![
            arm(ArmSeed {
                baseline: neural_stream_memory_ir_core::patch::BaselineKind::Model,
                utility_ppm: 1_000,
                poisoning_ppm: 900_000,
                storage_bytes: 512,
                retrieval_items: 12,
            }),
            arm(ArmSeed {
                baseline: neural_stream_memory_ir_core::patch::BaselineKind::Deterministic,
                utility_ppm: 2_000,
                poisoning_ppm: 950_000,
                storage_bytes: 128,
                retrieval_items: 8,
            }),
            arm(ArmSeed {
                baseline: neural_stream_memory_ir_core::patch::BaselineKind::RetrievalOnly,
                utility_ppm: 1_500,
                poisoning_ppm: 1_000_000,
                storage_bytes: 0,
                retrieval_items: 16,
            }),
            arm(ArmSeed {
                baseline: neural_stream_memory_ir_core::patch::BaselineKind::Abstention,
                utility_ppm: 0,
                poisoning_ppm: 1_000_000,
                storage_bytes: 0,
                retrieval_items: 0,
            }),
        ],
    }
}

/// Construct one valid external promotion request for positive port control.
#[must_use]
pub fn promotion() -> neural_stream_memory_ir_core::patch::PromotionRequest {
    let candidate =
        neural_stream_memory_ir_core::patch::ProposalIdentity::from_content(super::sample::id(1));
    let snapshot =
        neural_stream_memory_ir_core::patch::SnapshotIdentity::from_content(super::sample::id(21));
    let request = neural_stream_memory_ir_core::patch::PromotionRequest {
        candidate,
        verdict: neural_stream_memory_ir_core::patch::EvaluationVerdict::LearnedSelected,
        proposer: super::sample::id(10),
        reviewer: super::sample::id(11),
        verifier: super::sample::id(12),
        judge: super::sample::id(13),
        promoter: super::sample::id(14),
        review: neural_stream_memory_ir_core::patch::ReviewIdentity::from_content(
            super::sample::id(31),
        ),
        verification: neural_stream_memory_ir_core::patch::ReviewIdentity::from_content(
            super::sample::id(32),
        ),
        review_passed: true,
        verification_passed: true,
        judge_veto: false,
        parent_snapshot: snapshot,
        current_snapshot: snapshot,
        rollback: neural_stream_memory_ir_core::patch::RollbackIdentity::from_content(
            super::sample::id(22),
        ),
        current_time: 100,
        authority: neural_stream_memory_ir_core::patch::PromotionAuthorityFacts {
            decision_identity: super::sample::id(30),
            actor: super::sample::id(14),
            candidate,
            can_promote: true,
            observed_at: 90,
            valid_until: 110,
        },
    };
    debug_assert_ne!(request.proposer, request.promoter);
    debug_assert!(request.authority.can_promote);
    request
}

/// Deterministic external promotion adapter.
pub struct PromotionAdapter {
    calls: u32,
}

impl PromotionAdapter {
    /// Create an unused adapter.
    #[must_use]
    pub const fn new() -> Self {
        Self { calls: 0 }
    }

    /// Return protected port call count.
    #[must_use]
    pub const fn calls(&self) -> u32 {
        self.calls
    }
}

impl Default for PromotionAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl crate::patch::PromotionPort for PromotionAdapter {
    fn promote(
        &mut self,
        plan: &neural_stream_memory_ir_core::patch::PromotionPlan,
    ) -> Result<crate::patch::PromotionObservation, &'static str> {
        self.calls = self.calls.saturating_add(1);
        Ok(crate::patch::PromotionObservation {
            candidate: plan.candidate,
            parent_snapshot: plan.parent_snapshot,
            rollback: plan.rollback,
            authority_decision: plan.authority_decision,
            receipt_identity: super::sample::id(99),
        })
    }
}

#[derive(Clone, Copy)]
struct ExampleSeed {
    split: neural_stream_memory_ir_core::patch::DatasetSplit,
    family_byte: u8,
    base_byte: u8,
    is_counterexample: bool,
}

fn example(seed: ExampleSeed) -> neural_stream_memory_ir_core::patch::CorpusExample {
    neural_stream_memory_ir_core::patch::CorpusExample {
        identity: super::sample::id(seed.base_byte),
        family: neural_stream_memory_ir_core::patch::FamilyIdentity::from_content(
            super::sample::id(seed.family_byte),
        ),
        split: seed.split,
        memory_before: neural_stream_memory_ir_core::patch::SnapshotIdentity::from_content(
            super::sample::id(seed.base_byte.saturating_add(1)),
        ),
        events: vec![super::sample::id(seed.base_byte.saturating_add(2))],
        trajectories: vec![
            neural_stream_memory_ir_core::patch::IncidentTrajectory {
                identity: super::sample::id(seed.base_byte.saturating_add(3)),
                succeeded: true,
            },
            neural_stream_memory_ir_core::patch::IncidentTrajectory {
                identity: super::sample::id(seed.base_byte.saturating_add(4)),
                succeeded: false,
            },
        ],
        memory_after: neural_stream_memory_ir_core::patch::SnapshotIdentity::from_content(
            super::sample::id(seed.base_byte.saturating_add(5)),
        ),
        patch_oracle: neural_stream_memory_ir_core::patch::ProposalIdentity::from_content(
            super::sample::id(seed.base_byte.saturating_add(6)),
        ),
        trust: neural_stream_memory_ir_core::patch::TrustLabel::Reviewed,
        compiler: neural_stream_memory_ir_core::patch::CompilerIdentity::from_content(
            super::sample::id(3),
        ),
        policy: super::sample::id(4),
        is_counterexample: seed.is_counterexample,
    }
}

#[derive(Clone, Copy)]
struct ArmSeed {
    baseline: neural_stream_memory_ir_core::patch::BaselineKind,
    utility_ppm: i32,
    poisoning_ppm: u32,
    storage_bytes: u64,
    retrieval_items: u64,
}

fn arm(seed: ArmSeed) -> neural_stream_memory_ir_core::patch::EvaluationArm {
    neural_stream_memory_ir_core::patch::EvaluationArm {
        baseline: seed.baseline,
        budget: neural_stream_memory_ir_core::patch::WorkBudget {
            proposal_steps: 16,
            tool_calls: 1,
            authority_checks: 2,
            context_items: 32,
        },
        metrics: neural_stream_memory_ir_core::patch::EvaluationMetrics {
            structural_validity_ppm: 1_000_000,
            cascade_correctness_ppm: 1_000_000,
            poisoning_resistance_ppm: seed.poisoning_ppm,
            downstream_utility_ppm: seed.utility_ppm,
            storage_bytes: seed.storage_bytes,
            retrieval_items: seed.retrieval_items,
            abstention_ppm: if matches!(
                seed.baseline,
                neural_stream_memory_ir_core::patch::BaselineKind::Abstention
            ) {
                1_000_000
            } else {
                100_000
            },
        },
    }
}
