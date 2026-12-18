/// Selected query source after bounded conformance.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SelectedSource {
    /// Authoritative repository scan.
    Authoritative,
    /// Conformant index page.
    Index,
    /// Conformant snapshot cache page.
    Cache,
}

/// BLAKE3-bound query receipt containing observed facts only.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Receipt {
    /// Receipt schema.
    pub schema: &'static str,
    /// Repository identity.
    pub repository_blake3: String,
    /// Immutable epoch identity.
    pub epoch_blake3: String,
    /// Reviewed policy identity.
    pub policy_blake3: String,
    /// Authenticated principal identity.
    pub principal_blake3: String,
    /// Current authority decision identity.
    pub authority_decision_blake3: String,
    /// Complete filter identity.
    pub filters_blake3: String,
    /// Stable ordering identity.
    pub ordering_blake3: String,
    /// Requested page bound.
    pub page_items: u16,
    /// Requested total bound.
    pub total_items: u32,
    /// Caller-verified identity of the continuation the request resumed.
    /// Omitted from the serialized receipt when it resumed none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub continuation_blake3: Option<String>,
    /// Content identity at the resumed page boundary. Omitted from the
    /// serialized receipt when the request resumed no continuation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boundary_content_blake3: Option<String>,
    /// Artifact identity at the resumed page boundary. Omitted from the
    /// serialized receipt when the request resumed no continuation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boundary_artifact_id: Option<String>,
    /// Authoritative adapter identity.
    pub authoritative_adapter_blake3: String,
    /// Accelerator adapter identity, when an accelerator observation named
    /// one; never the all-zero digest, which means absent.
    pub accelerator_adapter_blake3: Option<String>,
    /// Selected authoritative, index, or cache source.
    pub selected_source: SelectedSource,
    /// Accelerator fallback reason, when denied or missing.
    pub fallback: Option<&'static str>,
    /// Result-set identity: the record count and each record, then the
    /// exclusion count and each exclusion, in page order, then the eligible
    /// count and the truncated and complete flags.
    pub results_blake3: String,
    /// Number of returned records.
    pub result_items: u32,
    /// Number of explicitly excluded records.
    pub exclusion_items: u32,
    /// Whether a declared bound truncated candidates.
    pub truncated: bool,
    /// Whether the selected page is complete within all declared bounds.
    pub complete: bool,
    /// Whether a continuation draft was emitted.
    pub has_continuation: bool,
    /// Always false: filtering and ordering do not prove semantic relevance.
    pub relevance_verified: bool,
    /// Explicit receipt limits.
    pub non_claims: Vec<&'static str>,
    /// BLAKE3 of this receipt with this field empty.
    pub receipt_blake3: String,
}

pub(super) struct ProjectionInput<'a> {
    pub plan: &'a neural_stream_memory_ir_query_core::query::Plan,
    pub page: &'a neural_stream_memory_ir_query_core::query::Page,
    pub authoritative: &'a super::ports::ScanObservation,
    pub accelerated: Option<&'a super::ports::ScanObservation>,
    pub decision: Option<neural_stream_memory_ir_query_core::query::Decision>,
    pub accelerator_requested: bool,
}

pub(super) fn project(
    input: ProjectionInput<'_>,
) -> Result<Receipt, super::issue::OperationFailure> {
    let result_items = u32::try_from(input.page.records.len())
        .map_err(|_| super::issue::OperationFailure::Receipt)?;
    let exclusion_items = u32::try_from(input.page.exclusions.len())
        .map_err(|_| super::issue::OperationFailure::Receipt)?;
    let (selected_source, fallback) = selection(input.decision, input.accelerator_requested);
    let mut receipt = Receipt {
        schema: "neural-stream.memory-repository-query-receipt.v1",
        repository_blake3: identity_hex(input.plan.repository_identity),
        epoch_blake3: identity_hex(input.plan.epoch.content_identity()),
        policy_blake3: identity_hex(input.plan.policy_identity),
        principal_blake3: identity_hex(input.plan.principal_identity),
        authority_decision_blake3: identity_hex(input.plan.authority_decision_identity),
        filters_blake3: identity_hex(input.plan.filters.identity),
        ordering_blake3: identity_hex(input.plan.ordering_identity),
        page_items: input.plan.bounds.page_items,
        total_items: input.plan.bounds.total_items,
        continuation_blake3: input
            .plan
            .continuation
            .as_ref()
            .map(|continuation| identity_hex(continuation.identity)),
        boundary_content_blake3: input
            .plan
            .continuation
            .as_ref()
            .map(|continuation| identity_hex(continuation.last_content_identity)),
        boundary_artifact_id: input
            .plan
            .continuation
            .as_ref()
            .map(|continuation| continuation.last_artifact_id.as_str().to_string()),
        authoritative_adapter_blake3: identity_hex(input.authoritative.adapter_identity),
        accelerator_adapter_blake3: input
            .accelerated
            .map(|value| value.adapter_identity)
            .filter(|identity| !super::flow::is_zero(*identity))
            .map(identity_hex),
        selected_source,
        fallback,
        results_blake3: page_identity(input.page)?,
        result_items,
        exclusion_items,
        truncated: input.page.truncated,
        complete: input.page.complete,
        has_continuation: input.page.continuation.is_some(),
        relevance_verified: false,
        non_claims: vec![
            "bounded query conformance does not prove semantic relevance",
            "an index or cache hit does not admit an artifact or authorize use",
            "complete means complete only within the exact query and bounds",
            "the receipt grants no signing publication execution or promotion authority",
        ],
        receipt_blake3: String::new(),
    };
    let bytes =
        serde_json::to_vec(&receipt).map_err(|_| super::issue::OperationFailure::Receipt)?;
    receipt.receipt_blake3 = blake3::hash(&bytes).to_hex().to_string();
    debug_assert!(!receipt.receipt_blake3.is_empty());
    debug_assert!(!receipt.relevance_verified);
    Ok(receipt)
}

pub(super) const fn selection(
    decision: Option<neural_stream_memory_ir_query_core::query::Decision>,
    is_accelerator_requested: bool,
) -> (SelectedSource, Option<&'static str>) {
    if !is_accelerator_requested {
        return (SelectedSource::Authoritative, None);
    }
    accelerated_selection(decision)
}

pub(super) const fn accelerated_selection(
    decision: Option<neural_stream_memory_ir_query_core::query::Decision>,
) -> (SelectedSource, Option<&'static str>) {
    match decision {
        Some(neural_stream_memory_ir_query_core::query::Decision::UseCandidate(
            neural_stream_memory_ir_query_core::query::Kind::Index,
        )) => (SelectedSource::Index, None),
        Some(neural_stream_memory_ir_query_core::query::Decision::UseCandidate(
            neural_stream_memory_ir_query_core::query::Kind::Cache,
        )) => (SelectedSource::Cache, None),
        Some(neural_stream_memory_ir_query_core::query::Decision::UseAuthoritative(
            neural_stream_memory_ir_query_core::query::Fallback::BindingMismatch,
        )) => (SelectedSource::Authoritative, Some("binding-mismatch")),
        Some(neural_stream_memory_ir_query_core::query::Decision::UseAuthoritative(
            neural_stream_memory_ir_query_core::query::Fallback::ResultMismatch,
        )) => (SelectedSource::Authoritative, Some("result-mismatch")),
        None => (SelectedSource::Authoritative, Some("accelerator-missing")),
    }
}

pub(super) fn page_identity(
    page: &neural_stream_memory_ir_query_core::query::Page,
) -> Result<String, super::issue::OperationFailure> {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"neural-stream.query-page.v1");
    hash_count(&mut hasher, page.records.len())?;
    for record in &page.records {
        hasher.update(&record.content_identity.digest_bytes());
        hash_part(&mut hasher, record.artifact_id.as_str().as_bytes())?;
    }
    hash_count(&mut hasher, page.exclusions.len())?;
    for exclusion in &page.exclusions {
        hash_part(&mut hasher, exclusion.artifact_id.as_str().as_bytes())?;
        hash_part(&mut hasher, exclusion_label(exclusion.reason).as_bytes())?;
    }
    hasher.update(&page.eligible_items.to_le_bytes());
    hasher.update(&[u8::from(page.truncated), u8::from(page.complete)]);
    Ok(hasher.finalize().to_hex().to_string())
}

pub(super) const fn exclusion_label(
    reason: neural_stream_memory_ir_query_core::query::ExclusionReason,
) -> &'static str {
    match reason {
        neural_stream_memory_ir_query_core::query::ExclusionReason::Family => "family",
        neural_stream_memory_ir_query_core::query::ExclusionReason::Scope => "scope",
        neural_stream_memory_ir_query_core::query::ExclusionReason::Time => "time",
        neural_stream_memory_ir_query_core::query::ExclusionReason::Status => "status",
        neural_stream_memory_ir_query_core::query::ExclusionReason::Sensitivity => "sensitivity",
        neural_stream_memory_ir_query_core::query::ExclusionReason::FieldUnavailable => {
            "field-unavailable"
        }
        neural_stream_memory_ir_query_core::query::ExclusionReason::PriorBoundary => {
            "prior-boundary"
        }
    }
}

pub(super) fn identity_hex(
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> String {
    blake3::Hash::from_bytes(identity.digest_bytes())
        .to_hex()
        .to_string()
}

pub(super) fn hash_part(
    hasher: &mut blake3::Hasher,
    value: &[u8],
) -> Result<(), super::issue::OperationFailure> {
    hash_count(hasher, value.len())?;
    hasher.update(value);
    Ok(())
}

pub(super) fn hash_count(
    hasher: &mut blake3::Hasher,
    count: usize,
) -> Result<(), super::issue::OperationFailure> {
    let count_bytes = u64::try_from(count).map_err(|_| super::issue::OperationFailure::Receipt)?;
    hasher.update(&count_bytes.to_le_bytes());
    Ok(())
}

/// Receipt binding tests. Like `flow`'s, they run wherever this module compiles;
/// `memory-ir-case-service` includes it by `#[path]` and exercises them here.
#[cfg(test)]
mod binding_tests {
    use neural_stream_memory_ir_contracts_core::contracts::{ArtifactFamily, DomainText};
    use neural_stream_memory_ir_contracts_core::{
        ArtifactId, ArtifactStatus, ContentIdentity, Sensitivity, ValidTime,
    };
    use neural_stream_memory_ir_query_core::query::{
        Binding, ContinuationDraft, Decision, Exclusion, ExclusionReason, Fallback, Kind, Page,
        Record,
    };

    use super::{SelectedSource, accelerated_selection, exclusion_label, page_identity, selection};

    const fn identity(byte: u8) -> ContentIdentity {
        ContentIdentity::from_digest([byte; 32])
    }

    fn text(value: &str) -> DomainText {
        DomainText::parse("test", value).expect("domain text must validate")
    }

    fn epoch(byte: u8) -> neural_stream_memory_ir_store_core::store::EpochIdentity {
        neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity(byte))
    }

    fn binding() -> Binding {
        Binding {
            epoch: epoch(31),
            policy_identity: identity(40),
            filters_identity: identity(34),
            ordering_identity: identity(41),
            boundary_content_identity: None,
            boundary_artifact_id: None,
        }
    }

    fn record(name: &str, byte: u8) -> Record {
        Record {
            artifact_id: ArtifactId::parse(name).expect("artifact id must validate"),
            content_identity: identity(byte),
            family: ArtifactFamily::Episode,
            scope: text("task:t"),
            valid_time: ValidTime {
                from: Some(10),
                until: Some(900),
            },
            status: ArtifactStatus::Active,
            sensitivity: Sensitivity::Internal,
            available_fields: vec![],
        }
    }

    fn page() -> Page {
        Page {
            binding: binding(),
            records: vec![record("episode-a", 50), record("episode-b", 51)],
            exclusions: vec![Exclusion {
                artifact_id: ArtifactId::parse("episode-c").expect("artifact id must validate"),
                reason: ExclusionReason::Time,
            }],
            eligible_items: 2,
            truncated: false,
            complete: true,
            continuation: None,
        }
    }

    fn identity_of(page: &Page) -> String {
        page_identity(page).expect("page identity must derive")
    }

    /// The results identity covers every field the receipt claims to bind.
    #[test]
    fn results_identity_changes_with_each_bound_page_field() {
        let base = identity_of(&page());
        assert_eq!(base.len(), 64);
        assert_eq!(base, identity_of(&page()));

        let mut mutated = Vec::new();
        let mut content = page();
        content.records[0].content_identity = identity(99);
        mutated.push(content);
        let mut artifact = page();
        artifact.records[0].artifact_id =
            ArtifactId::parse("episode-z").expect("artifact id must validate");
        mutated.push(artifact);
        let mut order = page();
        order.records.reverse();
        mutated.push(order);
        let mut reason = page();
        reason.exclusions[0].reason = ExclusionReason::Scope;
        mutated.push(reason);
        let mut excluded = page();
        excluded.exclusions.clear();
        mutated.push(excluded);
        let mut eligible = page();
        eligible.eligible_items = 3;
        mutated.push(eligible);
        let mut truncated = page();
        truncated.truncated = true;
        mutated.push(truncated);
        let mut complete = page();
        complete.complete = false;
        mutated.push(complete);

        for mutation in mutated {
            assert_ne!(base, identity_of(&mutation));
        }
    }
    /// The results identity counts records and exclusions, so a record cannot
    /// pass for an exclusion: uncounted, the forged content identity of `time`
    /// reads as the length-prefixed identity of an excluded artifact.
    #[test]
    fn results_identity_separates_records_from_exclusions() {
        let excluded = "episode-0123456789abcdef";
        let mut forged = [0_u8; 32];
        forged[..8].copy_from_slice(&24_u64.to_le_bytes());
        forged[8..].copy_from_slice(excluded.as_bytes());
        let mut time = record("time", 1);
        time.content_identity = ContentIdentity::from_digest(forged);
        let two_records = Page {
            binding: binding(),
            records: vec![record("episode-a", 1), time],
            exclusions: vec![],
            eligible_items: 3,
            truncated: true,
            complete: false,
            continuation: None,
        };
        let record_and_exclusion = Page {
            binding: binding(),
            records: vec![record("episode-a", 1)],
            exclusions: vec![Exclusion {
                artifact_id: ArtifactId::parse(excluded).expect("artifact id must validate"),
                reason: ExclusionReason::Time,
            }],
            eligible_items: 3,
            truncated: true,
            complete: false,
            continuation: None,
        };
        assert_ne!(
            identity_of(&two_records),
            identity_of(&record_and_exclusion)
        );
    }

    /// The results identity's exact framing: the record count, each record's
    /// content identity and length-prefixed artifact identity, the exclusion
    /// count, each exclusion's length-prefixed artifact identity and reason
    /// label, then the eligible count and the truncated and complete flags.
    #[test]
    fn results_identity_framing_is_exact() {
        let mut expected = blake3::Hasher::new();
        expected.update(b"neural-stream.query-page.v1");
        expected.update(&2_u64.to_le_bytes());
        for (artifact, content) in [("episode-a", 50_u8), ("episode-b", 51)] {
            expected.update(&[content; 32]);
            expected.update(&(artifact.len() as u64).to_le_bytes());
            expected.update(artifact.as_bytes());
        }
        expected.update(&1_u64.to_le_bytes());
        for part in ["episode-c", "time"] {
            expected.update(&(part.len() as u64).to_le_bytes());
            expected.update(part.as_bytes());
        }
        expected.update(&2_u32.to_le_bytes());
        expected.update(&[0, 1]);
        assert_eq!(
            identity_of(&page()),
            expected.finalize().to_hex().to_string()
        );
    }

    /// The continuation boundary is not part of the results identity; the
    /// receipt reports its presence with `has_continuation` instead.
    #[test]
    fn continuation_is_reported_not_hashed() {
        let mut continued = page();
        continued.continuation = Some(ContinuationDraft {
            epoch: epoch(31),
            policy_identity: identity(40),
            filters_identity: identity(34),
            ordering_identity: identity(41),
            last_content_identity: identity(51),
            last_artifact_id: ArtifactId::parse("episode-b").expect("artifact id must validate"),
        });
        assert_eq!(identity_of(&page()), identity_of(&continued));
    }

    /// Every decision maps to exactly one receipt source and fallback label.
    #[test]
    fn decision_labels_are_total() {
        assert_eq!(
            selection(None, false),
            (SelectedSource::Authoritative, None)
        );
        assert_eq!(
            selection(None, true),
            (SelectedSource::Authoritative, Some("accelerator-missing"))
        );
        assert_eq!(
            selection(Some(Decision::UseCandidate(Kind::Index)), true),
            (SelectedSource::Index, None)
        );
        assert_eq!(
            selection(Some(Decision::UseCandidate(Kind::Cache)), true),
            (SelectedSource::Cache, None)
        );
        assert_eq!(
            selection(
                Some(Decision::UseAuthoritative(Fallback::BindingMismatch)),
                true
            ),
            (SelectedSource::Authoritative, Some("binding-mismatch"))
        );
        assert_eq!(
            accelerated_selection(Some(Decision::UseAuthoritative(Fallback::ResultMismatch))),
            (SelectedSource::Authoritative, Some("result-mismatch"))
        );
    }

    /// Exclusion reasons retain their exact receipt-bound labels.
    #[test]
    fn exclusion_reason_labels_are_exact() {
        assert_eq!(exclusion_label(ExclusionReason::Family), "family");
        assert_eq!(exclusion_label(ExclusionReason::Scope), "scope");
        assert_eq!(exclusion_label(ExclusionReason::Time), "time");
        assert_eq!(exclusion_label(ExclusionReason::Status), "status");
        assert_eq!(exclusion_label(ExclusionReason::Sensitivity), "sensitivity");
    }
}
