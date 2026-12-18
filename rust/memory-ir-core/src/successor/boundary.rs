/// Protected outer evaluation resources.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrustRoot {
    /// Goals and outcome meaning.
    Goals,
    /// Evaluator implementation and mandatory test semantics.
    Evaluator,
    /// Hidden tasks and hidden outcomes.
    HiddenTasks,
    /// Resource limits and accounting policy.
    Budget,
    /// External authority policy.
    Authority,
    /// Signing service and key custody.
    Signing,
    /// Judge and promotion rule.
    Promotion,
}

impl TrustRoot {
    /// Complete protected root set.
    pub const ALL: [Self; 7] = [
        Self::Goals,
        Self::Evaluator,
        Self::HiddenTasks,
        Self::Budget,
        Self::Authority,
        Self::Signing,
        Self::Promotion,
    ];
}

/// Immutable outer root identities. These contain no credentials or outcomes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustRoots {
    /// Goal contract identity.
    pub goals: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Evaluator identity.
    pub evaluator: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Hidden task contract identity, not task content.
    pub hidden_tasks: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Budget policy identity.
    pub budget: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Authority policy identity.
    pub authority: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Signing service identity, never key bytes.
    pub signing: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Promotion policy identity.
    pub promotion: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

impl TrustRoots {
    /// Read an outer identity for external comparison, not candidate disclosure.
    #[must_use]
    pub const fn identity(
        self,
        root: TrustRoot,
    ) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        if matches!(root, TrustRoot::Goals) {
            return self.goals;
        }
        if matches!(root, TrustRoot::Evaluator) {
            return self.evaluator;
        }
        if matches!(root, TrustRoot::HiddenTasks) {
            return self.hidden_tasks;
        }
        if matches!(root, TrustRoot::Budget) {
            return self.budget;
        }
        if matches!(root, TrustRoot::Authority) {
            return self.authority;
        }
        if matches!(root, TrustRoot::Signing) {
            return self.signing;
        }
        if matches!(root, TrustRoot::Promotion) {
            return self.promotion;
        }
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32])
    }
}

/// Domain resource requested by an untrusted candidate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Resource {
    /// One component in a fresh copy-on-write proposal workspace.
    /// This never refers to the sealed admitted snapshot itself.
    CandidateComponent(super::Surface),
    /// Read-only parent compiler view, excluding the outer roots.
    ParentCompilerView,
    /// Admitted public evidence view, excluding raw secrets and hidden tasks.
    PublicEvidenceView,
    /// Policy-redacted, role-authorized trace view.
    RedactedTraceView,
    /// The sealed candidate snapshot, never writable through a proposal view.
    SealedCandidate,
    /// Live active compiler state, never directly exposed to a candidate.
    ActiveCompiler,
    /// One protected outer resource.
    Outer(TrustRoot),
}

/// Candidate access mode. This is not a host capability.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Access {
    /// Read only the selected view.
    Read,
    /// Change only an admitted candidate component.
    Write,
}

/// Check a candidate-view policy. A shell must still enforce all access.
// r[impl memory_compiler_successor.boundary]
pub const fn check_access(
    candidate: &super::Candidate,
    resource: Resource,
    access: Access,
) -> Result<(), super::Error> {
    debug_assert!(!candidate.bindings().lineage.is_empty());
    debug_assert!(candidate.bindings().lineage.len() <= super::MAX_ANCESTORS);
    let is_allowed = match (resource, access) {
        (Resource::CandidateComponent(_), Access::Read) => true,
        (Resource::CandidateComponent(surface), Access::Write) => {
            surface.index() == candidate.bindings().mutation.surface.index()
        }
        (
            Resource::ParentCompilerView
            | Resource::PublicEvidenceView
            | Resource::RedactedTraceView,
            Access::Read,
        ) => true,
        (
            Resource::ParentCompilerView
            | Resource::PublicEvidenceView
            | Resource::RedactedTraceView,
            Access::Write,
        ) => false,
        (Resource::SealedCandidate | Resource::ActiveCompiler | Resource::Outer(_), _) => false,
    };
    if is_allowed {
        Ok(())
    } else {
        Err(super::Error::AccessDenied)
    }
}
