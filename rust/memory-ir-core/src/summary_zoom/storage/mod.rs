//! Pure placement decision for benchmark and governed summary bytes.
//!
//! A public sensitivity label is not a rights grant, and synthetic origin is
//! not an exemption from current retention or future physical removal.

/// Reviewed origin and redistribution rights of an individual byte stream.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Rights {
    /// Explicitly reviewed synthetic material.
    Synthetic,
    /// Explicitly reviewed rights-cleared material.
    Cleared,
    /// Missing or unresolved provenance or redistribution rights.
    Unknown,
}

/// Independently observed current or epoch-recorded retention decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Retention {
    /// This exact byte stream may still be used for the proposed purpose.
    Allowed,
    /// A prior byte stream is no longer eligible for derivation or exposure.
    Redacted,
    /// Active use has been withdrawn.
    Withdrawn,
    /// The payload was physically removed.
    Purged,
    /// No authoritative observation is available.
    Unknown,
}

/// Effective sensitivity, including restrictions inherited from descendants.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Sensitivity {
    /// Explicitly non-restricted content.
    Public,
    /// Content limited to an internal audience.
    Internal,
    /// Restricted or detected secret content.
    Restricted,
}

/// Publication status of an independently observed source or derivative.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    /// Current immutable raw source.
    SourceCurrent,
    /// Admitted candidate or its currently eligible derived byte copy.
    DerivedCurrent,
    /// A replaced, withdrawn, or retracted source or derivative.
    Disabled,
    /// No authoritative status observation.
    Unknown,
}

/// Independent reviewed facts for a source, summary, input or cached copy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Item {
    /// Exact expected content identity, independently rehashed by the shell.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reviewed rights and use decision for these exact bytes.
    pub review_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Rights of this actual byte stream, not merely of its source.
    pub rights: Rights,
    /// Current source or derivative status.
    pub status: Status,
    /// Its effective sensitivity, including inherited restrictions.
    pub sensitivity: Sensitivity,
    /// Whether these bytes may become subject to physical purge.
    pub is_purge_eligible: bool,
    /// Whether the authorized reviewer approved this exact use.
    pub is_use_reviewed: bool,
    /// Epoch-recorded retention decision.
    pub recorded: Retention,
    /// Fresh current retention decision.
    pub current: Retention,
}

/// Explicit operation authority; both tracks need a current reviewed grant.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Authority {
    /// Actual current authority decision, not a request-provided content tag.
    pub decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reviewed storage policy identity.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Explicit observation time.
    pub observed_at: i64,
    /// Exclusive validity end.
    pub valid_until: i64,
    /// Time at the effect boundary supplied by the shell.
    pub current_time: i64,
    /// Current authorization is observed and unexpired.
    pub is_current: bool,
    /// The reviewed policy permits use of these bytes in the governed store.
    pub can_store: bool,
    /// The reviewed policy separately permits Git fixture export.
    pub can_export: bool,
    /// Restricted identity and location inventory may be written to audit.
    pub can_audit: bool,
}

/// Pure placement plan, never proof that any byte was written or removed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Decision {
    /// Every supplied byte stream is approved for a tracked fixture.
    TrackApproved,
    /// No stream may enter Git; use only an independently governed store.
    GovernedOnly,
    /// No byte effect is authorized.
    Denied,
}

/// Independently authenticated audit grant for one exact reviewed byte identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AuditGrant {
    /// Exact source or derivative byte identity covered by this grant.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reviewed rights/use record whose identity was separately observed.
    pub review_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Reviewed storage policy observed by the authorization adapter.
    pub policy_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current audit authority decision observed for this identity.
    pub decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

pub(super) fn current_authority(authority: Authority) -> bool {
    authority.is_current
        && authority.decision_identity.digest_bytes() != [0; 32]
        && authority.policy_identity.digest_bytes() != [0; 32]
        && authority.observed_at <= authority.current_time
        && authority.current_time < authority.valid_until
}

/// Permit identity and location **metadata** audit under fresh scoped grants.
///
/// Redaction, withdrawal and purge do not erase the inventory needed to
/// account for residual copies. This decision grants no payload read, new
/// storage, Git export, retention effect or complete-deletion assertion.
#[must_use]
pub fn audit_allowed(items: &[Item], grants: &[AuditGrant], authority: Authority) -> bool {
    if items.is_empty() || items.len() != grants.len() {
        return false;
    }
    if !current_authority(authority) || !authority.can_audit {
        return false;
    }
    items.iter().zip(grants).all(|(item, grant)| {
        item.content_identity.digest_bytes() != [0; 32]
            && item.review_identity.digest_bytes() != [0; 32]
            && item.content_identity == grant.content_identity
            && item.review_identity == grant.review_identity
            && authority.policy_identity == grant.policy_identity
            && authority.decision_identity == grant.decision_identity
    })
}

pub(super) fn reviewed_item(item: &Item, status: Status) -> bool {
    if !item.is_use_reviewed || item.status != status {
        return false;
    }
    if item.rights == Rights::Unknown {
        return false;
    }
    if item.recorded != Retention::Allowed || item.current != Retention::Allowed {
        return false;
    }
    item.content_identity.digest_bytes() != [0; 32]
        && item.review_identity.digest_bytes() != [0; 32]
}

struct SourcePlacement {
    is_governed: bool,
    sensitivity: Sensitivity,
    is_purge_eligible: bool,
}

fn source_placement<'a>(sources: impl IntoIterator<Item = &'a Item>) -> Option<SourcePlacement> {
    let mut has_source = false;
    let mut placement = SourcePlacement {
        is_governed: false,
        sensitivity: Sensitivity::Public,
        is_purge_eligible: false,
    };
    for item in sources {
        has_source = true;
        if !reviewed_item(item, Status::SourceCurrent) {
            return None;
        }
        placement.is_governed |= item.is_purge_eligible || item.sensitivity != Sensitivity::Public;
        placement.sensitivity = core::cmp::max(placement.sensitivity, item.sensitivity);
        placement.is_purge_eligible |= item.is_purge_eligible;
    }
    has_source.then_some(placement)
}

fn derived_placement<'a>(
    derived: impl IntoIterator<Item = &'a Item>,
    source: &SourcePlacement,
) -> Option<bool> {
    let mut has_derived = false;
    let mut is_governed = false;
    for item in derived {
        has_derived = true;
        if !reviewed_item(item, Status::DerivedCurrent) {
            return None;
        }
        if item.sensitivity < source.sensitivity {
            return None;
        }
        if source.is_purge_eligible && !item.is_purge_eligible {
            return None;
        }
        is_governed |= item.is_purge_eligible || item.sensitivity != Sensitivity::Public;
    }
    has_derived.then_some(is_governed)
}

/// Decide placement for every source and every derived byte-bearing item.
///
/// Callers must supply the summary payload, canonical input-bearing manifest,
/// model input if separately stored, and every cached projection as `derived`.
/// The core never infers a rights grant or non-purge status from another item.
#[must_use]
pub fn decide<'a>(
    sources: impl IntoIterator<Item = &'a Item>,
    derived: impl IntoIterator<Item = &'a Item>,
    authority: Authority,
) -> Decision {
    if !current_authority(authority) || !authority.can_store || !authority.can_audit {
        return Decision::Denied;
    }
    let Some(source) = source_placement(sources) else {
        return Decision::Denied;
    };
    let Some(is_derived_governed) = derived_placement(derived, &source) else {
        return Decision::Denied;
    };
    if source.is_governed || is_derived_governed || !authority.can_export {
        Decision::GovernedOnly
    } else {
        Decision::TrackApproved
    }
}
