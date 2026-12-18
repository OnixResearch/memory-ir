//! Protected signing through external custody under current authority.

/// One protected-effect request as the shell receives it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Protection {
    /// Requested effect class.
    pub effect: neural_stream_memory_ir_core::operations::Effect,
    /// Subject to sign, such as a release identity.
    pub subject: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Policy identity the requester was built against.
    pub policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Requesting actor.
    pub actor: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Explicit current time supplied by the caller.
    pub now_ms: u64,
    /// Reviewed authority policy.
    pub authority: neural_stream_memory_ir_core::operations::AuthorityPolicy,
}

/// Result of one protected-effect request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Protected {
    /// External custody signed the permitted subject.
    Signed {
        /// Observed signature.
        signature: super::super::interfaces::Signature,
        /// Revocation-observation age at admission.
        revocation_age_ms: u64,
    },
    /// The core denied the request before any signing request.
    Denied(neural_stream_memory_ir_core::operations::AuthorityDenial),
    /// The frozen signing-request ceiling was already reached.
    CeilingReached,
}

// r[impl memory_operations.authority]
/// Obtain facts through the owned ports, admit them in the core, and only
/// then forward the permit to external custody.
///
/// # Errors
///
/// Returns a port failure, or [`super::super::Error::InfrastructureValue`]
/// when an adapter returned an unmapped provider object.
pub fn protect(
    root: &mut super::super::Root,
    protection: &Protection,
) -> Result<Protected, super::super::Error> {
    let credential = super::super::interfaces::CredentialFactPort::credential(
        &mut root.adapters.custody,
        protection.actor,
    )
    .map_err(super::super::Error::Port)?;
    let revocation = super::super::interfaces::RevocationFactPort::revocation(
        &mut root.adapters.feed,
        credential.key.key,
    )
    .map_err(super::super::Error::Port)?;
    if !credential.class.is_domain() || !revocation.class.is_domain() {
        return Err(super::super::Error::InfrastructureValue);
    }
    let claim = neural_stream_memory_ir_core::operations::Claim {
        effect: protection.effect,
        subject: protection.subject,
        policy: protection.policy,
        now_ms: protection.now_ms,
        credential: credential.credential,
        revocation: revocation.revocation,
        key: credential.key,
        authority: protection.authority,
    };
    let permit = match neural_stream_memory_ir_core::operations::admit_protected(
        root.deployment(),
        &claim,
    ) {
        Ok(permit) => permit,
        Err(denial) => return Ok(Protected::Denied(denial)),
    };
    let ceiling_count = root.deployment().ceilings().signing_request_count;
    if root.adapters.custody.signing_request_count >= ceiling_count {
        return Ok(Protected::CeilingReached);
    }
    let signature = super::super::interfaces::SignerPort::sign(&mut root.adapters.custody, &permit)
        .map_err(super::super::Error::Port)?;
    debug_assert_eq!(signature.subject, protection.subject);
    debug_assert_eq!(signature.key, permit.key());
    Ok(Protected::Signed {
        signature,
        revocation_age_ms: permit.revocation_age_ms(),
    })
}
