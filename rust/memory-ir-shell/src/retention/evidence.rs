//! BLAKE3-bound retention receipts.
//!
//! A receipt binds policy, authority, any requested hold release and its
//! authority, artifact, purpose, schedule, hold, enumerated locations,
//! dependents, derivatives, plans, observed effects, unresolved items, and
//! non-claims. It never reproduces purged payload bytes and never claims legal
//! compliance or model unlearning.

/// Terminal observed status of one retention operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// The payload remains available and no effect was planned.
    Retained,
    /// The request was refused under explicit policy or authority facts.
    Refused,
    /// Active eligibility was withdrawn while payload bytes remain.
    Withdrawn,
    /// Withdrawal was planned, but no authorized source transition was observed.
    WithdrawalRequired,
    /// A bounded redacted projection is required before further retention.
    RedactionRequired,
    /// Every enumerated non-authoritative retrieval copy reported an observed
    /// removal, from a complete inventory that names at least one.
    CacheEvicted,
    /// Every enumerated location reported an observed payload deletion.
    PayloadPurged,
    /// The purge or cache eviction is incomplete: at least one location has no
    /// observed successful removal, or the inventory was incomplete or named no
    /// location to remove.
    DeletionIncomplete,
    /// Dependents or derivatives block the purge until they are remediated.
    /// Each fence and disable step is recorded observed or unobserved, and
    /// `route_fenced` and `adapter_disabled` say whether any was observed.
    PurgeBlocked,
}

/// One planned or observed effect recorded in a receipt.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Effect {
    /// Effect class: a location, a dependent artifact, or a derivative.
    pub class: &'static str,
    /// Stable subject label including class and identity where known.
    pub subject: String,
    /// Planned operation label.
    pub action: &'static str,
    /// Observed adapter identity, when an adapter ran.
    pub adapter_identity: Option<String>,
    /// Observed outcome label.
    pub outcome: &'static str,
    /// Whether enumeration or an adapter observed this subject.
    pub is_observed: bool,
}

/// Non-sensitive audit record a completed purge leaves in place of its payload.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Tombstone {
    /// Artifact identity.
    pub artifact_id: String,
    /// Historical content identity kept as a non-recoverable reference.
    pub content_blake3: String,
    /// Reviewed policy identity that required the purge.
    pub policy_blake3: String,
    /// Authority decision identity of the purge, when one was required.
    pub authority_blake3: Option<String>,
    /// Lineage root identity, when the request supplied one.
    pub lineage_blake3: Option<String>,
}

/// BLAKE3-bound receipt for one retention operation.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Receipt {
    /// Receipt schema.
    pub schema: &'static str,
    /// Content identity of the complete request.
    pub request_blake3: String,
    /// Retry-coalescing identity of this operation.
    pub idempotency_blake3: String,
    /// Exact inbound adapter identity.
    pub adapter_identity: String,
    /// Artifact identity.
    pub artifact_id: String,
    /// Artifact family label.
    pub artifact_kind: &'static str,
    /// Caller-verified payload content identity.
    pub artifact_blake3: String,
    /// Reviewed policy identity.
    pub policy_blake3: String,
    /// Authority decision identity, when one was supplied.
    pub authority_blake3: Option<String>,
    /// Time at which the supplied authority was observed.
    pub authority_observed_at: Option<i64>,
    /// Exclusive expiry of the supplied authority.
    pub authority_valid_until: Option<i64>,
    /// Declared retention purpose label, when one exists.
    pub purpose: Option<String>,
    /// Exclusive scheduled expiry, when one exists.
    pub schedule_expires_at: Option<i64>,
    /// Current time supplied to the core, when one was observed.
    pub current_time: Option<i64>,
    /// Active hold identities reported by the shell, in ascending identity
    /// order.
    pub hold_blake3: Vec<String>,
    /// Hold identities released by current authority in this decision, in
    /// ascending identity order.
    pub released_hold_blake3: Vec<String>,
    /// Hold a requested release names, whether or not the release was granted.
    pub release_hold_blake3: Option<String>,
    /// Decision identity of the authority supplied for a requested hold
    /// release, whether or not it permitted the release.
    pub release_authority_blake3: Option<String>,
    /// Time at which the hold-release authority was observed.
    pub release_authority_observed_at: Option<i64>,
    /// Exclusive expiry of the hold-release authority.
    pub release_authority_valid_until: Option<i64>,
    /// Sensitivity class label.
    pub sensitivity: &'static str,
    /// Core decision label.
    pub decision: &'static str,
    /// Denial label, when the core refused the request.
    pub denial: Option<&'static str>,
    /// Distinct lifecycle state label, when the plan reaches one.
    pub deletion_state: Option<&'static str>,
    /// Non-sensitive audit record a purge leaves in place of the payload: the
    /// core's tombstone, present only with a complete purge, when
    /// `payload_deleted` is true.
    pub tombstone: Option<Tombstone>,
    /// Terminal observed status.
    pub status: Status,
    /// Ordered planned and observed effects.
    pub effects: Vec<Effect>,
    /// Subjects with no observed successful outcome.
    pub unobserved: Vec<String>,
    /// Items the plan left unresolved, with no successful claim.
    pub unresolved: Vec<String>,
    /// Whether every enumerated location reported an observed success.
    pub deletion_complete: bool,
    /// Whether repository payload deletion was planned and observed.
    pub payload_deleted: bool,
    /// Whether only non-authoritative copies were removed.
    pub cache_evicted: bool,
    /// Whether routing was fenced for at least one subject.
    pub route_fenced: bool,
    /// Whether a subject was observed disabled after its fence.
    pub adapter_disabled: bool,
    /// Always false: no retention action proves weight-level forgetting.
    pub unlearning_claimed: bool,
    /// Always false: this receipt makes no legal-compliance claim.
    pub legal_compliance_claimed: bool,
    /// Always false: deletion observations do not prove payload truth.
    pub truth_verified: bool,
    /// Explicit limits on this receipt.
    pub non_claims: Vec<&'static str>,
    /// BLAKE3 of this receipt with this field empty.
    pub receipt_blake3: String,
}

/// Facts assembled by the flow for one receipt.
pub(super) struct Facts<'a> {
    pub request: &'a super::flow::Request,
    pub decision: &'static str,
    pub denial: Option<&'static str>,
    pub deletion_state: Option<&'static str>,
    pub tombstone: Option<neural_stream_memory_ir_core::retention::Tombstone>,
    pub status: Status,
    pub effects: Vec<Effect>,
    pub unobserved: Vec<String>,
    pub unresolved: Vec<String>,
    pub is_deletion_complete: bool,
    pub is_payload_deleted: bool,
    pub is_cache_evicted: bool,
    pub is_route_fenced: bool,
    pub is_adapter_disabled: bool,
    pub released_holds: Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

/// Build one BLAKE3-bound receipt from observed facts only.
pub(super) fn build(facts: Facts<'_>) -> Result<Receipt, super::Failure> {
    let core = &facts.request.facts;
    let authority = core.authority;
    let release_authority = core.release.map(|release| release.authority);
    let mut receipt = Receipt {
        schema: "neural-stream.memory-retention-receipt.v1",
        request_blake3: identity_hex(facts.request.request_identity),
        idempotency_blake3: identity_hex(facts.request.idempotency_identity),
        adapter_identity: facts.request.adapter_identity.clone(),
        artifact_id: core.artifact_id.as_str().to_string(),
        artifact_kind: super::labels::kind_label(&core.kind),
        artifact_blake3: identity_hex(core.content_identity),
        policy_blake3: identity_hex(core.policy.policy_identity),
        authority_blake3: authority.map(|value| identity_hex(value.decision_identity)),
        authority_observed_at: authority.map(|value| value.observed_at),
        authority_valid_until: authority.map(|value| value.valid_until),
        purpose: core.purpose.as_ref().map(|value| value.label.clone()),
        schedule_expires_at: core.schedule.expires_at,
        current_time: core.current_time,
        hold_blake3: sorted_hex(core.holds.iter().map(|hold| hold.hold_identity)),
        released_hold_blake3: sorted_hex(facts.released_holds.iter().copied()),
        release_hold_blake3: core
            .release
            .map(|release| identity_hex(release.hold_identity)),
        release_authority_blake3: release_authority
            .map(|value| identity_hex(value.decision_identity)),
        release_authority_observed_at: release_authority.map(|value| value.observed_at),
        release_authority_valid_until: release_authority.map(|value| value.valid_until),
        sensitivity: super::labels::sensitivity_label(core.sensitivity),
        decision: facts.decision,
        denial: facts.denial,
        deletion_state: facts.deletion_state,
        tombstone: facts.tombstone.as_ref().map(tombstone_record),
        status: facts.status,
        effects: facts.effects,
        unobserved: facts.unobserved,
        unresolved: facts.unresolved,
        deletion_complete: facts.is_deletion_complete,
        payload_deleted: facts.is_payload_deleted,
        cache_evicted: facts.is_cache_evicted,
        route_fenced: facts.is_route_fenced,
        adapter_disabled: facts.is_adapter_disabled,
        unlearning_claimed: false,
        legal_compliance_claimed: false,
        truth_verified: false,
        non_claims: vec![
            "deletion observations do not establish legal compliance or lawful basis",
            "disabling or rebuilding a derivative is not exact unlearning",
            "an unobserved or failed location is not a successful deletion",
            "this receipt grants no signing execution publication or promotion authority",
        ],
        receipt_blake3: String::new(),
    };
    let bytes = serde_json::to_vec(&receipt).map_err(|_error| super::Failure::Fixture)?;
    receipt.receipt_blake3 = blake3::hash(&bytes).to_hex().to_string();
    debug_assert!(!receipt.receipt_blake3.is_empty());
    debug_assert!(!receipt.unlearning_claimed);
    Ok(receipt)
}

/// Return the receipt record of one core tombstone.
fn tombstone_record(tombstone: &neural_stream_memory_ir_core::retention::Tombstone) -> Tombstone {
    Tombstone {
        artifact_id: tombstone.artifact_id.as_str().to_string(),
        content_blake3: identity_hex(tombstone.content_identity),
        policy_blake3: identity_hex(tombstone.policy_identity),
        authority_blake3: tombstone.authority_decision.map(identity_hex),
        lineage_blake3: tombstone.lineage_identity.map(identity_hex),
    }
}

/// Return the hexadecimal text of identities in ascending identity order.
///
/// Lowercase hexadecimal text of a fixed-length digest sorts as its bytes do.
fn sorted_hex(
    identities: impl Iterator<Item = neural_stream_memory_ir_contracts_core::ContentIdentity>,
) -> Vec<String> {
    let mut texts: Vec<String> = identities.map(identity_hex).collect();
    texts.sort_unstable();
    texts
}

/// Return the lowercase hexadecimal text of one content identity.
pub(super) fn identity_hex(
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> String {
    blake3::Hash::from_bytes(identity.digest_bytes())
        .to_hex()
        .to_string()
}

#[cfg(test)]
mod tests {
    /// Build the receipt of the standard request with the given active and released holds.
    fn receipt(
        held: [u8; 2],
        released: [u8; 2],
    ) -> Result<super::Receipt, crate::retention::Failure> {
        let mut facts = crate::retention::test_support::facts();
        facts.holds = held
            .into_iter()
            .map(|byte| neural_stream_memory_ir_core::retention::Hold {
                hold_identity: crate::retention::test_support::identity(byte),
                basis: String::from("open-incident-review"),
            })
            .collect();
        let request = crate::retention::test_support::request(facts);
        super::build(super::Facts {
            request: &request,
            decision: "retain",
            denial: None,
            deletion_state: None,
            tombstone: None,
            status: super::Status::Retained,
            effects: Vec::new(),
            unobserved: Vec::new(),
            unresolved: Vec::new(),
            is_deletion_complete: false,
            is_payload_deleted: false,
            is_cache_evicted: false,
            is_route_fenced: false,
            is_adapter_disabled: false,
            released_holds: released
                .into_iter()
                .map(crate::retention::test_support::identity)
                .collect(),
        })
    }

    #[test]
    // Pin that a receipt lists its active and its released holds in ascending identity order,
    // so the same holds given in another order give the same receipt.
    fn hold_lists_are_in_identity_order() -> Result<(), crate::retention::Failure> {
        let hex = |byte| super::identity_hex(crate::retention::test_support::identity(byte));
        let ordered = receipt([0x61, 0x62], [0x63, 0x64])?;
        assert_eq!(ordered.hold_blake3, [hex(0x61), hex(0x62)]);
        assert_eq!(ordered.released_hold_blake3, [hex(0x63), hex(0x64)]);
        assert_eq!(receipt([0x62, 0x61], [0x63, 0x64])?, ordered);
        assert_eq!(receipt([0x61, 0x62], [0x64, 0x63])?, ordered);
        Ok(())
    }

    /// Run request facts through the retention flow and return the new receipt.
    fn observe(
        facts: neural_stream_memory_ir_core::retention::Request,
    ) -> Result<super::Receipt, crate::retention::Failure> {
        let mut host = crate::retention::test_support::Host::default();
        let outcome =
            crate::retention::execute(&mut host, crate::retention::test_support::request(facts))?;
        let crate::retention::Outcome::Observed(receipt) = outcome else {
            return Err(crate::retention::Failure::Fixture);
        };
        Ok(*receipt)
    }

    /// Name a receipt's hold-release authority binding.
    fn release_authority(receipt: &super::Receipt) -> (Option<&str>, Option<i64>, Option<i64>) {
        (
            receipt.release_authority_blake3.as_deref(),
            receipt.release_authority_observed_at,
            receipt.release_authority_valid_until,
        )
    }

    #[test]
    // Pin that a receipt binds the authority supplied for a hold release, apart from the purge
    // authority, whether it released the hold or was refused, and binds none without a release.
    fn receipt_binds_the_hold_release_authority() -> Result<(), crate::retention::Failure> {
        let hex = |byte| super::identity_hex(crate::retention::test_support::identity(byte));
        let (hold, mut release) = super::super::fixture::test_support::releasable_hold();
        release.authority.decision_identity = crate::retention::test_support::identity(0x99);
        release.authority.observed_at = 2_500;
        release.authority.valid_until = 8_000;
        let mut facts = crate::retention::test_support::facts();
        facts.policy.withdraw_on_expiry = true;

        let unreleased = observe(facts.clone())?;
        assert_eq!(unreleased.status, super::Status::Withdrawn);
        assert_eq!(release_authority(&unreleased), (None, None, None));

        facts.holds = vec![hold];
        facts.release = Some(release);
        let released = observe(facts.clone())?;
        assert_eq!(released.status, super::Status::Withdrawn);
        assert_eq!(released.released_hold_blake3, [hex(0x61)]);
        assert_eq!(
            release_authority(&released),
            (Some(hex(0x99).as_str()), Some(2_500), Some(8_000))
        );
        assert_eq!(
            (
                released.authority_blake3.as_deref(),
                released.authority_observed_at,
                released.authority_valid_until
            ),
            (Some(hex(0x51).as_str()), Some(2_000), Some(9_000))
        );

        release.authority.can_release_hold = false;
        facts.release = Some(release);
        let refused = observe(facts)?;
        assert_eq!(
            (refused.status, refused.denial),
            (super::Status::Refused, Some("authority-denied"))
        );
        assert_eq!(
            release_authority(&refused),
            (Some(hex(0x99).as_str()), Some(2_500), Some(8_000))
        );
        Ok(())
    }

    #[test]
    // Pin that a receipt names the hold a requested release targets, granted or refused, so a
    // refused release says which hold it left in place: a hold that is not active, either of two
    // active holds, and a granted release are each named, and no release names none.
    fn receipt_names_the_hold_a_release_targets() -> Result<(), crate::retention::Failure> {
        let hex = |byte| super::identity_hex(crate::retention::test_support::identity(byte));
        let (hold, release) = super::super::fixture::test_support::releasable_hold();
        let second = neural_stream_memory_ir_core::retention::Hold {
            hold_identity: crate::retention::test_support::identity(0x62),
            basis: String::from("second-review"),
        };
        let unreleased = observe(crate::retention::test_support::facts())?;
        assert_eq!(unreleased.release_hold_blake3, None);

        let mut facts = crate::retention::test_support::facts();
        facts.holds = vec![hold.clone()];
        let mut unknown = release;
        unknown.hold_identity = crate::retention::test_support::identity(0x62);
        facts.release = Some(unknown);
        let refused = observe(facts)?;
        assert_eq!(
            (refused.status, refused.denial, refused.release_hold_blake3),
            (
                super::Status::Refused,
                Some("unknown-hold"),
                Some(hex(0x62))
            )
        );

        for target in [0x61, 0x62] {
            let mut facts = crate::retention::test_support::facts();
            facts.holds = vec![hold.clone(), second.clone()];
            let mut denied = release;
            denied.hold_identity = crate::retention::test_support::identity(target);
            denied.authority.can_release_hold = false;
            facts.release = Some(denied);
            let receipt = observe(facts)?;
            assert_eq!(
                (receipt.denial, receipt.release_hold_blake3),
                (Some("authority-denied"), Some(hex(target)))
            );
        }

        let mut facts = crate::retention::test_support::facts();
        facts.holds = vec![hold];
        facts.release = Some(release);
        let granted = observe(facts)?;
        assert_eq!(
            (
                granted.status,
                granted.released_hold_blake3,
                granted.release_hold_blake3
            ),
            (
                super::Status::PayloadPurged,
                vec![hex(0x61)],
                Some(hex(0x61))
            )
        );
        Ok(())
    }
}
