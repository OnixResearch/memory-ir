/// Current stage-specific authority observed for one effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AuthorityFact {
    /// Stage the authority was issued for.
    pub stage: super::Stage,
    /// Effect identity the authority names.
    pub effect: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Authority epoch the fact was observed at.
    pub authority_epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// One requested protected effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EffectRequest {
    /// Requesting stage.
    pub stage: super::Stage,
    /// Exact effect identity.
    pub effect: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current authority, if any was observed.
    pub authority: Option<AuthorityFact>,
    /// Idempotency identity, if any was supplied.
    pub idempotency: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Resource bytes the effect may consume.
    pub resource_bytes: u64,
    /// Tool calls the effect consumes.
    pub tool_call_count: u32,
}

/// The frozen effect declaration and ceilings.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectPolicy {
    /// Declared protected effects by stage.
    pub declared: alloc::vec::Vec<(
        super::Stage,
        neural_stream_memory_ir_contracts_core::ContentIdentity,
    )>,
    /// Current authority epoch.
    pub authority_epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Frozen ceilings.
    pub ceilings: super::Ceilings,
}

/// Effect admission result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Admission {
    /// The effect may execute once.
    Execute,
    /// The idempotency identity was already admitted; the effect must not run again.
    Replay,
}

/// Protected effect denial.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EffectDenial {
    /// An earlier or equal stage was denied; dependent effects stay blocked.
    DependentOfDenied(super::Stage),
    /// The effect is the all-zero placeholder or is not declared for the stage.
    UndeclaredEffect,
    /// No current authority was observed.
    AuthorityMissing,
    /// The authority belongs to another stage.
    AuthorityWrongStage,
    /// The authority names another effect.
    AuthorityWrongEffect,
    /// The authority epoch is not current.
    AuthorityStale,
    /// No idempotency identity was supplied, or it is the all-zero placeholder.
    IdempotencyMissing,
    /// The idempotency identity was already used for another effect.
    IdempotencyConflict,
    /// The protected-effect ceiling would be exceeded.
    EffectCeiling,
    /// The tool-call ceiling would be exceeded.
    ToolCallCeiling,
    /// The resource ceiling would be exceeded.
    ResourceCeiling,
}

/// Admitted effects, spent budgets, and the first denied stage.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Ledger {
    admitted: alloc::vec::Vec<(
        neural_stream_memory_ir_contracts_core::ContentIdentity,
        neural_stream_memory_ir_contracts_core::ContentIdentity,
    )>,
    tool_call_count: u32,
    resource_bytes: u64,
    blocked_from: Option<super::Stage>,
}

/// Budget state after one newly admitted effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Charge {
    /// Idempotency identity and effect identity of the admitted effect.
    entry: (
        neural_stream_memory_ir_contracts_core::ContentIdentity,
        neural_stream_memory_ir_contracts_core::ContentIdentity,
    ),
    /// Admitted tool calls including this effect.
    tool_call_count: u32,
    /// Charged resource bytes including this effect.
    resource_bytes: u64,
}

impl Ledger {
    /// An empty ledger: no admitted effects, spent budgets, or denied stage.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            admitted: alloc::vec::Vec::new(),
            tool_call_count: 0,
            resource_bytes: 0,
            blocked_from: None,
        }
    }

    /// Return the earliest denied stage, if any.
    #[must_use]
    pub const fn blocked_from(&self) -> Option<super::Stage> {
        self.blocked_from
    }

    /// Return the number of admitted distinct effects.
    #[must_use]
    pub fn admitted_effect_count(&self) -> u64 {
        self.admitted.iter().map(|_entry| 1_u64).sum()
    }

    /// Return the admitted tool calls.
    #[must_use]
    pub const fn tool_call_count(&self) -> u32 {
        self.tool_call_count
    }

    /// Return the ledger with a denied stage recorded so every dependent
    /// protected effect is blocked.
    #[must_use]
    pub fn deny_stage(self, stage: super::Stage) -> Self {
        let blocked_from = Some(
            self.blocked_from
                .map_or(stage, |blocked| blocked.min(stage)),
        );
        Self {
            blocked_from,
            ..self
        }
    }

    // r[impl memory_pilot.authority]
    /// Admit one protected effect against current authority and ceilings.
    ///
    /// Returns the next ledger state with the admission outcome. The outcome
    /// is the first dependency, declaration, authority, idempotency, or
    /// ceiling denial, if any; a denial blocks every dependent stage in the
    /// returned ledger.
    #[must_use = "the returned ledger records this admission or denial"]
    pub fn admit(
        self,
        policy: &EffectPolicy,
        request: &EffectRequest,
    ) -> (Self, Result<Admission, EffectDenial>) {
        if let Some(blocked) = self
            .blocked_from
            .filter(|blocked| *blocked <= request.stage)
        {
            return (self, Err(EffectDenial::DependentOfDenied(blocked)));
        }
        match self.decide(policy, request) {
            Ok(Some(charge)) => (self.record(charge), Ok(Admission::Execute)),
            Ok(None) => (self, Ok(Admission::Replay)),
            Err(denial) => (self.deny_stage(request.stage), Err(denial)),
        }
    }

    /// Decide one request; `None` means the idempotency identity was already
    /// admitted for the same effect.
    fn decide(
        &self,
        policy: &EffectPolicy,
        request: &EffectRequest,
    ) -> Result<Option<Charge>, EffectDenial> {
        if super::is_unbound(request.effect)
            || !policy.declared.contains(&(request.stage, request.effect))
        {
            return Err(EffectDenial::UndeclaredEffect);
        }
        check_authority(policy, request)?;
        let key = request
            .idempotency
            .filter(|key| !super::is_unbound(*key))
            .ok_or(EffectDenial::IdempotencyMissing)?;
        if let Some(entry) = self.admitted.iter().find(|entry| entry.0 == key) {
            return if entry.1 == request.effect {
                Ok(None)
            } else {
                Err(EffectDenial::IdempotencyConflict)
            };
        }
        let ceilings = policy.ceilings;
        let effect_count = self.admitted_effect_count().saturating_add(1);
        if effect_count > u64::from(ceilings.protected_effect_count) {
            return Err(EffectDenial::EffectCeiling);
        }
        let tool_call_count = self
            .tool_call_count
            .checked_add(request.tool_call_count)
            .filter(|count| *count <= ceilings.tool_call_count)
            .ok_or(EffectDenial::ToolCallCeiling)?;
        let resource_bytes = self
            .resource_bytes
            .checked_add(request.resource_bytes)
            .filter(|bytes| *bytes <= ceilings.resource_bytes)
            .ok_or(EffectDenial::ResourceCeiling)?;
        debug_assert!(tool_call_count <= ceilings.tool_call_count);
        debug_assert!(resource_bytes <= ceilings.resource_bytes);
        Ok(Some(Charge {
            entry: (key, request.effect),
            tool_call_count,
            resource_bytes,
        }))
    }

    /// Return the ledger with one newly admitted effect charged.
    fn record(self, charge: Charge) -> Self {
        let mut admitted = self.admitted;
        admitted.push(charge.entry);
        Self {
            admitted,
            tool_call_count: charge.tool_call_count,
            resource_bytes: charge.resource_bytes,
            blocked_from: self.blocked_from,
        }
    }
}

fn check_authority(policy: &EffectPolicy, request: &EffectRequest) -> Result<(), EffectDenial> {
    let fact = request.authority.ok_or(EffectDenial::AuthorityMissing)?;
    if fact.stage != request.stage {
        return Err(EffectDenial::AuthorityWrongStage);
    }
    if fact.effect != request.effect {
        return Err(EffectDenial::AuthorityWrongEffect);
    }
    if fact.authority_epoch != policy.authority_epoch || super::is_unbound(fact.authority_epoch) {
        return Err(EffectDenial::AuthorityStale);
    }
    Ok(())
}
