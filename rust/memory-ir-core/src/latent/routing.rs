/// One requested read of a store, with the current deployment facts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RouteRequest {
    /// Unique request identity, obtained outside the core.
    pub request: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact store manifest requested for reading.
    pub store: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current reader, components, policy, and source snapshot. A missing
    /// observation is unsafe, not healthy.
    pub current: super::StoreContext,
}

/// Observed lifecycle facts, authenticated and decoded by an external adapter.
/// These values are not evidence when supplied by a model or from a plan.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RouteEvidence {
    /// Store the observation covers.
    pub store: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Observed lifecycle label, not the manifest's structural validity.
    pub status: super::StoreStatus,
    /// Exact evaluation report the observation names.
    pub evaluation: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether that report passed; its identity alone does not imply success.
    pub passed: bool,
}

/// Authenticated current authority for one read.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RouteAuthority {
    /// Exact request covered by this decision.
    pub request: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact store covered by this decision.
    pub store: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// External decision identity, not a model-generated assertion.
    pub decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current permission to build this store's rows for this request and
    /// give them to its reader.
    pub read_allowed: bool,
    /// Earliest validity time.
    pub observed_at: i64,
    /// Current shell-observed time.
    pub current_time: i64,
    /// Exclusive expiry, checked again at the effect boundary.
    pub valid_until: i64,
}

/// A read-only permit: build this store's rows for the request and give them
/// to its frozen reader. It grants no memory, tool, training, or promotion
/// authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReadPermit {
    store: neural_stream_memory_ir_contracts_core::ContentIdentity,
    reader: crate::patch::ModelIdentity,
    shape: super::RowShape,
    decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    not_before: i64,
    valid_until: i64,
}

impl ReadPermit {
    /// The only store whose rows this permit covers.
    #[must_use]
    pub const fn store(self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.store
    }

    /// The frozen reader the store's manifest binds, the only model that may
    /// read the rows.
    #[must_use]
    pub const fn reader(self) -> crate::patch::ModelIdentity {
        self.reader
    }

    /// The rows per query and their width, from the store's manifest.
    #[must_use]
    pub const fn shape(self) -> super::RowShape {
        self.shape
    }

    /// External authority decision to recheck before the read.
    #[must_use]
    pub const fn decision(self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.decision
    }

    /// Earliest valid read time.
    #[must_use]
    pub const fn not_before(self) -> i64 {
        self.not_before
    }

    /// Exclusive expiry. A returned permit does not freeze time or authority.
    #[must_use]
    pub const fn valid_until(self) -> i64 {
        self.valid_until
    }
}

/// Deterministic reason why a store's rows are not read for a request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RouteDenial {
    /// The request identity is absent, or the request names another store,
    /// including the absent one.
    InvalidRequest,
    /// The authority covers another request or store, or the evidence another
    /// store.
    ObservationMismatch,
    /// Current authority is absent, denies the read, or is outside its
    /// validity window.
    AuthorityDenied,
    /// The current reader, encoder, retriever, policy, or admitted sources
    /// differ from the store's bindings, or the current facts are malformed.
    Stale,
    /// The store is not promoted, or its bound evaluation did not pass.
    NotRoutable,
}

/// A plan only. The shell must observe any read separately.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RouteDecision {
    /// Build the store's rows for its frozen reader under this permit.
    Read(ReadPermit),
    /// Omit the store's rows. The explicit memory of its admitted sources,
    /// admitted on its own, stays the answer path.
    Denied(RouteDenial),
}

/// Decide one read of a store from complete current observations, never from
/// a successful load of its rows.
///
/// The store is read only when, in this order: the request names this store
/// with a present request identity (else [`RouteDenial::InvalidRequest`]);
/// the authority covers this request and store, and the evidence this store
/// ([`RouteDenial::ObservationMismatch`]); the authority is present, allows
/// the read, and is valid now, its expiry exclusive
/// ([`RouteDenial::AuthorityDenied`]); the current reader, encoder,
/// retriever, policy, and admitted sources are exactly the bound ones, with
/// [`super::plan_store_remediation`] reporting no change
/// ([`RouteDenial::Stale`]); and the store is observed promoted with its bound
/// evaluation report passed ([`RouteDenial::NotRoutable`]). The permit names
/// the store, its frozen reader, and its row shape, valid from the current
/// time until the authority expires. A denial issues no permit.
// r[impl parametric_memory.routing]
// r[impl parametric_memory.fallback]
pub fn decide_store_route(
    store: &super::LatentStore,
    request: &RouteRequest,
    evidence: RouteEvidence,
    authority: RouteAuthority,
) -> RouteDecision {
    match admit_read(store, request, evidence, authority) {
        Ok(permit) => RouteDecision::Read(permit),
        Err(denial) => RouteDecision::Denied(denial),
    }
}

fn admit_read(
    store: &super::LatentStore,
    request: &RouteRequest,
    evidence: RouteEvidence,
    authority: RouteAuthority,
) -> Result<ReadPermit, RouteDenial> {
    let bindings = store.bindings();
    // Admission refused an absent store identity, so an absent requested
    // store never matches.
    if request.request.digest_bytes() == [0; 32] || request.store != bindings.identity {
        return Err(RouteDenial::InvalidRequest);
    }
    if authority.request != request.request
        || authority.store != request.store
        || evidence.store != request.store
    {
        return Err(RouteDenial::ObservationMismatch);
    }
    if authority.decision.digest_bytes() == [0; 32]
        || !authority.read_allowed
        || authority.observed_at > authority.current_time
        || authority.current_time >= authority.valid_until
    {
        return Err(RouteDenial::AuthorityDenied);
    }
    let remediation = super::plan_store_remediation(store, &request.current);
    if remediation != Ok(super::StoreRemediation::Unchanged) {
        return Err(RouteDenial::Stale);
    }
    if evidence.status != super::StoreStatus::Promoted
        || evidence.evaluation != bindings.evaluation_report
        || !evidence.passed
    {
        return Err(RouteDenial::NotRoutable);
    }
    debug_assert_eq!(authority.store, bindings.identity);
    debug_assert_eq!(evidence.store, bindings.identity);
    debug_assert!(authority.observed_at <= authority.current_time);
    debug_assert!(authority.current_time < authority.valid_until);
    Ok(ReadPermit {
        store: bindings.identity,
        reader: bindings.reader,
        shape: bindings.shape,
        decision: authority.decision,
        not_before: authority.current_time,
        valid_until: authority.valid_until,
    })
}
