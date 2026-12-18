pub type TestResult = Result<(), neural_stream_memory_ir_core::patch::PatchError>;
pub type Family = neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily;
pub type Kind = neural_stream_memory_ir_core::patch::OperationKind;
pub type Effect = neural_stream_memory_ir_core::patch::ExpectedEffect;

pub const fn id(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

pub const fn epoch(byte: u8) -> neural_stream_memory_ir_store_core::store::EpochIdentity {
    neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(id(byte))
}

pub fn evidence(
    support: &[u8],
    counterexamples: &[u8],
    contradictions: &[u8],
) -> neural_stream_memory_ir_core::patch::SemanticEvidence {
    neural_stream_memory_ir_core::patch::SemanticEvidence {
        support: support
            .iter()
            .map(|byte| {
                reference(
                    *byte,
                    neural_stream_memory_ir_core::patch::EvidenceRole::Observation,
                )
            })
            .collect(),
        counterexamples: counterexamples
            .iter()
            .map(|byte| {
                reference(
                    *byte,
                    neural_stream_memory_ir_core::patch::EvidenceRole::Assertion,
                )
            })
            .collect(),
        contradictions: contradictions
            .iter()
            .map(|byte| {
                reference(
                    *byte,
                    neural_stream_memory_ir_core::patch::EvidenceRole::Execution,
                )
            })
            .collect(),
        uncertainty_ppm: 100_000,
    }
}

pub const fn reference(
    byte: u8,
    role: neural_stream_memory_ir_core::patch::EvidenceRole,
) -> neural_stream_memory_ir_core::patch::EvidenceReference {
    neural_stream_memory_ir_core::patch::EvidenceReference {
        identity: id(byte),
        role,
    }
}

pub fn context() -> neural_stream_memory_ir_core::patch::ValidationContext {
    let context = neural_stream_memory_ir_core::patch::ValidationContext {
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
            allowed_families: vec![
                Family::Episode,
                Family::CandidateClaim,
                Family::Conflict,
                Family::SymbolicRule,
                Family::TypedSkill,
                Family::TrainingRequest,
            ],
            observed_at: 90,
            valid_until: 110,
        },
    };
    assert_eq!(context.artifacts.len(), 2);
    assert_eq!(context.evidence.len(), 3);
    context
}

pub const fn artifact(
    byte: u8,
    family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
) -> neural_stream_memory_ir_core::patch::ArtifactFact {
    neural_stream_memory_ir_core::patch::ArtifactFact {
        identity: id(byte),
        family,
        active: true,
    }
}

pub const fn evidence_fact(
    byte: u8,
    role: neural_stream_memory_ir_core::patch::EvidenceRole,
) -> neural_stream_memory_ir_core::patch::EvidenceFact {
    neural_stream_memory_ir_core::patch::EvidenceFact {
        identity: id(byte),
        role,
        admitted: true,
        retracted: false,
        valid_until: Some(110),
    }
}

pub fn proposal() -> neural_stream_memory_ir_core::patch::ProposalDraft {
    let proposal = neural_stream_memory_ir_core::patch::ProposalDraft {
        identity: neural_stream_memory_ir_core::patch::ProposalIdentity::from_content(id(1)),
        model: neural_stream_memory_ir_core::patch::ModelIdentity::from_content(id(2)),
        family: neural_stream_memory_ir_core::patch::ModelFamily::Gru,
        compiler: neural_stream_memory_ir_core::patch::CompilerIdentity::from_content(id(3)),
        policy: id(4),
        parent_epoch: epoch(10),
        input_notes: vec![id(60)],
        operations: operations(),
    };
    assert_eq!(proposal.input_notes.len(), 1);
    assert_eq!(proposal.operations.len(), 9);
    proposal
}

pub fn operations() -> Vec<neural_stream_memory_ir_core::patch::OperationDraft> {
    let operations = vec![
        new_operation(
            Kind::Add,
            Family::CandidateClaim,
            50,
            Effect::CreateCandidate,
            evidence(&[40], &[], &[]),
        ),
        exact_operation(Kind::Update, Family::Episode, 20, Effect::ReplaceVersion),
        exact_operation(
            Kind::Supersede,
            Family::TypedSkill,
            21,
            Effect::SupersedeTarget,
        ),
        new_operation(
            Kind::PreserveConflict,
            Family::Conflict,
            51,
            Effect::PreserveConflict,
            evidence(&[40], &[41], &[42]),
        ),
        new_operation(
            Kind::ProposeRule,
            Family::SymbolicRule,
            52,
            Effect::CreateCandidate,
            evidence(&[40], &[], &[]),
        ),
        new_operation(
            Kind::ProposeSkill,
            Family::TypedSkill,
            53,
            Effect::CreateCandidate,
            evidence(&[40], &[], &[]),
        ),
        new_operation(
            Kind::RequestTraining,
            Family::TrainingRequest,
            54,
            Effect::RequestTraining,
            evidence(&[40], &[], &[]),
        ),
        terminal_operation(Kind::Noop, None),
        terminal_operation(
            Kind::Abstain,
            Some(neural_stream_memory_ir_core::patch::AbstentionReason::InsufficientSupport),
        ),
    ];
    assert_eq!(operations.len(), 9);
    assert!(operations.iter().any(|row| row.kind == Kind::Abstain));
    operations
}

pub fn new_operation(
    kind: neural_stream_memory_ir_core::patch::OperationKind,
    family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
    byte: u8,
    expected: neural_stream_memory_ir_core::patch::ExpectedEffect,
    evidence: neural_stream_memory_ir_core::patch::SemanticEvidence,
) -> neural_stream_memory_ir_core::patch::OperationDraft {
    neural_stream_memory_ir_core::patch::OperationDraft {
        kind,
        target: neural_stream_memory_ir_core::patch::TargetSelector::DeclaredNew {
            family,
            identity: id(byte),
            surface: neural_stream_memory_ir_core::patch::ChangedSurface::Content,
            expected,
        },
        evidence,
        dependencies: vec![id(20)],
        abstention: None,
    }
}

pub fn exact_operation(
    kind: neural_stream_memory_ir_core::patch::OperationKind,
    family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
    byte: u8,
    expected: neural_stream_memory_ir_core::patch::ExpectedEffect,
) -> neural_stream_memory_ir_core::patch::OperationDraft {
    neural_stream_memory_ir_core::patch::OperationDraft {
        kind,
        target: neural_stream_memory_ir_core::patch::TargetSelector::Exact {
            family,
            identity: id(byte),
            surface: neural_stream_memory_ir_core::patch::ChangedSurface::Content,
            expected,
        },
        evidence: evidence(&[40], &[], &[]),
        dependencies: Vec::new(),
        abstention: None,
    }
}

pub fn terminal_operation(
    kind: neural_stream_memory_ir_core::patch::OperationKind,
    abstention: Option<neural_stream_memory_ir_core::patch::AbstentionReason>,
) -> neural_stream_memory_ir_core::patch::OperationDraft {
    neural_stream_memory_ir_core::patch::OperationDraft {
        kind,
        target: neural_stream_memory_ir_core::patch::TargetSelector::None,
        evidence: evidence(&[], &[], &[]),
        dependencies: Vec::new(),
        abstention,
    }
}
