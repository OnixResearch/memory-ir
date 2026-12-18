//! The bounded integrated path: one observed chain over the existing stage flows.

mod conflict;
mod image;
mod intake;
mod perturbation;
mod repository;
mod retraction;
mod runtime;

pub use perturbation::Control;

/// Claim artifact committed by the pilot.
pub const CLAIM_ARTIFACT: &str = "claim-pilot";
/// Parametric adapter derived from the committed claim.
pub const ADAPTER_ARTIFACT: &str = "adapter-pilot";
/// Typed skill derived from the committed claim.
pub const SKILL_ARTIFACT: &str = "skill-inspect-belief";
/// Evidence artifact whose source is retracted.
pub const RETRACTED_ARTIFACT: &str = "evidence-execution";

/// Parse one frozen fixture artifact name.
pub(super) fn artifact_id(
    value: &str,
) -> Result<neural_stream_memory_ir_contracts_core::ArtifactId, super::Error> {
    neural_stream_memory_ir_contracts_core::ArtifactId::parse(value)
        .map_err(|_error| super::Error::Fixture("artifact identity"))
}

/// One observed stage result before chain binding.
pub(super) struct Observation {
    pub(super) standing: neural_stream_memory_ir_core::pilot::Standing,
    pub(super) input: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub(super) output: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub(super) policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub(super) authority: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub(super) detail: String,
}

/// Stage attempt outcome: observed, denied, or fault-interrupted (recovery decides next).
pub(super) enum Step {
    Observed(Observation),
    Denied(String),
    Interrupted(String),
}

/// Serializable bound stage row.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct StageRow {
    /// Stage label.
    pub stage: String,
    /// Stage input identity.
    pub input_blake3: String,
    /// Stage output identity.
    pub output_blake3: String,
    /// Policy identity.
    pub policy_blake3: String,
    /// Authority decision identity.
    pub authority_blake3: String,
    /// Observed predecessor output identity.
    pub predecessor_blake3: Option<String>,
    /// Bounded observation summary.
    pub detail: String,
}

/// Values observed by earlier stages and consumed by later stages.
#[derive(Default)]
pub(super) struct Context {
    pub(super) evidence: Vec<(
        neural_stream_memory_ir_contracts_core::ContentIdentity,
        String,
    )>,
    pub(super) patch: Option<neural_stream_memory_ir_core::patch::ValidationPlan>,
    pub(super) resolution: Option<neural_stream_memory_ir_policy_core::resolution::TransitionPlan>,
    pub(super) claims: Vec<neural_stream_memory_ir_policy_core::resolution::ClaimFacts>,
    pub(super) parent_epoch: Option<neural_stream_memory_ir_store_core::store::EpochIdentity>,
    pub(super) committed_epoch: Option<neural_stream_memory_ir_store_core::store::EpochIdentity>,
    pub(super) commit_request:
        Option<neural_stream_memory_ir_store_core::store::TransactionRequest>,
    pub(super) records: Vec<neural_stream_memory_ir_query_core::query::Record>,
    pub(super) results: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    pub(super) image: Option<neural_stream_memory_ir_image_core::image::Plan>,
    pub(super) edges: Vec<neural_stream_memory_ir_planner_core::DependencyEdge>,
    pub(super) manifest: Option<neural_stream_memory_ir_core::materialization::AdapterManifest>,
    pub(super) invalidated: Vec<String>,
    pub(super) remediation: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    pub(super) is_skill_admitted: bool,
    pub(super) is_resume_allowed: bool,
    /// Whether the rollback stage compensates an interrupted rollback: it runs
    /// as its own admitted effect and repository transaction, never a replay.
    pub(super) is_compensation: bool,
    pub(super) rollback: Option<RollbackRow>,
}

/// Observed rollback disclosure.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct RollbackRow {
    /// Restored active epoch.
    pub restored_epoch_blake3: String,
    /// Repository rollback receipt.
    pub receipt_blake3: String,
    /// Whether the invalidated claim remains visible after rollback.
    pub is_claim_visible: bool,
    /// Outside-world inference effects observed before rollback.
    pub irreversible_effect_count: u32,
    /// Always false: rollback restores memory and reverses no outside effect.
    pub is_external_effect_reversed: bool,
}

/// One path run: context, observed chain, rows, and the first denial.
pub struct Run {
    pub(super) control: Control,
    pub(super) context: Context,
    pub(super) chain: neural_stream_memory_ir_core::pilot::Chain,
    pub(super) rows: Vec<StageRow>,
    pub(super) denial: Option<(neural_stream_memory_ir_core::pilot::Stage, String)>,
    pub(super) interruption: Option<(neural_stream_memory_ir_core::pilot::Stage, String)>,
}

impl Run {
    /// Start one run under a control.
    #[must_use]
    pub fn new(control: Control) -> Self {
        Self {
            control,
            context: Context::default(),
            chain: neural_stream_memory_ir_core::pilot::Chain::new(),
            rows: Vec::new(),
            denial: None,
            interruption: None,
        }
    }

    /// Attempt one stage and bind its observation. Returns whether it bound.
    ///
    /// # Errors
    ///
    /// Returns a fixture or encoding failure outside the stage decision.
    pub(super) fn step(
        &mut self,
        host: &mut super::simulator::Host,
        stage: neural_stream_memory_ir_core::pilot::Stage,
    ) -> Result<bool, super::Error> {
        host.stage = stage;
        let outcome = dispatch(self, host, stage)?;
        if let Step::Observed(observation) = outcome {
            return Ok(self.bind(host, stage, observation));
        }
        if let Step::Denied(label) = outcome {
            host.deny();
            self.denial = Some((stage, label));
        } else if let Step::Interrupted(label) = outcome {
            self.interruption = Some((stage, label));
        }
        Ok(false)
    }

    fn bind(
        &mut self,
        host: &mut super::simulator::Host,
        stage: neural_stream_memory_ir_core::pilot::Stage,
        observation: Observation,
    ) -> bool {
        let predecessor = self.predecessor(stage);
        let facts = neural_stream_memory_ir_core::pilot::StageFacts {
            stage,
            standing: observation.standing,
            input: observation.input,
            output: observation.output,
            policy: observation.policy,
            authority: observation.authority,
            predecessor,
        };
        let (chain, bound) = std::mem::replace(
            &mut self.chain,
            neural_stream_memory_ir_core::pilot::Chain::new(),
        )
        .bind(facts);
        self.chain = chain;
        if let Err(error) = bound {
            host.deny();
            self.denial = Some((stage, format!("chain:{error:?}")));
            return false;
        }
        debug_assert_eq!(
            self.chain.receipts().last().map(|head| head.stage),
            Some(stage)
        );
        debug_assert!(self.denial.is_none());
        self.rows.push(StageRow {
            stage: format!("{stage:?}"),
            input_blake3: super::hex(facts.input),
            output_blake3: super::hex(facts.output),
            policy_blake3: super::hex(facts.policy),
            authority_blake3: super::hex(facts.authority),
            predecessor_blake3: predecessor.map(|value| super::hex(value.output)),
            detail: observation.detail,
        });
        true
    }

    fn predecessor(
        &self,
        stage: neural_stream_memory_ir_core::pilot::Stage,
    ) -> Option<neural_stream_memory_ir_core::pilot::Predecessor> {
        let head = self.chain.receipts().last()?;
        let mut predecessor = neural_stream_memory_ir_core::pilot::Predecessor {
            stage: head.stage,
            standing: neural_stream_memory_ir_core::pilot::Standing::Observed,
            output: head.output,
        };
        type Stage = neural_stream_memory_ir_core::pilot::Stage;
        if self.control == Control::ForgedReceipt && stage == Stage::Query {
            predecessor.output = super::Domain("neural-stream.pilot-forged.v1").named("receipt");
        }
        if self.control == Control::CarriedResult && stage == Stage::Image {
            predecessor.standing = neural_stream_memory_ir_core::pilot::Standing::Carried;
        }
        Some(predecessor)
    }

    /// Observed chain.
    #[must_use]
    pub const fn chain(&self) -> &neural_stream_memory_ir_core::pilot::Chain {
        &self.chain
    }
}

pub(super) fn dispatch(
    run: &mut Run,
    host: &mut super::simulator::Host,
    stage: neural_stream_memory_ir_core::pilot::Stage,
) -> Result<Step, super::Error> {
    match stage {
        neural_stream_memory_ir_core::pilot::Stage::Admission => intake::admission(run, host),
        neural_stream_memory_ir_core::pilot::Stage::Patch => intake::patch(run),
        neural_stream_memory_ir_core::pilot::Stage::Validation => conflict::validation(run),
        neural_stream_memory_ir_core::pilot::Stage::Commit => repository::commit(run, host),
        neural_stream_memory_ir_core::pilot::Stage::Query => repository::query(run, host),
        neural_stream_memory_ir_core::pilot::Stage::Image => image::assemble(run),
        neural_stream_memory_ir_core::pilot::Stage::Runtime => runtime::coordinate(run, host),
        neural_stream_memory_ir_core::pilot::Stage::Skill => runtime::tooling::skill(run, host),
        neural_stream_memory_ir_core::pilot::Stage::Invalidation => {
            retraction::invalidate(run, host)
        }
        neural_stream_memory_ir_core::pilot::Stage::Disablement => retraction::disable(run, host),
        neural_stream_memory_ir_core::pilot::Stage::Rollback => retraction::rollback(run, host),
    }
}

/// Admit one protected effect, honoring an explicit recovery resume decision.
pub(super) fn admit(run: &Run, host: &mut super::simulator::Host, label: &str) -> Option<String> {
    resumable(run, label, host.authorize(label))
}

/// Admit a compensation of one protected effect under its own idempotency
/// identity, honoring an explicit recovery resume decision.
pub(super) fn admit_compensation(
    run: &Run,
    host: &mut super::simulator::Host,
    label: &str,
) -> Option<String> {
    resumable(run, label, host.authorize_compensation(label))
}

/// The denial label of one admission outcome; a replay runs only when the
/// recovery decision allows it.
fn resumable(
    run: &Run,
    label: &str,
    admission: Result<
        neural_stream_memory_ir_core::pilot::Admission,
        neural_stream_memory_ir_core::pilot::EffectDenial,
    >,
) -> Option<String> {
    match admission {
        Ok(neural_stream_memory_ir_core::pilot::Admission::Execute) => None,
        Ok(neural_stream_memory_ir_core::pilot::Admission::Replay) => {
            (!run.context.is_resume_allowed).then(|| format!("{label}:replay-suppressed"))
        }
        Err(denial) => Some(format!("{label}:{denial:?}")),
    }
}

/// Offer an observed stage result.
pub(super) const fn observed(
    identities: [neural_stream_memory_ir_contracts_core::ContentIdentity; 4],
    detail: String,
) -> Step {
    Step::Observed(Observation {
        standing: neural_stream_memory_ir_core::pilot::Standing::Observed,
        input: identities[0],
        output: identities[1],
        policy: identities[2],
        authority: identities[3],
        detail,
    })
}

/// A remediation plan offered in place of an observed disablement.
pub(super) fn planned(
    remediation: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Step {
    Step::Observed(Observation {
        standing: neural_stream_memory_ir_core::pilot::Standing::Planned,
        input: remediation,
        output: remediation,
        policy: super::id(0x40),
        authority: super::id(0x41),
        detail: "remediation-plan-only".to_string(),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    // An uncertain publication is retained as an interruption, not a denial.
    fn run_records_commit_interruption() -> Result<(), super::super::Error> {
        let mut root = crate::pilot::compose(&crate::pilot::declaration())?;
        let mut run = crate::pilot::run_until(
            &mut root,
            super::Control::None,
            neural_stream_memory_ir_core::pilot::Stage::Validation,
        )?;
        root.host.fault = crate::pilot::Fault::PublicationUncertain;
        let bound = run.step(
            &mut root.host,
            neural_stream_memory_ir_core::pilot::Stage::Commit,
        )?;
        assert!(!bound);
        assert_eq!(
            run.interruption
                .as_ref()
                .map(|(_stage, label)| label.as_str()),
            Some("commit:PublicationUncertain")
        );
        assert_eq!(run.denial, None);
        Ok(())
    }
}
