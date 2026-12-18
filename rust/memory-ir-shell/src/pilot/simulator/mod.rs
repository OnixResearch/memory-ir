//! One shared simulated host behind every pilot port.
//!
//! The host keeps epoch-scoped repository visibility, counts every protected
//! effect by stage, and admits effects through the pure pilot ledger. Faults
//! are injected explicitly by the crash campaign.

pub(super) mod persistence;
pub(super) mod runtime;
pub(super) mod tool;

/// Placeholder quiescence artifact path; the quiescence session never reads or writes products.
const QUIESCENCE_UNUSED: &str = "pilot-quiescence-unused";

/// Declared protected effects by stage.
pub const EFFECTS: [(neural_stream_memory_ir_core::pilot::Stage, &str); 10] = [
    (
        neural_stream_memory_ir_core::pilot::Stage::Admission,
        "evidence-persist",
    ),
    (
        neural_stream_memory_ir_core::pilot::Stage::Commit,
        "repository-commit",
    ),
    (
        neural_stream_memory_ir_core::pilot::Stage::Query,
        "repository-read",
    ),
    (
        neural_stream_memory_ir_core::pilot::Stage::Runtime,
        "memory-read",
    ),
    (
        neural_stream_memory_ir_core::pilot::Stage::Skill,
        "tool-inspect-belief",
    ),
    (
        neural_stream_memory_ir_core::pilot::Stage::Skill,
        "adapter-inference",
    ),
    (
        neural_stream_memory_ir_core::pilot::Stage::Disablement,
        "route-quiescence",
    ),
    (
        neural_stream_memory_ir_core::pilot::Stage::Disablement,
        "fallback-inference",
    ),
    (
        neural_stream_memory_ir_core::pilot::Stage::Rollback,
        "repository-rollback",
    ),
    (
        neural_stream_memory_ir_core::pilot::Stage::Rollback,
        "adapter-rebuild",
    ),
];

/// Declared effect that consumes one tool call.
pub const TOOL_EFFECT: &str = "tool-inspect-belief";

/// Declared effect the fixture authority adapter never grants.
pub const UNGRANTED_EFFECT: &str = "adapter-rebuild";

/// Injected simulated fault.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fault {
    /// Every adapter observation succeeds.
    None,
    /// The atomic adapter stops before commit.
    AtomicFails,
    /// Publication authority has expired when rechecked after commit.
    PublicationAuthorityExpired,
    /// The pointer rename is observed without durability.
    PublicationUncertain,
}

/// Observed protected effects.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize)]
pub struct Effects {
    /// Durable repository commits.
    pub memory_write_count: u32,
    /// Active-pointer publications.
    pub publication_count: u32,
    /// Repository and runtime memory reads.
    pub memory_read_count: u32,
    /// Typed skill tool calls.
    pub tool_call_count: u32,
    /// Adapter or fallback inference calls; outside-world effects.
    pub inference_count: u32,
    /// Network effects; no declared effect permits one.
    pub network_count: u32,
    /// Route fence, disable, and fallback quiescence steps.
    pub route_change_count: u32,
    /// Trainer or rebuild processes started.
    pub trainer_start_count: u32,
}

impl Effects {
    /// Memory reads and writes.
    #[must_use]
    pub const fn memory_io_count(&self) -> u32 {
        self.memory_write_count
            .saturating_add(self.memory_read_count)
    }
}

/// The shared simulated host.
pub struct Host {
    pub(crate) state: neural_stream_memory_ir_store_core::store::RepositoryState,
    pub(crate) visible: Vec<(
        neural_stream_memory_ir_store_core::store::EpochIdentity,
        Vec<neural_stream_memory_ir_store_core::store::ArtifactRecord>,
    )>,
    pub(crate) fault: Fault,
    pub(crate) stage: neural_stream_memory_ir_core::pilot::Stage,
    pub(crate) effects: Effects,
    pub(crate) charges: Vec<(neural_stream_memory_ir_core::pilot::Stage, u32)>,
    pub(crate) ledger: neural_stream_memory_ir_core::pilot::Ledger,
    pub(crate) policy: neural_stream_memory_ir_core::pilot::EffectPolicy,
    pub(crate) grants: Vec<neural_stream_memory_ir_core::pilot::AuthorityFact>,
    pub(crate) repository_receipts: Vec<crate::commit::RepositoryReceipt>,
    pub(crate) admission_receipts: Vec<crate::ingestion::AdmissionReceipt>,
    pub(crate) query_receipts: Vec<crate::query::Receipt>,
    pub(crate) routing: Option<crate::materialization::routing::Facts>,
    pub(crate) quiescence: crate::materialization::fixture::PilotHost,
    pub(crate) policy_epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

impl Host {
    /// Construct the host for one admitted composition.
    ///
    /// # Errors
    ///
    /// Returns a fixture error when the frozen repository state is invalid.
    pub fn new(
        composition: &neural_stream_memory_ir_core::pilot::Composition,
    ) -> Result<Self, super::Error> {
        let initial = vec![persistence::artifact("source-baseline", 0x36, true)?];
        let policy = neural_stream_memory_ir_core::pilot::EffectPolicy {
            declared: EFFECTS
                .iter()
                .map(|(stage, label)| (*stage, effect_identity(label)))
                .collect(),
            authority_epoch: composition.authority_epoch(),
            ceilings: composition.ceilings(),
        };
        let grants = EFFECTS
            .iter()
            .filter(|(_stage, label)| *label != UNGRANTED_EFFECT)
            .map(
                |(stage, label)| neural_stream_memory_ir_core::pilot::AuthorityFact {
                    stage: *stage,
                    effect: effect_identity(label),
                    authority_epoch: composition.authority_epoch(),
                },
            )
            .collect();
        debug_assert_eq!(policy.declared.len(), EFFECTS.len());
        debug_assert!(!initial.is_empty());
        Ok(Self {
            state: persistence::initial_state(initial.clone()),
            visible: vec![(super::epoch(2), initial)],
            fault: Fault::None,
            stage: neural_stream_memory_ir_core::pilot::Stage::Admission,
            effects: Effects::default(),
            charges: Vec::new(),
            ledger: neural_stream_memory_ir_core::pilot::Ledger::new(),
            policy,
            grants,
            repository_receipts: Vec::new(),
            admission_receipts: Vec::new(),
            query_receipts: Vec::new(),
            routing: None,
            quiescence: crate::materialization::fixture::PilotHost::new(
                crate::materialization::fixture::Artifacts {
                    pilot: QUIESCENCE_UNUSED.into(),
                    tensor: QUIESCENCE_UNUSED.into(),
                    transcript: QUIESCENCE_UNUSED.into(),
                    output: QUIESCENCE_UNUSED.into(),
                },
            ),
            policy_epoch: super::id(12),
        })
    }

    /// Admit one declared protected effect for the current stage.
    ///
    /// # Errors
    ///
    /// Returns the core denial; the caller must not execute the effect.
    pub fn authorize(
        &mut self,
        label: &str,
    ) -> Result<
        neural_stream_memory_ir_core::pilot::Admission,
        neural_stream_memory_ir_core::pilot::EffectDenial,
    > {
        self.admit_keyed(label, "neural-stream.pilot-idempotency.v1")
    }

    /// Admit a compensation of one declared protected effect for the current
    /// stage: the same effect under its own idempotency identity, so it is a
    /// new admission and never a replay of the effect it compensates.
    ///
    /// # Errors
    ///
    /// Returns the core denial; the caller must not execute the effect.
    pub fn authorize_compensation(
        &mut self,
        label: &str,
    ) -> Result<
        neural_stream_memory_ir_core::pilot::Admission,
        neural_stream_memory_ir_core::pilot::EffectDenial,
    > {
        self.admit_keyed(label, "neural-stream.pilot-compensation-idempotency.v1")
    }

    /// Admit one declared effect under the idempotency identity of `domain`.
    fn admit_keyed(
        &mut self,
        label: &str,
        domain: &str,
    ) -> Result<
        neural_stream_memory_ir_core::pilot::Admission,
        neural_stream_memory_ir_core::pilot::EffectDenial,
    > {
        let effect = effect_identity(label);
        let request = neural_stream_memory_ir_core::pilot::EffectRequest {
            stage: self.stage,
            effect,
            authority: self
                .grants
                .iter()
                .copied()
                .find(|fact| fact.stage == self.stage && fact.effect == effect),
            idempotency: Some(super::bind(domain, &[effect])),
            resource_bytes: 512,
            tool_call_count: u32::from(label == TOOL_EFFECT),
        };
        let (ledger, admission) = std::mem::replace(
            &mut self.ledger,
            neural_stream_memory_ir_core::pilot::Ledger::new(),
        )
        .admit(&self.policy, &request);
        self.ledger = ledger;
        admission
    }

    /// Record a stage denial so every dependent protected effect is blocked.
    pub fn deny(&mut self) {
        self.ledger = std::mem::replace(
            &mut self.ledger,
            neural_stream_memory_ir_core::pilot::Ledger::new(),
        )
        .deny_stage(self.stage);
    }

    /// Start one trainer or rebuild process; callers must hold admitted authority.
    pub fn start_trainer(&mut self) {
        self.effects.trainer_start_count = self.effects.trainer_start_count.saturating_add(1);
        self.charge();
    }

    /// Drive the next step of an incomplete quiescence session. An observed
    /// step is one route change, charged to the current stage; a failed step
    /// is neither counted nor charged.
    pub(crate) fn quiescence_step(
        &mut self,
        session: &neural_stream_memory_ir_core::materialization::quiescence::Session,
    ) -> crate::materialization::Attempt {
        debug_assert!(!session.is_complete());
        let attempt = crate::materialization::execute_next(&mut self.quiescence, session);
        if attempt.failure.is_none() {
            self.effects.route_change_count = self.effects.route_change_count.saturating_add(1);
            self.charge();
        }
        attempt
    }

    /// Charge one observed protected effect to the current stage.
    pub(crate) fn charge(&mut self) {
        let stage = self.stage;
        if let Some(entry) = self.charges.iter_mut().find(|entry| entry.0 == stage) {
            entry.1 = entry.1.saturating_add(1);
        } else {
            self.charges.push((stage, 1));
        }
    }

    /// Protected effects observed at stages after `stage`.
    #[must_use]
    pub fn effects_after(&self, stage: neural_stream_memory_ir_core::pilot::Stage) -> u32 {
        self.charges
            .iter()
            .filter(|entry| entry.0 > stage)
            .fold(0_u32, |total, entry| total.saturating_add(entry.1))
    }

    /// Artifacts visible at the active epoch.
    #[must_use]
    pub fn active_artifacts(
        &self,
    ) -> Vec<neural_stream_memory_ir_store_core::store::ArtifactRecord> {
        let active = self.state.active_epoch.identity();
        self.visible
            .iter()
            .find(|entry| entry.0 == active)
            .map_or_else(Vec::new, |entry| entry.1.clone())
    }
}

/// Exact identity of one protected effect label.
#[must_use]
pub fn effect_identity(label: &str) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    super::Domain("neural-stream.pilot-effect.v1").named(label)
}

#[cfg(test)]
mod tests {
    fn host() -> Result<super::Host, crate::pilot::Error> {
        let root = crate::pilot::compose(&crate::pilot::declaration())?;
        super::Host::new(root.composition())
    }

    #[test]
    // Memory I/O reports the sum of reads and writes.
    fn memory_io_count_adds_reads_and_writes() {
        let effects = super::Effects {
            memory_read_count: 3,
            memory_write_count: 2,
            ..super::Effects::default()
        };
        assert_eq!(effects.memory_io_count(), 5);
    }

    #[test]
    // An authority fact for another stage cannot authorize this stage's effect.
    fn authority_lookup_requires_the_current_stage() -> Result<(), crate::pilot::Error> {
        let mut host = host()?;
        let effect = super::effect_identity("evidence-persist");
        let authority_epoch = host.policy.authority_epoch;
        host.grants.retain(|fact| fact.effect != effect);
        host.grants
            .push(neural_stream_memory_ir_core::pilot::AuthorityFact {
                stage: neural_stream_memory_ir_core::pilot::Stage::Patch,
                effect,
                authority_epoch,
            });
        host.stage = neural_stream_memory_ir_core::pilot::Stage::Admission;
        assert_eq!(
            host.authorize("evidence-persist"),
            Err(neural_stream_memory_ir_core::pilot::EffectDenial::AuthorityMissing)
        );
        Ok(())
    }

    #[test]
    // Admitted effects remain in the ledger and are reported as replays.
    fn authorization_keeps_the_updated_ledger() -> Result<(), crate::pilot::Error> {
        let mut host = host()?;
        host.stage = neural_stream_memory_ir_core::pilot::Stage::Commit;
        assert_eq!(
            host.authorize("repository-commit"),
            Ok(neural_stream_memory_ir_core::pilot::Admission::Execute)
        );
        assert_eq!(
            host.authorize("repository-commit"),
            Ok(neural_stream_memory_ir_core::pilot::Admission::Replay)
        );
        Ok(())
    }

    #[test]
    // A denied stage blocks every dependent protected effect.
    fn denial_keeps_the_updated_ledger() -> Result<(), crate::pilot::Error> {
        let mut host = host()?;
        host.stage = neural_stream_memory_ir_core::pilot::Stage::Commit;
        host.deny();
        assert_eq!(
            host.authorize("repository-commit"),
            Err(
                neural_stream_memory_ir_core::pilot::EffectDenial::DependentOfDenied(
                    neural_stream_memory_ir_core::pilot::Stage::Commit
                )
            )
        );
        Ok(())
    }

    #[test]
    // Starting a trainer records both the process and its protected effect charge.
    fn trainer_start_records_one_effect() -> Result<(), crate::pilot::Error> {
        let mut host = host()?;
        host.stage = neural_stream_memory_ir_core::pilot::Stage::Rollback;
        host.start_trainer();
        assert_eq!(host.effects.trainer_start_count, 1);
        assert_eq!(
            host.effects_after(neural_stream_memory_ir_core::pilot::Stage::Admission),
            1
        );
        Ok(())
    }

    #[test]
    // Repeated charges accumulate, including the first charge for a stage.
    fn charge_records_new_and_repeated_stage_effects() -> Result<(), crate::pilot::Error> {
        let mut host = host()?;
        host.stage = neural_stream_memory_ir_core::pilot::Stage::Patch;
        host.charge();
        host.charge();
        assert_eq!(
            host.effects_after(neural_stream_memory_ir_core::pilot::Stage::Admission),
            2
        );
        Ok(())
    }

    #[test]
    // Only an observed quiescence step is a route change charged to the current stage.
    fn quiescence_step_counts_only_an_observed_step() -> Result<(), crate::pilot::Error> {
        let manifest = crate::materialization::fixture::study::manifest()
            .map_err(|_error| crate::pilot::Error::Fixture("adapter manifest"))?;
        let session = crate::materialization::fixture::study::quiescence_session(&manifest)
            .map_err(|_error| crate::pilot::Error::Fixture("quiescence session"))?;
        let mut host = host()?;
        host.stage = neural_stream_memory_ir_core::pilot::Stage::Disablement;
        host.quiescence.deny_authority_at(1);

        let refused = host.quiescence_step(&session);

        assert_eq!(
            refused.failure,
            Some(crate::materialization::Failure::AuthorityPort(
                crate::materialization::PortFailure::AuthorityRevoked
            ))
        );
        assert_eq!(host.effects.route_change_count, 0);
        assert!(host.charges.is_empty());
        let fenced = host.quiescence_step(&refused.state);
        assert_eq!(fenced.failure, None);
        assert_eq!(host.effects.route_change_count, 1);
        assert_eq!(
            host.charges,
            [(neural_stream_memory_ir_core::pilot::Stage::Disablement, 1)]
        );
        Ok(())
    }

    #[test]
    // A compensation is a new admission of the same effect under its own idempotency identity.
    fn compensation_is_admitted_under_its_own_idempotency_identity()
    -> Result<(), crate::pilot::Error> {
        let mut host = host()?;
        host.stage = neural_stream_memory_ir_core::pilot::Stage::Rollback;
        let execute = Ok(neural_stream_memory_ir_core::pilot::Admission::Execute);
        let replay = Ok(neural_stream_memory_ir_core::pilot::Admission::Replay);
        assert_eq!(host.authorize("repository-rollback"), execute);
        assert_eq!(host.authorize_compensation("repository-rollback"), execute);
        assert_eq!(host.ledger.admitted_effect_count(), 2);
        assert_eq!(host.authorize_compensation("repository-rollback"), replay);
        assert_eq!(host.authorize("repository-rollback"), replay);
        Ok(())
    }

    #[test]
    // A compensation still needs current authority for its own stage and effect.
    fn compensation_requires_current_stage_authority() -> Result<(), crate::pilot::Error> {
        let mut misplaced = host()?;
        let mut ungranted = host()?;
        misplaced.stage = neural_stream_memory_ir_core::pilot::Stage::Commit;
        assert_eq!(
            misplaced.authorize_compensation("repository-rollback"),
            Err(neural_stream_memory_ir_core::pilot::EffectDenial::UndeclaredEffect)
        );
        let effect = super::effect_identity("repository-rollback");
        ungranted.grants.retain(|fact| fact.effect != effect);
        ungranted.stage = neural_stream_memory_ir_core::pilot::Stage::Rollback;
        assert_eq!(
            ungranted.authorize_compensation("repository-rollback"),
            Err(neural_stream_memory_ir_core::pilot::EffectDenial::AuthorityMissing)
        );
        Ok(())
    }
}
