//! Explicit fixture facts for the bounded retention campaign.

const SCENARIO_TIME: i64 = 4_000;
const EXPIRES_AT: i64 = 3_000;
const AUTHORITY_OBSERVED_AT: i64 = 2_000;
const AUTHORITY_VALID_UNTIL: i64 = 9_000;

/// Configured authority grant for one scenario.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Grant {
    /// No destructive operation is authorized.
    None,
    /// Only hold release is authorized.
    Release,
    /// Both hold release and payload purge are authorized.
    Both,
}

/// Return one synthetic content identity.
pub(super) const fn identity(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

/// Return one validated artifact identity.
pub(super) fn artifact(
    text: &str,
) -> Result<neural_stream_memory_ir_contracts_core::ArtifactId, crate::retention::Failure> {
    neural_stream_memory_ir_contracts_core::ArtifactId::parse(text)
        .map_err(|_error| crate::retention::Failure::Fixture)
}

/// Reviewed policy used by the campaign.
pub(super) const fn policy() -> neural_stream_memory_ir_core::retention::Policy {
    neural_stream_memory_ir_core::retention::Policy {
        policy_identity: identity(0x41),
        requires_redaction: false,
        withdraw_on_expiry: false,
        allows_unresolved_remediation: false,
        max_locations: 16,
        max_dependents: 16,
        max_derivatives: 16,
        max_holds: 4,
    }
}

/// Current authority observations for the campaign.
pub(super) const fn authority(
    grant: Grant,
) -> neural_stream_memory_ir_core::retention::AuthorityFacts {
    neural_stream_memory_ir_core::retention::AuthorityFacts {
        decision_identity: identity(0x51),
        can_purge: matches!(grant, Grant::Both),
        can_release_hold: matches!(grant, Grant::Release | Grant::Both),
        observed_at: AUTHORITY_OBSERVED_AT,
        valid_until: AUTHORITY_VALID_UNTIL,
    }
}

/// One enumerated location with its observation state.
pub(super) const fn location(
    class: neural_stream_memory_ir_core::retention::LocationClass,
    byte: u8,
    observed: bool,
) -> neural_stream_memory_ir_core::retention::LocationInventory {
    neural_stream_memory_ir_core::retention::LocationInventory {
        class,
        location_identity: identity(byte),
        content_identity: identity(0x11),
        observed,
    }
}

/// Every bound location of the campaign artifact, all observed.
pub(super) fn locations() -> Vec<neural_stream_memory_ir_core::retention::LocationInventory> {
    vec![
        location(
            neural_stream_memory_ir_core::retention::LocationClass::Primary,
            0x21,
            true,
        ),
        location(
            neural_stream_memory_ir_core::retention::LocationClass::Cache,
            0x22,
            true,
        ),
        location(
            neural_stream_memory_ir_core::retention::LocationClass::Replica,
            0x23,
            true,
        ),
        location(
            neural_stream_memory_ir_core::retention::LocationClass::Backup,
            0x24,
            true,
        ),
        location(
            neural_stream_memory_ir_core::retention::LocationClass::Export,
            0x25,
            true,
        ),
        location(
            neural_stream_memory_ir_core::retention::LocationClass::Queue,
            0x26,
            true,
        ),
    ]
}

/// One active hold observed by the shell.
pub(super) fn hold() -> neural_stream_memory_ir_core::retention::Hold {
    neural_stream_memory_ir_core::retention::Hold {
        hold_identity: identity(0x61),
        basis: "open-incident-review".to_string(),
    }
}

/// One explicit request to release the campaign hold.
pub(super) const fn release(grant: Grant) -> neural_stream_memory_ir_core::retention::HoldRelease {
    neural_stream_memory_ir_core::retention::HoldRelease {
        hold_identity: identity(0x61),
        authority: authority(grant),
    }
}

/// One dependent artifact in the invalidation closure.
pub(super) fn dependent(
    text: &str,
    state: neural_stream_memory_ir_core::retention::DependentState,
) -> Result<neural_stream_memory_ir_core::retention::Dependent, crate::retention::Failure> {
    Ok(neural_stream_memory_ir_core::retention::Dependent {
        artifact_id: artifact(text)?,
        kind: neural_stream_memory_ir_contracts_core::ArtifactKind::ActivationImage,
        state,
    })
}

/// One parametric derivative of the campaign artifact.
pub(super) const fn derivative(
    byte: u8,
    state: neural_stream_memory_ir_core::retention::DerivativeState,
) -> neural_stream_memory_ir_core::retention::Derivative {
    neural_stream_memory_ir_core::retention::Derivative {
        derivative_identity: identity(byte),
        state,
    }
}

/// Baseline request: expired, authorized, and fully enumerated.
pub(super) fn request()
-> Result<neural_stream_memory_ir_core::retention::Request, crate::retention::Failure> {
    Ok(neural_stream_memory_ir_core::retention::Request {
        artifact_id: artifact("artifact:evidence:retention")?,
        kind: neural_stream_memory_ir_contracts_core::ArtifactKind::Evidence,
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
        content_identity: identity(0x11),
        sensitivity: neural_stream_memory_ir_core::retention::SensitivityClass::Restricted,
        purpose: Some(neural_stream_memory_ir_core::retention::Purpose {
            label: "incident-review".to_string(),
        }),
        schedule: neural_stream_memory_ir_core::retention::Schedule {
            expires_at: Some(EXPIRES_AT),
        },
        current_time: Some(SCENARIO_TIME),
        holds: Vec::new(),
        release: None,
        locations: locations(),
        inventory_complete: true,
        required_copies: vec![identity(0x11)],
        dependents: Vec::new(),
        derivatives: Vec::new(),
        authority: Some(authority(Grant::Both)),
        policy: policy(),
        scope: neural_stream_memory_ir_core::retention::Scope::Whole,
        lineage_identity: Some(identity(0x31)),
    })
}

/// The tombstone a completed purge of the campaign artifact leaves, under the
/// campaign purge authority and naming the given lineage root.
pub(super) fn tombstone(lineage: Option<u8>) -> crate::retention::Tombstone {
    crate::retention::Tombstone {
        artifact_id: "artifact:evidence:retention".to_string(),
        content_blake3: crate::retention::evidence::identity_hex(identity(0x11)),
        policy_blake3: crate::retention::evidence::identity_hex(identity(0x41)),
        authority_blake3: Some(crate::retention::evidence::identity_hex(identity(0x51))),
        lineage_blake3: lineage
            .map(|byte| crate::retention::evidence::identity_hex(identity(byte))),
    }
}

/// Wrap one core request in the shell application request.
pub(super) fn application(
    facts: neural_stream_memory_ir_core::retention::Request,
    idempotency_byte: u8,
) -> super::super::flow::Request {
    super::super::flow::Request {
        idempotency_identity: identity(idempotency_byte),
        request_identity: identity(idempotency_byte.wrapping_add(1)),
        facts,
        adapter_identity: "neural-stream.memory-retention-fixture.v1".to_string(),
    }
}
