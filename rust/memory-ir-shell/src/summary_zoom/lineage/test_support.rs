//! Shared fixture values for shell lineage unit tests.

/// Stable nonzero identity used only by local tests.
pub(crate) const fn identity(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

/// Stable epoch used only by local tests.
pub(crate) const fn epoch(byte: u8) -> neural_stream_memory_ir_store_core::store::EpochIdentity {
    neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity(byte))
}

/// Parses a small fixture artifact identity.
pub(crate) fn artifact(value: &str) -> neural_stream_memory_ir_contracts_core::ArtifactId {
    neural_stream_memory_ir_contracts_core::ArtifactId::parse(value)
        .unwrap_or_else(|_| panic!("invalid fixture artifact: {value}"))
}

/// Creates a well-shaped query record with explicit chronology.
pub(crate) fn record(
    name: &str,
    content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    chronology: i64,
) -> neural_stream_memory_ir_query_core::query::Record {
    neural_stream_memory_ir_query_core::query::Record {
        artifact_id: artifact(name),
        content_identity: content,
        family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
        scope: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
            "test",
            "task:lineage",
        )
        .unwrap_or_else(|_| panic!("valid fixture scope")),
        valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
            from: Some(chronology),
            until: Some(chronology + 10),
        },
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
        sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
        available_fields: vec![neural_stream_memory_ir_query_core::query::Field::Identity],
    }
}

/// Builds a valid fixed query plan for lineage unit tests.
pub(crate) fn plan() -> neural_stream_memory_ir_query_core::query::Plan {
    let scope = neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
        "test",
        "task:lineage",
    )
    .unwrap_or_else(|_| panic!("valid fixture scope"));
    neural_stream_memory_ir_query_core::query::Plan {
        repository_identity: identity(1),
        epoch: epoch(2),
        principal_identity: identity(3),
        authority_decision_identity: identity(4),
        filters: neural_stream_memory_ir_query_core::query::Filters {
            identity: identity(5),
            families: vec![
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
            ],
            scope,
            valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
                from: Some(0),
                until: Some(100),
            },
            statuses: vec![neural_stream_memory_ir_contracts_core::ArtifactStatus::Active],
            sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
            fields: vec![neural_stream_memory_ir_query_core::query::Field::Identity],
        },
        bounds: neural_stream_memory_ir_query_core::query::Bounds {
            page_items: 64,
            total_items: 64,
        },
        policy_identity: identity(6),
        ordering_identity: identity(7),
        continuation: None,
        max_scan_items: 64,
    }
}

/// Builds an authorized fixed query request for lineage unit tests.
pub(crate) fn request() -> neural_stream_memory_ir_query_core::query::Request {
    let scope = neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
        "test",
        "task:lineage",
    )
    .unwrap_or_else(|_| panic!("valid fixture scope"));
    neural_stream_memory_ir_query_core::query::Request {
        repository_identity: identity(1),
        epoch: epoch(2),
        principal_identity: identity(3),
        authority: neural_stream_memory_ir_query_core::query::AuthorityFacts {
            decision_identity: identity(4),
            principal_identity: identity(3),
            can_read: true,
            allowed_scopes: vec![scope.clone()],
            sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
            allowed_fields: vec![neural_stream_memory_ir_query_core::query::Field::Identity],
            observed_at: 1,
            valid_until: 100,
        },
        filters: neural_stream_memory_ir_query_core::query::Filters {
            identity: identity(5),
            families: vec![
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
            ],
            scope,
            valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
                from: Some(0),
                until: Some(100),
            },
            statuses: vec![neural_stream_memory_ir_contracts_core::ArtifactStatus::Active],
            sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
            fields: vec![neural_stream_memory_ir_query_core::query::Field::Identity],
        },
        bounds: neural_stream_memory_ir_query_core::query::Bounds {
            page_items: 64,
            total_items: 64,
        },
        policy_identity: identity(6),
        continuation: None,
        current_time: Some(10),
    }
}

/// Returns a small reviewed query policy for lineage unit tests.
pub(crate) const fn policy() -> neural_stream_memory_ir_query_core::query::Policy {
    neural_stream_memory_ir_query_core::query::Policy {
        identity: identity(6),
        ordering_identity: identity(7),
        max_families: 1,
        max_statuses: 1,
        max_fields: 1,
        max_authority_scopes: 1,
        max_page_items: 64,
        max_total_items: 64,
        max_scan_items: 64,
    }
}

/// Builds a page bound to the fixed test plan.
pub(crate) fn page(
    records: Vec<neural_stream_memory_ir_query_core::query::Record>,
    exclusions: Vec<neural_stream_memory_ir_query_core::query::Exclusion>,
    complete: bool,
    truncated: bool,
) -> neural_stream_memory_ir_query_core::query::Page {
    neural_stream_memory_ir_query_core::query::Page {
        binding: neural_stream_memory_ir_query_core::query::Binding::from_plan(&plan()),
        eligible_items: u32::try_from(records.len()).unwrap_or(u32::MAX),
        records,
        exclusions,
        truncated,
        complete,
        continuation: None,
    }
}

/// Builds a candidate carrying exactly the supplied raw leaves.
pub(crate) fn candidate(
    leaves: Vec<neural_stream_memory_ir_core::summary_zoom::RawLeaf>,
) -> neural_stream_memory_ir_core::summary_zoom::Candidate {
    let from = leaves
        .iter()
        .map(|leaf| leaf.chronology)
        .min()
        .unwrap_or(10);
    let until = leaves
        .iter()
        .map(|leaf| leaf.chronology)
        .max()
        .unwrap_or(20);
    neural_stream_memory_ir_core::summary_zoom::Candidate {
        epoch: epoch(2),
        content: identity(30),
        manifest: identity(31),
        children: leaves.iter().map(|leaf| leaf.child).collect(),
        leaves,
        from,
        until,
        compiler_version: identity(32),
        compiler_config: identity(33),
        policy: identity(34),
        authority: identity(35),
        tests: vec![identity(36)],
        known_loss: "some information is omitted".to_string(),
        uncertainty: "source truth is not asserted".to_string(),
        generation: None,
    }
}

/// Coarse error classes available to test exact shell decisions without making
/// production error enums comparable.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum ErrorKind {
    /// Source or graph is unavailable.
    Unavailable,
    /// A source, candidate, or receipt binding differs.
    Binding,
    /// Bytes do not match the source observation.
    Content,
    /// A core lineage rejection occurred.
    Lineage,
    /// A query failed.
    Query,
    /// Admission failed.
    Admission,
    /// Canonical encoding failed.
    Canonical,
    /// Payload projection failed.
    Payload,
}

/// Converts the closed model error set into an equality-testable class.
pub(crate) fn error_kind(error: super::model::Error) -> ErrorKind {
    match error {
        super::model::Error::Unavailable => ErrorKind::Unavailable,
        super::model::Error::Binding => ErrorKind::Binding,
        super::model::Error::Content => ErrorKind::Content,
        super::model::Error::Lineage(_) => ErrorKind::Lineage,
        super::model::Error::Query(_) => ErrorKind::Query,
        super::model::Error::Admission(_) => ErrorKind::Admission,
        super::model::Error::Canonical(_) => ErrorKind::Canonical,
        super::model::Error::Payload(_) => ErrorKind::Payload,
    }
}

/// Asserts that a path fails with the exact shell error class.
pub(crate) fn assert_error<T>(result: Result<T, super::model::Error>, expected: ErrorKind) {
    assert_eq!(result.err().map(error_kind), Some(expected));
}
