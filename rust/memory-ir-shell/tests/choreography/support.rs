pub type TestResult = Result<(), &'static str>;
pub const FIXED: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

pub fn protocol_kinds() -> [neural_stream_memory_ir_core::choreography::CriticalProtocol; 4] {
    [
        neural_stream_memory_ir_core::choreography::CriticalProtocol::MemoryPublication,
        neural_stream_memory_ir_core::choreography::CriticalProtocol::ToolEffect,
        neural_stream_memory_ir_core::choreography::CriticalProtocol::CandidatePromotion,
        neural_stream_memory_ir_core::choreography::CriticalProtocol::EvidenceInvalidation,
    ]
}

pub fn state(
    compiled: &neural_stream_memory_ir_shell::choreography::CompiledProtocol,
) -> Result<neural_stream_memory_ir_core::choreography::SessionState, &'static str> {
    let epoch = neural_stream_memory_ir_core::choreography::ProtocolEpoch::new(1)
        .map_err(|_error| "epoch must validate")?;
    neural_stream_memory_ir_core::choreography::SessionState::new(
        compiled.contract(),
        neural_stream_memory_ir_core::choreography::SessionIdentity::from_bytes([90; 32]),
        epoch,
        neural_stream_memory_ir_core::choreography::CheckpointIdentity::from_bytes([91; 32]),
    )
    .map_err(|_error| "session must validate")
}

pub fn actor_for(
    role: neural_stream_memory_ir_core::choreography::MemoryRole,
) -> neural_stream_memory_ir_core::choreography::ActorIdentity {
    neural_stream_memory_ir_core::choreography::ActorIdentity::from_bytes([role_number(role); 32])
}

pub fn location_for(
    role: neural_stream_memory_ir_core::choreography::MemoryRole,
) -> neural_stream_memory_ir_core::choreography::LocationIdentity {
    neural_stream_memory_ir_core::choreography::LocationIdentity::from_bytes(
        [role_number(role).saturating_add(100); 32],
    )
}

pub fn core_authority(
    state: &neural_stream_memory_ir_core::choreography::SessionState,
    role: neural_stream_memory_ir_core::choreography::MemoryRole,
    operations: &[neural_stream_memory_ir_core::choreography::OperationIdentity],
) -> Result<neural_stream_memory_ir_core::choreography::AuthorityFacts, &'static str> {
    Ok(neural_stream_memory_ir_core::choreography::AuthorityFacts {
        actor: actor_for(role),
        role,
        location: location_for(role),
        session: state.session(),
        protocol: state.protocol(),
        projection: state.projection(),
        epoch: state.epoch(),
        runtime_seal: neural_stream_memory_ir_core::choreography::RuntimeSealIdentity::from_bytes(
            [role_number(role).saturating_add(20); 32],
        ),
        capabilities: neural_stream_memory_ir_core::choreography::CapabilityFacts::new(
            neural_stream_memory_ir_core::choreography::CapabilityDraft {
                can_join: true,
                can_send: true,
                can_receive: true,
                operations: operations.to_vec(),
            },
        )
        .map_err(|_error| "capabilities must validate")?,
    })
}

pub fn joined_state(
    compiled: &neural_stream_memory_ir_shell::choreography::CompiledProtocol,
) -> Result<neural_stream_memory_ir_core::choreography::SessionState, &'static str> {
    let mut current = state(compiled)?;
    for role in compiled.contract().participants() {
        let authority = core_authority(&current, *role, &[])?;
        current = match neural_stream_memory_ir_core::choreography::decide_join(
            &current,
            compiled.contract(),
            neural_stream_memory_ir_core::choreography::JoinRequest {
                actor: actor_for(*role),
                role: *role,
                location: location_for(*role),
                session: current.session(),
                protocol: current.protocol(),
                epoch: current.epoch(),
            },
            &authority,
        )
        .map_err(|_error| "participant must join")?
        {
            neural_stream_memory_ir_core::choreography::JoinDecision::Joined(next)
            | neural_stream_memory_ir_core::choreography::JoinDecision::Existing(next) => next,
        };
    }
    debug_assert_eq!(
        current.participants().len(),
        compiled.contract().participants().len()
    );
    debug_assert!(compiled.contract().participants().iter().all(|role| {
        current
            .participants()
            .iter()
            .any(|binding| binding.role == *role)
    }));
    Ok(current)
}

pub struct FakePorts {
    pub calls: Vec<&'static str>,
    pub receipts: Vec<neural_stream_memory_ir_shell::choreography::RuntimeReceipt>,
    pub fail_receipt: bool,
    pub delivery_receipt: neural_stream_memory_ir_core::choreography::ReceiptIdentity,
    /// Observation the effect port reports instead of the executed plan's own.
    pub observation: Option<neural_stream_memory_ir_core::choreography::ObservedEffect>,
}

impl FakePorts {
    pub const fn new() -> Self {
        Self {
            calls: Vec::new(),
            receipts: Vec::new(),
            fail_receipt: false,
            delivery_receipt:
                neural_stream_memory_ir_core::choreography::ReceiptIdentity::from_bytes([100; 32]),
            observation: None,
        }
    }
}

impl neural_stream_memory_ir_shell::choreography::RuntimePorts for FakePorts {
    fn deliver_message(
        &mut self,
        _plan: neural_stream_memory_ir_core::choreography::MessagePlan,
    ) -> Result<
        neural_stream_memory_ir_core::choreography::ReceiptIdentity,
        neural_stream_memory_ir_shell::choreography::ChoreographyFailure,
    > {
        self.calls.try_reserve(1).map_err(|_error| {
            neural_stream_memory_ir_shell::choreography::ChoreographyFailure::RuntimePort
        })?;
        self.calls.push("deliver");
        Ok(self.delivery_receipt)
    }

    fn execute_effect(
        &mut self,
        plan: neural_stream_memory_ir_core::choreography::EffectPlan,
    ) -> Result<
        neural_stream_memory_ir_core::choreography::ObservedEffect,
        neural_stream_memory_ir_shell::choreography::ChoreographyFailure,
    > {
        self.calls.push("effect");
        if let Some(observation) = self.observation {
            return Ok(observation);
        }
        Ok(
            neural_stream_memory_ir_core::choreography::ObservedEffect::new(
                plan.message.idempotency(),
                plan.operation,
                neural_stream_memory_ir_core::choreography::ReceiptIdentity::from_bytes([101; 32]),
            )?,
        )
    }

    fn record_receipt(
        &mut self,
        receipt: &neural_stream_memory_ir_shell::choreography::RuntimeReceipt,
    ) -> Result<(), neural_stream_memory_ir_shell::choreography::ChoreographyFailure> {
        self.calls.push("receipt");
        if self.fail_receipt {
            return Err(
                neural_stream_memory_ir_shell::choreography::ChoreographyFailure::RuntimePort,
            );
        }
        self.receipts.push(receipt.clone());
        Ok(())
    }
}

pub fn identity_hex(bytes: [u8; 32]) -> String {
    blake3::Hash::from_bytes(bytes).to_hex().to_string()
}

const fn role_number(role: neural_stream_memory_ir_core::choreography::MemoryRole) -> u8 {
    match role {
        neural_stream_memory_ir_core::choreography::MemoryRole::Compiler => 1,
        neural_stream_memory_ir_core::choreography::MemoryRole::Authority => 2,
        neural_stream_memory_ir_core::choreography::MemoryRole::Repository => 3,
        neural_stream_memory_ir_core::choreography::MemoryRole::Publisher => 4,
        neural_stream_memory_ir_core::choreography::MemoryRole::Requester => 5,
        neural_stream_memory_ir_core::choreography::MemoryRole::Executor => 6,
        neural_stream_memory_ir_core::choreography::MemoryRole::Observer => 7,
        neural_stream_memory_ir_core::choreography::MemoryRole::Proposer => 8,
        neural_stream_memory_ir_core::choreography::MemoryRole::Evaluator => 9,
        neural_stream_memory_ir_core::choreography::MemoryRole::Promoter => 10,
        neural_stream_memory_ir_core::choreography::MemoryRole::Detector => 11,
    }
}
