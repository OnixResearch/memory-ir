#[derive(Default)]
pub struct Fake {
    pub calls: Vec<&'static str>,
    pub fenced: bool,
    pub disabled: bool,
    pub effects: u64,
    pub deny: bool,
    pub stale: bool,
    pub revoked: bool,
    pub boundary_time: Option<i64>,
    pub corrupt: bool,
    pub authority_error: Option<super::fixtures::PortFailure>,
    pub effect_error: Option<super::fixtures::PortFailure>,
    pub journal: Vec<super::fixtures::Observation>,
}

impl neural_stream_memory_ir_shell::materialization::AuthorityPort for Fake {
    fn current_authority(
        &mut self,
        command: super::fixtures::Command,
    ) -> Result<super::fixtures::Facts, super::fixtures::PortFailure> {
        self.calls.push("authority");
        if let Some(error) = self.authority_error {
            return Err(error);
        }
        let mut facts = super::fixtures::facts(command);
        facts.allowed = !self.deny;
        if self.stale {
            facts.snapshot.epoch = super::fixtures::id(99);
        }
        Ok(facts)
    }
}

impl Fake {
    pub fn execute(
        &mut self,
        permit: super::fixtures::Permit,
    ) -> Result<super::fixtures::Observation, super::fixtures::PortFailure> {
        if self.revoked
            || self
                .boundary_time
                .is_some_and(|time| time >= permit.valid_until())
        {
            return Err(super::fixtures::PortFailure::AuthorityRevoked);
        }
        let command = permit.command();
        if let Some(previous) = self.journal.iter().find(|item| item.command == command) {
            return Ok(*previous);
        }
        let result = self.apply(command.step)?;
        self.effects = self.effects.saturating_add(1);
        let receipt = match command.step {
            super::fixtures::Step::FenceRoutes => super::fixtures::id(50),
            super::fixtures::Step::DisableAdapter => super::fixtures::id(51),
            super::fixtures::Step::ObserveFallback => super::fixtures::id(52),
        };
        let observed = super::fixtures::Observation {
            command,
            decision: permit.decision(),
            receipt,
            result,
        };
        self.journal.push(observed);
        if let Some(error) = self.effect_error {
            return Err(error);
        }
        let mut returned = observed;
        if self.corrupt {
            returned.decision = super::fixtures::id(99);
        }
        assert!(self.fenced);
        assert!(self.effects <= 3);
        Ok(returned)
    }

    const fn apply(
        &mut self,
        step: super::fixtures::Step,
    ) -> Result<super::fixtures::Effect, super::fixtures::PortFailure> {
        match step {
            super::fixtures::Step::FenceRoutes => {
                self.fenced = true;
                Ok(super::fixtures::Effect::RoutesFenced)
            }
            super::fixtures::Step::DisableAdapter if self.fenced => {
                self.disabled = true;
                Ok(super::fixtures::Effect::AdapterDisabled { remaining: 0 })
            }
            super::fixtures::Step::ObserveFallback if self.fenced && self.disabled => {
                Ok(super::fixtures::Effect::FallbackObserved {
                    identity: super::fixtures::id(15),
                    adapter_omitted: true,
                })
            }
            super::fixtures::Step::DisableAdapter | super::fixtures::Step::ObserveFallback => {
                Err(super::fixtures::PortFailure::Unavailable)
            }
        }
    }
}

impl neural_stream_memory_ir_shell::materialization::RouteFencePort for Fake {
    fn fence_routes(
        &mut self,
        permit: super::fixtures::Permit,
    ) -> Result<super::fixtures::Observation, super::fixtures::PortFailure> {
        self.calls.push("fence");
        self.execute(permit)
    }
}

impl neural_stream_memory_ir_shell::materialization::DisablePort for Fake {
    fn disable_adapter(
        &mut self,
        permit: super::fixtures::Permit,
    ) -> Result<super::fixtures::Observation, super::fixtures::PortFailure> {
        self.calls.push("disable");
        self.execute(permit)
    }
}

impl neural_stream_memory_ir_shell::materialization::FallbackPort for Fake {
    fn observe_fallback(
        &mut self,
        permit: super::fixtures::Permit,
    ) -> Result<super::fixtures::Observation, super::fixtures::PortFailure> {
        self.calls.push("fallback");
        self.execute(permit)
    }
}
