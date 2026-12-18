//! Controlled external-custody and revocation-feed fakes. No key material exists.

/// Fake external custodian: credential facts, key status, signing, and revocation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Custody {
    /// Class every credential observation reports.
    pub class: super::super::interfaces::FactClass,
    /// Authenticated actor facts returned for every actor.
    pub credential: neural_stream_memory_ir_core::operations::Credential,
    /// Key-status facts.
    pub key: neural_stream_memory_ir_core::operations::KeyFacts,
    /// Signing requests received.
    pub signing_request_count: u32,
}

impl Custody {
    /// Custodian holding one available external key for one signer actor.
    #[must_use]
    pub fn fixture() -> Self {
        Self {
            class: super::super::interfaces::FactClass::Domain,
            credential: neural_stream_memory_ir_core::operations::Credential {
                actor: super::super::id(0x71),
                service: neural_stream_memory_ir_core::operations::Service::Signer,
                capabilities: vec![neural_stream_memory_ir_core::operations::Effect::Sign],
            },
            key: neural_stream_memory_ir_core::operations::KeyFacts {
                key: super::super::id(0x72),
                state: neural_stream_memory_ir_core::operations::KeyState::Available,
                is_external: true,
            },
            signing_request_count: 0,
        }
    }
}

impl super::super::interfaces::CredentialFactPort for Custody {
    fn credential(
        &mut self,
        actor: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<super::super::interfaces::CredentialObservation, crate::materialization::PortFailure>
    {
        if actor.ne(&self.credential.actor) {
            return Err(crate::materialization::PortFailure::MissingCapability);
        }
        Ok(super::super::interfaces::CredentialObservation {
            class: self.class,
            credential: self.credential.clone(),
            key: self.key,
        })
    }
}

impl super::super::interfaces::SignerPort for Custody {
    fn sign(
        &mut self,
        permit: &neural_stream_memory_ir_core::operations::Permit,
    ) -> Result<super::super::interfaces::Signature, crate::materialization::PortFailure> {
        self.signing_request_count = self.signing_request_count.saturating_add(1);
        let is_available = matches!(
            self.key.state,
            neural_stream_memory_ir_core::operations::KeyState::Available
        );
        if permit.key().ne(&self.key.key) || !is_available {
            return Err(crate::materialization::PortFailure::AuthorityRevoked);
        }
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"neural-stream.fake-custody-signature.v1\0");
        hasher.update(&permit.key().digest_bytes());
        hasher.update(&permit.subject().digest_bytes());
        Ok(super::super::interfaces::Signature {
            key: permit.key(),
            subject: permit.subject(),
            signature: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                *hasher.finalize().as_bytes(),
            ),
        })
    }
}

impl super::super::interfaces::OperatorActionPort for Custody {
    fn execute(
        &mut self,
        plan: &neural_stream_memory_ir_core::operations::ActionPlan,
    ) -> super::Executed {
        let request = plan.request;
        let is_revocation = matches!(
            request.action,
            neural_stream_memory_ir_core::operations::Action::RevokeKey
        );
        if !is_revocation || request.subject.ne(&self.key.key) {
            return Err(crate::materialization::PortFailure::MissingCapability);
        }
        self.key.state = neural_stream_memory_ir_core::operations::KeyState::Revoked;
        Ok(Some(neural_stream_memory_ir_core::operations::Execution {
            idempotency: request.idempotency,
            is_succeeded: true,
        }))
    }
}

/// Fake revocation feed delivering one configured observation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Feed {
    /// Class every observation reports.
    pub class: super::super::interfaces::FactClass,
    /// Delivered revocation facts.
    pub revocation: neural_stream_memory_ir_core::operations::Revocation,
}

impl Feed {
    /// Feed observed at one instant with nothing revoked.
    #[must_use]
    pub const fn observed_at(observed_at_ms: u64) -> Self {
        Self {
            class: super::super::interfaces::FactClass::Domain,
            revocation: neural_stream_memory_ir_core::operations::Revocation::Observed(
                neural_stream_memory_ir_core::operations::Feed {
                    observed_at_ms,
                    is_actor_revoked: false,
                    is_key_revoked: false,
                },
            ),
        }
    }
}

impl super::super::interfaces::RevocationFactPort for Feed {
    fn revocation(
        &mut self,
        _key: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<super::super::interfaces::RevocationObservation, crate::materialization::PortFailure>
    {
        Ok(super::super::interfaces::RevocationObservation {
            class: self.class,
            revocation: self.revocation,
        })
    }
}
