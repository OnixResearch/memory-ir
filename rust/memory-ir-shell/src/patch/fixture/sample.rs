type Family = neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily;
type Kind = neural_stream_memory_ir_core::patch::OperationKind;
type Effect = neural_stream_memory_ir_core::patch::ExpectedEffect;

/// Construct one complete compile input.
#[must_use]
pub fn compile_input() -> crate::patch::CompileInput {
    let input = crate::patch::CompileInput {
        model_request: neural_stream_memory_ir_core::patch::ModelRequest {
            family: neural_stream_memory_ir_core::patch::ModelFamily::Gru,
            parent_epoch: epoch(10),
            context: vec![id(40), id(41), id(42)],
            available_families: allowed_families(),
            input_limit: neural_stream_memory_ir_contracts_core::ItemCount::from_items(16),
            operation_limit: neural_stream_memory_ir_contracts_core::ItemCount::from_items(16),
        },
        closed_epoch: epoch(10),
        boundary_closed_at: 100,
        current_time: 100,
        notes: vec![neural_stream_memory_ir_core::patch::BufferedNote {
            identity: id(60),
            epoch: epoch(10),
            recorded_at: 99,
        }],
        validation: validation_context(),
    };
    debug_assert_eq!(input.notes.len(), 1);
    debug_assert_eq!(input.closed_epoch, input.validation.current_epoch);
    input
}

/// Construct one proposal that covers every operation kind.
#[must_use]
pub fn proposal() -> neural_stream_memory_ir_core::patch::ProposalDraft {
    let draft = neural_stream_memory_ir_core::patch::ProposalDraft {
        identity: neural_stream_memory_ir_core::patch::ProposalIdentity::from_content(id(1)),
        model: neural_stream_memory_ir_core::patch::ModelIdentity::from_content(id(2)),
        family: neural_stream_memory_ir_core::patch::ModelFamily::Gru,
        compiler: neural_stream_memory_ir_core::patch::CompilerIdentity::from_content(id(3)),
        policy: id(4),
        parent_epoch: epoch(10),
        input_notes: vec![id(60)],
        operations: operations(),
    };
    debug_assert_eq!(draft.input_notes.len(), 1);
    debug_assert_eq!(draft.operations.len(), 9);
    draft
}

/// Construct all proposal operation kinds.
#[must_use]
pub fn operations() -> Vec<neural_stream_memory_ir_core::patch::OperationDraft> {
    let rows = vec![
        new_target(
            Kind::Add,
            Family::CandidateClaim,
            50,
            Effect::CreateCandidate,
            support(),
        ),
        exact_target(Kind::Update, Family::Episode, 20, Effect::ReplaceVersion),
        exact_target(
            Kind::Supersede,
            Family::TypedSkill,
            21,
            Effect::SupersedeTarget,
        ),
        new_target(
            Kind::PreserveConflict,
            Family::Conflict,
            51,
            Effect::PreserveConflict,
            conflict_evidence(),
        ),
        new_target(
            Kind::ProposeRule,
            Family::SymbolicRule,
            52,
            Effect::CreateCandidate,
            support(),
        ),
        new_target(
            Kind::ProposeSkill,
            Family::TypedSkill,
            53,
            Effect::CreateCandidate,
            support(),
        ),
        new_target(
            Kind::RequestTraining,
            Family::TrainingRequest,
            54,
            Effect::RequestTraining,
            support(),
        ),
        terminal(Kind::Noop, None),
        terminal(
            Kind::Abstain,
            Some(neural_stream_memory_ir_core::patch::AbstentionReason::InsufficientSupport),
        ),
    ];
    debug_assert_eq!(rows.len(), 9);
    debug_assert!(rows.iter().any(|row| row.kind == Kind::Abstain));
    rows
}

fn validation_context() -> neural_stream_memory_ir_core::patch::ValidationContext {
    neural_stream_memory_ir_core::patch::ValidationContext {
        current_epoch: epoch(10),
        current_time: 100,
        artifacts: vec![
            artifact(20, Family::Episode),
            artifact(21, Family::TypedSkill),
        ],
        evidence: vec![
            evidence_fact(
                40,
                neural_stream_memory_ir_core::patch::EvidenceRole::Observation,
            ),
            evidence_fact(
                41,
                neural_stream_memory_ir_core::patch::EvidenceRole::Assertion,
            ),
            evidence_fact(
                42,
                neural_stream_memory_ir_core::patch::EvidenceRole::Execution,
            ),
        ],
        authority: neural_stream_memory_ir_core::patch::ProposalAuthorityFacts {
            decision_identity: id(30),
            can_propose: true,
            allowed_families: allowed_families(),
            observed_at: 90,
            valid_until: 110,
        },
    }
}

fn allowed_families() -> Vec<Family> {
    vec![
        Family::Episode,
        Family::CandidateClaim,
        Family::Conflict,
        Family::SymbolicRule,
        Family::TypedSkill,
        Family::TrainingRequest,
    ]
}

fn new_target(
    kind: Kind,
    family: Family,
    identity_byte: u8,
    expected: Effect,
    evidence: neural_stream_memory_ir_core::patch::SemanticEvidence,
) -> neural_stream_memory_ir_core::patch::OperationDraft {
    neural_stream_memory_ir_core::patch::OperationDraft {
        kind,
        target: neural_stream_memory_ir_core::patch::TargetSelector::DeclaredNew {
            family,
            identity: id(identity_byte),
            surface: neural_stream_memory_ir_core::patch::ChangedSurface::Content,
            expected,
        },
        evidence,
        dependencies: vec![id(20)],
        abstention: None,
    }
}

fn exact_target(
    kind: Kind,
    family: Family,
    identity_byte: u8,
    expected: Effect,
) -> neural_stream_memory_ir_core::patch::OperationDraft {
    neural_stream_memory_ir_core::patch::OperationDraft {
        kind,
        target: neural_stream_memory_ir_core::patch::TargetSelector::Exact {
            family,
            identity: id(identity_byte),
            surface: neural_stream_memory_ir_core::patch::ChangedSurface::Content,
            expected,
        },
        evidence: support(),
        dependencies: Vec::new(),
        abstention: None,
    }
}

fn terminal(
    kind: Kind,
    abstention: Option<neural_stream_memory_ir_core::patch::AbstentionReason>,
) -> neural_stream_memory_ir_core::patch::OperationDraft {
    neural_stream_memory_ir_core::patch::OperationDraft {
        kind,
        target: neural_stream_memory_ir_core::patch::TargetSelector::None,
        evidence: empty_evidence(),
        dependencies: Vec::new(),
        abstention,
    }
}

fn support() -> neural_stream_memory_ir_core::patch::SemanticEvidence {
    neural_stream_memory_ir_core::patch::SemanticEvidence {
        support: vec![reference(
            40,
            neural_stream_memory_ir_core::patch::EvidenceRole::Observation,
        )],
        counterexamples: Vec::new(),
        contradictions: Vec::new(),
        uncertainty_ppm: 100_000,
    }
}

fn conflict_evidence() -> neural_stream_memory_ir_core::patch::SemanticEvidence {
    neural_stream_memory_ir_core::patch::SemanticEvidence {
        support: vec![reference(
            40,
            neural_stream_memory_ir_core::patch::EvidenceRole::Observation,
        )],
        counterexamples: vec![reference(
            41,
            neural_stream_memory_ir_core::patch::EvidenceRole::Assertion,
        )],
        contradictions: vec![reference(
            42,
            neural_stream_memory_ir_core::patch::EvidenceRole::Execution,
        )],
        uncertainty_ppm: 400_000,
    }
}

fn empty_evidence() -> neural_stream_memory_ir_core::patch::SemanticEvidence {
    neural_stream_memory_ir_core::patch::SemanticEvidence {
        support: Vec::new(),
        counterexamples: Vec::new(),
        contradictions: Vec::new(),
        uncertainty_ppm: 1_000_000,
    }
}

const fn reference(
    identity_byte: u8,
    role: neural_stream_memory_ir_core::patch::EvidenceRole,
) -> neural_stream_memory_ir_core::patch::EvidenceReference {
    neural_stream_memory_ir_core::patch::EvidenceReference {
        identity: id(identity_byte),
        role,
    }
}

const fn artifact(
    identity_byte: u8,
    family: Family,
) -> neural_stream_memory_ir_core::patch::ArtifactFact {
    neural_stream_memory_ir_core::patch::ArtifactFact {
        identity: id(identity_byte),
        family,
        active: true,
    }
}

const fn evidence_fact(
    identity_byte: u8,
    role: neural_stream_memory_ir_core::patch::EvidenceRole,
) -> neural_stream_memory_ir_core::patch::EvidenceFact {
    neural_stream_memory_ir_core::patch::EvidenceFact {
        identity: id(identity_byte),
        role,
        admitted: true,
        retracted: false,
        valid_until: Some(110),
    }
}

/// Construct one exact content identity.
#[must_use]
pub const fn id(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

const fn epoch(byte: u8) -> neural_stream_memory_ir_store_core::store::EpochIdentity {
    neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(id(byte))
}
