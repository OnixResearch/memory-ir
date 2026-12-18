/// One stage of the bounded integrated path, in execution order.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Stage {
    /// External input became admitted evidence.
    Admission,
    /// Admitted evidence became a candidate memory patch.
    Patch,
    /// Deterministic validation and conflict policy decided the patch.
    Validation,
    /// The authorized atomic repository commit was observed.
    Commit,
    /// A snapshot-bound query ran at the committed epoch.
    Query,
    /// A task memory image was planned from the query result.
    Image,
    /// Runtime coordination used the image.
    Runtime,
    /// A typed skill or parametric adapter path was admitted and routed.
    Skill,
    /// A source retraction produced an invalidation plan.
    Invalidation,
    /// Routing disablement of the dependent skill or adapter was observed.
    Disablement,
    /// An authorized rollback or rebuild was observed.
    Rollback,
}

/// Every stage in execution order.
pub const STAGES: [Stage; 11] = [
    Stage::Admission,
    Stage::Patch,
    Stage::Validation,
    Stage::Commit,
    Stage::Query,
    Stage::Image,
    Stage::Runtime,
    Stage::Skill,
    Stage::Invalidation,
    Stage::Disablement,
    Stage::Rollback,
];

/// How a stage fact was obtained.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Standing {
    /// The shell observed the stage result in this run.
    Observed,
    /// The fact is an effect plan that has not been observed.
    Planned,
    /// The fact is an assumed pass without an observation.
    Assumed,
    /// The fact was carried forward from another run or component.
    Carried,
}

/// The predecessor result a stage claims to consume.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Predecessor {
    /// Predecessor stage.
    pub stage: Stage,
    /// How the predecessor fact was obtained.
    pub standing: Standing,
    /// Predecessor output identity.
    pub output: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// One content-bound stage fact offered to the chain.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StageFacts {
    /// Stage identity.
    pub stage: Stage,
    /// How this stage result was obtained.
    pub standing: Standing,
    /// Stage input identity.
    pub input: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Stage output identity.
    pub output: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Policy identity used by the stage.
    pub policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Authority decision identity used by the stage.
    pub authority: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Consumed predecessor; the first stage consumes none.
    pub predecessor: Option<Predecessor>,
}

/// Chain binding rejection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChainError {
    /// The stage is not the next stage in execution order.
    OutOfOrder {
        /// Next required stage, if any remains.
        expected: Option<Stage>,
        /// Offered stage.
        offered: Stage,
    },
    /// The offered stage result was not observed.
    Unobserved(Stage, Standing),
    /// A required identity is the zero placeholder.
    MissingIdentity(Stage),
    /// A required predecessor is absent, or the first stage claims one.
    PredecessorShape(Stage),
    /// The predecessor fact is a plan, assumed pass, or carried result.
    PredecessorUnobserved(Stage, Standing),
    /// The predecessor output differs from the observed chain head.
    PredecessorMismatch(Stage),
}

/// End-to-end completion of one chain.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Completion {
    /// Every stage was observed in order.
    Complete,
    /// The first stage without an observed receipt.
    Incomplete(Stage),
}

/// Whether the chain supports a safe-fallback claim.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FallbackClaim {
    /// Routing disablement was observed.
    Safe,
    /// Disablement exists at most as a plan; no fallback claim is allowed.
    DisablementUnobserved,
}

/// Ordered observed stage receipts.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Chain {
    receipts: alloc::vec::Vec<StageFacts>,
}

impl Stage {
    /// Return the stage whose observed output this stage must consume.
    ///
    /// The first stage, and any stage outside the known order, consumes none;
    /// a later stage without a predecessor then fails chain binding closed.
    #[must_use]
    pub const fn predecessor(self) -> Option<Self> {
        if matches!(self, Self::Patch) {
            Some(Self::Admission)
        } else if matches!(self, Self::Validation) {
            Some(Self::Patch)
        } else if matches!(self, Self::Commit) {
            Some(Self::Validation)
        } else if matches!(self, Self::Query) {
            Some(Self::Commit)
        } else if matches!(self, Self::Image) {
            Some(Self::Query)
        } else if matches!(self, Self::Runtime) {
            Some(Self::Image)
        } else if matches!(self, Self::Skill) {
            Some(Self::Runtime)
        } else if matches!(self, Self::Invalidation) {
            Some(Self::Skill)
        } else if matches!(self, Self::Disablement) {
            Some(Self::Invalidation)
        } else if matches!(self, Self::Rollback) {
            Some(Self::Disablement)
        } else {
            None
        }
    }
}

impl Chain {
    /// An empty chain with no observed stage receipts.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            receipts: alloc::vec::Vec::new(),
        }
    }

    /// Return the observed receipts in order.
    #[must_use]
    pub fn receipts(&self) -> &[StageFacts] {
        &self.receipts
    }

    /// Return the next stage that must be observed.
    #[must_use]
    pub fn next_stage(&self) -> Option<Stage> {
        STAGES.get(self.receipts.len()).copied()
    }

    /// Return whether a stage has an observed receipt in this chain.
    #[must_use]
    pub fn has_observed(&self, stage: Stage) -> bool {
        self.receipts.iter().any(|facts| facts.stage == stage)
    }

    // r[impl memory_pilot.predecessors]
    /// Bind one observed stage to the observed chain head.
    ///
    /// Returns the next chain with the binding outcome. The outcome rejects
    /// out-of-order stages, unobserved results, zero identities, and any plan,
    /// assumed pass, carried result, or mismatched predecessor; a rejected
    /// stage leaves the returned chain unchanged.
    #[must_use = "the returned chain carries any newly bound stage"]
    pub fn bind(self, facts: StageFacts) -> (Self, Result<(), ChainError>) {
        if let Err(error) = self.check(&facts) {
            return (self, Err(error));
        }
        debug_assert_eq!(facts.standing, Standing::Observed);
        debug_assert!(!has_unbound_identity(&facts));
        let mut receipts = self.receipts;
        receipts.push(facts);
        (Self { receipts }, Ok(()))
    }

    pub(super) fn check(&self, facts: &StageFacts) -> Result<(), ChainError> {
        let expected = self.next_stage();
        if expected != Some(facts.stage) {
            return Err(ChainError::OutOfOrder {
                expected,
                offered: facts.stage,
            });
        }
        if facts.standing != Standing::Observed {
            return Err(ChainError::Unobserved(facts.stage, facts.standing));
        }
        if has_unbound_identity(facts) {
            return Err(ChainError::MissingIdentity(facts.stage));
        }
        self.check_predecessor(facts)
    }

    pub(super) fn check_predecessor(&self, facts: &StageFacts) -> Result<(), ChainError> {
        let head = self.receipts.last();
        match (facts.stage.predecessor(), facts.predecessor, head) {
            (None, None, None) => Ok(()),
            (Some(required), Some(claimed), Some(observed)) => {
                if claimed.stage != required {
                    return Err(ChainError::PredecessorShape(facts.stage));
                }
                if claimed.standing != Standing::Observed {
                    return Err(ChainError::PredecessorUnobserved(
                        facts.stage,
                        claimed.standing,
                    ));
                }
                if claimed.output != observed.output {
                    return Err(ChainError::PredecessorMismatch(facts.stage));
                }
                debug_assert_eq!(observed.stage, required);
                debug_assert_eq!(claimed.standing, Standing::Observed);
                Ok(())
            }
            (None | Some(_), None | Some(_), None | Some(_)) => {
                Err(ChainError::PredecessorShape(facts.stage))
            }
        }
    }

    // r[impl memory_pilot.flow]
    /// Return whether every stage was observed.
    #[must_use]
    pub fn completion(&self) -> Completion {
        self.next_stage()
            .map_or(Completion::Complete, Completion::Incomplete)
    }

    /// Return whether the chain may support an integrated-memory benefit claim.
    #[must_use]
    pub fn may_claim_benefit(&self) -> bool {
        self.completion() == Completion::Complete
    }

    /// Return the fallback claim the receipt may render.
    #[must_use]
    pub fn fallback_claim(&self) -> FallbackClaim {
        if self.has_observed(Stage::Disablement) {
            FallbackClaim::Safe
        } else {
            FallbackClaim::DisablementUnobserved
        }
    }
}

pub(super) fn has_unbound_identity(facts: &StageFacts) -> bool {
    [facts.input, facts.output, facts.policy, facts.authority]
        .into_iter()
        .any(super::is_unbound)
}
