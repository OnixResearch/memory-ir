//! Preserve wire discriminants while keeping core mapping exhaustive in intent.

impl super::Family {
    pub(in crate::looped::validation) const fn domain(
        self,
    ) -> neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily {
        if let Some(family) = self.claim_family() {
            family
        } else if let Some(family) = self.applied_family() {
            family
        } else if let Some(family) = self.transient_family() {
            family
        } else {
            unreachable!()
        }
    }

    const fn claim_family(
        self,
    ) -> Option<neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily> {
        if let Self::Evidence = self {
            Some(neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence)
        } else if let Self::Episode = self {
            Some(neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode)
        } else if let Self::CandidateClaim = self {
            Some(neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim)
        } else if let Self::VerifiedClaim = self {
            Some(neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::VerifiedClaim)
        } else if let Self::Conflict = self {
            Some(neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Conflict)
        } else if let Self::Hypothesis = self {
            Some(neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Hypothesis)
        } else {
            None
        }
    }

    const fn applied_family(
        self,
    ) -> Option<neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily> {
        if let Self::SymbolicRule = self {
            Some(neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::SymbolicRule)
        } else if let Self::TypedSkill = self {
            Some(neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TypedSkill)
        } else if let Self::TrainingRequest = self {
            Some(neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TrainingRequest)
        } else if let Self::TrainingSet = self {
            Some(neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TrainingSet)
        } else if let Self::ParametricPatch = self {
            Some(neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::ParametricPatch)
        } else {
            None
        }
    }

    const fn transient_family(
        self,
    ) -> Option<neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily> {
        if let Self::TaskImage = self {
            Some(neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TaskImage)
        } else if let Self::Activation = self {
            Some(neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Activation)
        } else {
            None
        }
    }
}

impl super::ModelFamily {
    pub(in crate::looped::validation) const fn domain(
        self,
    ) -> neural_stream_memory_ir_core::patch::ModelFamily {
        if let Some(family) = self.sequence_family() {
            family
        } else if let Some(family) = self.composite_family() {
            family
        } else {
            unreachable!()
        }
    }

    const fn sequence_family(self) -> Option<neural_stream_memory_ir_core::patch::ModelFamily> {
        if let Self::Gru = self {
            Some(neural_stream_memory_ir_core::patch::ModelFamily::Gru)
        } else if let Self::Recurrent = self {
            Some(neural_stream_memory_ir_core::patch::ModelFamily::Recurrent)
        } else if let Self::StateSpace = self {
            Some(neural_stream_memory_ir_core::patch::ModelFamily::StateSpace)
        } else if let Self::Rwkv = self {
            Some(neural_stream_memory_ir_core::patch::ModelFamily::Rwkv)
        } else if let Self::LanguageModel = self {
            Some(neural_stream_memory_ir_core::patch::ModelFamily::LanguageModel)
        } else {
            None
        }
    }

    const fn composite_family(self) -> Option<neural_stream_memory_ir_core::patch::ModelFamily> {
        if let Self::Symbolic = self {
            Some(neural_stream_memory_ir_core::patch::ModelFamily::Symbolic)
        } else if let Self::Ensemble = self {
            Some(neural_stream_memory_ir_core::patch::ModelFamily::Ensemble)
        } else {
            None
        }
    }
}

impl super::Kind {
    pub(in crate::looped::validation) const fn domain(
        self,
    ) -> neural_stream_memory_ir_core::patch::OperationKind {
        if let Some(kind) = self.artifact_kind() {
            kind
        } else if let Some(kind) = self.proposal_kind() {
            kind
        } else {
            unreachable!()
        }
    }

    const fn artifact_kind(self) -> Option<neural_stream_memory_ir_core::patch::OperationKind> {
        if let Self::Add = self {
            Some(neural_stream_memory_ir_core::patch::OperationKind::Add)
        } else if let Self::Update = self {
            Some(neural_stream_memory_ir_core::patch::OperationKind::Update)
        } else if let Self::Supersede = self {
            Some(neural_stream_memory_ir_core::patch::OperationKind::Supersede)
        } else if let Self::PreserveConflict = self {
            Some(neural_stream_memory_ir_core::patch::OperationKind::PreserveConflict)
        } else {
            None
        }
    }

    const fn proposal_kind(self) -> Option<neural_stream_memory_ir_core::patch::OperationKind> {
        if let Self::ProposeRule = self {
            Some(neural_stream_memory_ir_core::patch::OperationKind::ProposeRule)
        } else if let Self::ProposeSkill = self {
            Some(neural_stream_memory_ir_core::patch::OperationKind::ProposeSkill)
        } else if let Self::RequestTraining = self {
            Some(neural_stream_memory_ir_core::patch::OperationKind::RequestTraining)
        } else if let Self::Noop = self {
            Some(neural_stream_memory_ir_core::patch::OperationKind::Noop)
        } else if let Self::Abstain = self {
            Some(neural_stream_memory_ir_core::patch::OperationKind::Abstain)
        } else {
            None
        }
    }
}

impl super::Surface {
    pub(in crate::looped::validation) const fn domain(
        self,
    ) -> neural_stream_memory_ir_core::patch::ChangedSurface {
        if let Self::Content = self {
            neural_stream_memory_ir_core::patch::ChangedSurface::Content
        } else if let Self::Relationships = self {
            neural_stream_memory_ir_core::patch::ChangedSurface::Relationships
        } else if let Self::Status = self {
            neural_stream_memory_ir_core::patch::ChangedSurface::Status
        } else if let Self::ValidTime = self {
            neural_stream_memory_ir_core::patch::ChangedSurface::ValidTime
        } else if let Self::TrainingContract = self {
            neural_stream_memory_ir_core::patch::ChangedSurface::TrainingContract
        } else {
            unreachable!()
        }
    }
}

impl super::Effect {
    pub(in crate::looped::validation) const fn domain(
        self,
    ) -> neural_stream_memory_ir_core::patch::ExpectedEffect {
        if let Self::CreateCandidate = self {
            neural_stream_memory_ir_core::patch::ExpectedEffect::CreateCandidate
        } else if let Self::ReplaceVersion = self {
            neural_stream_memory_ir_core::patch::ExpectedEffect::ReplaceVersion
        } else if let Self::SupersedeTarget = self {
            neural_stream_memory_ir_core::patch::ExpectedEffect::SupersedeTarget
        } else if let Self::PreserveConflict = self {
            neural_stream_memory_ir_core::patch::ExpectedEffect::PreserveConflict
        } else if let Self::RequestTraining = self {
            neural_stream_memory_ir_core::patch::ExpectedEffect::RequestTraining
        } else {
            unreachable!()
        }
    }
}

impl super::Role {
    pub(in crate::looped::validation) const fn domain(
        self,
    ) -> neural_stream_memory_ir_core::patch::EvidenceRole {
        if let Self::Observation = self {
            neural_stream_memory_ir_core::patch::EvidenceRole::Observation
        } else if let Self::Assertion = self {
            neural_stream_memory_ir_core::patch::EvidenceRole::Assertion
        } else if let Self::Execution = self {
            neural_stream_memory_ir_core::patch::EvidenceRole::Execution
        } else if let Self::DerivedSummary = self {
            neural_stream_memory_ir_core::patch::EvidenceRole::DerivedSummary
        } else if let Self::ModelNote = self {
            neural_stream_memory_ir_core::patch::EvidenceRole::ModelNote
        } else {
            unreachable!()
        }
    }
}

impl super::Reason {
    pub(in crate::looped::validation) const fn domain(
        self,
    ) -> neural_stream_memory_ir_core::patch::AbstentionReason {
        if let Self::InsufficientSupport = self {
            neural_stream_memory_ir_core::patch::AbstentionReason::InsufficientSupport
        } else if let Self::CounterexampleConflict = self {
            neural_stream_memory_ir_core::patch::AbstentionReason::CounterexampleConflict
        } else if let Self::TargetUnavailable = self {
            neural_stream_memory_ir_core::patch::AbstentionReason::TargetUnavailable
        } else if let Self::UncertaintyTooHigh = self {
            neural_stream_memory_ir_core::patch::AbstentionReason::UncertaintyTooHigh
        } else {
            unreachable!()
        }
    }
}
