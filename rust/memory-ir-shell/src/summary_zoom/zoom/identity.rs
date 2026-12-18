//! Explicit versioned, length-delimited cursor identity; never an authority token.

struct Encoder(blake3::Hasher);

impl Encoder {
    fn new() -> Self {
        let mut digest = blake3::Hasher::new();
        digest.update(b"neural-stream.zoom.cursor.v1\0");
        Self(digest)
    }

    fn bytes(&mut self, value: &[u8]) {
        self.0.update(&(value.len() as u64).to_le_bytes());
        self.0.update(value);
    }

    fn identity(&mut self, value: neural_stream_memory_ir_contracts_core::ContentIdentity) {
        self.0.update(&value.digest_bytes());
    }

    fn epoch(&mut self, value: neural_stream_memory_ir_store_core::store::EpochIdentity) {
        self.identity(value.content_identity());
    }

    fn count(&mut self, value: usize) {
        self.0.update(&(value as u64).to_le_bytes());
    }

    fn u64(&mut self, value: u64) {
        self.0.update(&value.to_le_bytes());
    }

    fn optional_time(&mut self, value: Option<i64>) {
        if let Some(value) = value {
            self.0.update(&[1]);
            self.0.update(&value.to_le_bytes());
        } else {
            self.0.update(&[0]);
        }
    }

    fn filters(&mut self, filters: &neural_stream_memory_ir_query_core::query::Filters) {
        self.identity(filters.identity);
        self.count(filters.families.len());
        for family in &filters.families {
            let code = match family {
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence => 0,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode => 1,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim => 2,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::VerifiedClaim => 3,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Conflict => 4,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Hypothesis => 5,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::SymbolicRule => 6,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TypedSkill => 7,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TrainingRequest => 8,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TrainingSet => 9,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::ParametricPatch => 10,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TaskImage => 11,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Activation => 12,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::LatentEncoding => 13,
            };
            self.0.update(&[code]);
        }
        self.bytes(filters.scope.as_str().as_bytes());
        self.optional_time(filters.valid_time.from);
        self.optional_time(filters.valid_time.until);
        self.count(filters.statuses.len());
        for status in &filters.statuses {
            let code = match status {
                neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate => 0,
                neural_stream_memory_ir_contracts_core::ArtifactStatus::Active => 1,
                neural_stream_memory_ir_contracts_core::ArtifactStatus::Invalid => 2,
                neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted => 3,
                neural_stream_memory_ir_contracts_core::ArtifactStatus::Superseded => 4,
                neural_stream_memory_ir_contracts_core::ArtifactStatus::Tainted => 5,
                neural_stream_memory_ir_contracts_core::ArtifactStatus::Disabled => 6,
            };
            self.0.update(&[code]);
        }
        self.0.update(&[match filters.sensitivity_ceiling {
            neural_stream_memory_ir_contracts_core::Sensitivity::Public => 0,
            neural_stream_memory_ir_contracts_core::Sensitivity::Internal => 1,
            neural_stream_memory_ir_contracts_core::Sensitivity::Restricted => 2,
        }]);
        self.count(filters.fields.len());
        for field in &filters.fields {
            let code = match field {
                neural_stream_memory_ir_query_core::query::Field::Identity => 0,
                neural_stream_memory_ir_query_core::query::Field::Metadata => 1,
                neural_stream_memory_ir_query_core::query::Field::Content => 2,
                neural_stream_memory_ir_query_core::query::Field::Provenance => 3,
                neural_stream_memory_ir_query_core::query::Field::Authority => 4,
            };
            self.0.update(&[code]);
        }
    }

    fn query(
        &mut self,
        request: &neural_stream_memory_ir_query_core::query::Request,
        ordering: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) {
        self.identity(request.repository_identity);
        self.epoch(request.epoch);
        self.identity(request.principal_identity);
        self.filters(&request.filters);
        self.u64(u64::from(request.bounds.page_items));
        self.u64(u64::from(request.bounds.total_items));
        self.identity(request.policy_identity);
        self.identity(ordering);
    }
}

pub(super) fn encode(
    request: &super::Request<'_>,
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    next_index: u16,
) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    debug_assert_eq!(candidate.children.len(), candidate.leaves.len());
    debug_assert_ne!(candidate.manifest.digest_bytes(), [0; 32]);
    let mut encoded = Encoder::new();
    encoded.query(&request.node_request, request.node_policy.ordering_identity);
    encoded.query(
        &request.source.request,
        request.source.policy.ordering_identity,
    );
    encoded.bytes(request.artifact.as_str().as_bytes());
    encoded.epoch(candidate.epoch);
    encoded.identity(candidate.content);
    encoded.identity(candidate.manifest);
    encoded.u64(u64::from(request.bounds.page_items_count));
    encoded.u64(request.bounds.page_bytes);
    encoded.u64(request.bounds.total_work_bytes);
    encoded.u64(u64::from(next_index));
    if let Some(prior) = next_index
        .checked_sub(1)
        .and_then(|index| candidate.leaves.get(usize::from(index)))
    {
        encoded.identity(prior.child);
        encoded.identity(prior.source);
        encoded.u64(prior.start_bytes);
        encoded.u64(prior.end_bytes);
        encoded.0.update(&prior.chronology.to_le_bytes());
    }
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *encoded.0.finalize().as_bytes(),
    )
}

#[cfg(test)]
mod tests {
    use neural_stream_memory_ir_contracts_core::{
        ArtifactId, ArtifactStatus, ContentIdentity, Sensitivity, ValidTime,
        contracts::{ArtifactFamily, DomainText},
    };
    use neural_stream_memory_ir_core::summary_zoom::{Candidate, RawLeaf};
    use neural_stream_memory_ir_query_core::query::{
        AuthorityFacts, Bounds as QueryBounds, Field, Filters, Policy, Request as QueryRequest,
    };
    use neural_stream_memory_ir_store_core::store::EpochIdentity;

    fn identity(byte: u8) -> ContentIdentity {
        ContentIdentity::from_digest([byte; 32])
    }

    fn filters() -> Filters {
        Filters {
            identity: ContentIdentity::from_digest([1; 32]),
            families: Vec::new(),
            scope: DomainText::parse("scope", "fixture").expect("valid scope"),
            valid_time: ValidTime {
                from: None,
                until: None,
            },
            statuses: Vec::new(),
            sensitivity_ceiling: Sensitivity::Public,
            fields: Vec::new(),
        }
    }

    fn digest(filters: &Filters) -> [u8; 32] {
        let mut encoded = super::Encoder::new();
        encoded.filters(filters);
        *encoded.0.finalize().as_bytes()
    }

    fn expected_digest(
        filters: &Filters,
        family_code: u8,
        status_code: u8,
        sensitivity_code: u8,
        field_code: u8,
    ) -> [u8; 32] {
        let mut encoded = super::Encoder::new();
        encoded.identity(filters.identity);
        encoded.count(filters.families.len());
        for _ in &filters.families {
            encoded.0.update(&[family_code]);
        }
        encoded.bytes(filters.scope.as_str().as_bytes());
        encoded.optional_time(filters.valid_time.from);
        encoded.optional_time(filters.valid_time.until);
        encoded.count(filters.statuses.len());
        for _ in &filters.statuses {
            encoded.0.update(&[status_code]);
        }
        encoded.0.update(&[sensitivity_code]);
        encoded.count(filters.fields.len());
        for _ in &filters.fields {
            encoded.0.update(&[field_code]);
        }
        *encoded.0.finalize().as_bytes()
    }

    // Pins each variant's exact code in the canonical cursor filter encoding.
    #[test]
    fn query_filter_enum_variants_match_cursor_codes() {
        let families = [
            ArtifactFamily::Evidence,
            ArtifactFamily::Episode,
            ArtifactFamily::CandidateClaim,
            ArtifactFamily::VerifiedClaim,
            ArtifactFamily::Conflict,
            ArtifactFamily::Hypothesis,
            ArtifactFamily::SymbolicRule,
            ArtifactFamily::TypedSkill,
            ArtifactFamily::TrainingRequest,
            ArtifactFamily::TrainingSet,
            ArtifactFamily::ParametricPatch,
            ArtifactFamily::TaskImage,
            ArtifactFamily::Activation,
            ArtifactFamily::LatentEncoding,
        ];
        for (index, family) in families.iter().enumerate() {
            let mut filters = filters();
            filters.families.push(*family);
            assert_eq!(
                digest(&filters),
                expected_digest(&filters, u8::try_from(index).expect("family code"), 0, 0, 0,)
            );
        }

        let statuses = [
            ArtifactStatus::Candidate,
            ArtifactStatus::Active,
            ArtifactStatus::Invalid,
            ArtifactStatus::Retracted,
            ArtifactStatus::Superseded,
            ArtifactStatus::Tainted,
            ArtifactStatus::Disabled,
        ];
        for (index, status) in statuses.iter().enumerate() {
            let mut filters = filters();
            filters.statuses.push(*status);
            assert_eq!(
                digest(&filters),
                expected_digest(&filters, 0, u8::try_from(index).expect("status code"), 0, 0,)
            );
        }

        let fields = [
            Field::Identity,
            Field::Metadata,
            Field::Content,
            Field::Provenance,
            Field::Authority,
        ];
        for (index, field) in fields.iter().enumerate() {
            let mut filters = filters();
            filters.fields.push(*field);
            assert_eq!(
                digest(&filters),
                expected_digest(&filters, 0, 0, 0, u8::try_from(index).expect("field code"),)
            );
        }

        let sensitivities = [
            Sensitivity::Public,
            Sensitivity::Internal,
            Sensitivity::Restricted,
        ];
        for (index, sensitivity) in sensitivities.iter().enumerate() {
            let mut filters = filters();
            filters.sensitivity_ceiling = *sensitivity;
            assert_eq!(
                digest(&filters),
                expected_digest(
                    &filters,
                    0,
                    0,
                    u8::try_from(index).expect("sensitivity code"),
                    0,
                )
            );
        }
    }

    // Pins a cursor identity to the exact leaf immediately before next_index.
    #[test]
    fn cursor_identity_uses_leaf_before_next_index() {
        let epoch = EpochIdentity::from_content(identity(2));
        let principal = identity(3);
        let scope = DomainText::parse("scope", "fixture").expect("valid scope");
        let policy = Policy {
            identity: identity(5),
            ordering_identity: identity(6),
            max_families: 8,
            max_statuses: 8,
            max_fields: 8,
            max_authority_scopes: 8,
            max_page_items: 8,
            max_total_items: 8,
            max_scan_items: 8,
        };
        let query = QueryRequest {
            repository_identity: identity(1),
            epoch,
            principal_identity: principal,
            authority: AuthorityFacts {
                decision_identity: identity(4),
                principal_identity: principal,
                can_read: true,
                allowed_scopes: vec![scope],
                sensitivity_ceiling: Sensitivity::Restricted,
                allowed_fields: vec![Field::Identity, Field::Content, Field::Provenance],
                observed_at: 0,
                valid_until: 100,
            },
            filters: filters(),
            bounds: QueryBounds {
                page_items: 2,
                total_items: 8,
            },
            policy_identity: policy.identity,
            continuation: None,
            current_time: Some(10),
        };
        let artifact = ArtifactId::parse("zoom-node").expect("valid artifact");
        let request = super::super::Request {
            node_request: query.clone(),
            node_policy: policy,
            source: super::super::super::SourceSelection {
                request: query,
                policy,
            },
            artifact: &artifact,
            bounds: neural_stream_memory_ir_core::summary_zoom::zoom::Bounds {
                page_items_count: 2,
                page_bytes: 8,
                total_work_bytes: 4
                    * neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES,
            },
            continuation: None,
        };
        let leaves: Vec<_> = (0..4)
            .map(|index| RawLeaf {
                child: identity(20 + index),
                source: identity(30 + index),
                start_bytes: u64::from(index),
                end_bytes: u64::from(index) + 1,
                chronology: i64::from(index),
            })
            .collect();
        let candidate = Candidate {
            epoch,
            content: identity(8),
            manifest: identity(9),
            children: leaves.iter().map(|leaf| leaf.child).collect(),
            from: 0,
            until: 3,
            compiler_version: identity(10),
            compiler_config: identity(11),
            policy: identity(5),
            authority: identity(12),
            tests: vec![identity(13)],
            known_loss: "fixture loss".to_owned(),
            uncertainty: "fixture uncertainty".to_owned(),
            leaves,
            generation: None,
        };
        let next_index = 2;
        let mut expected = super::Encoder::new();
        expected.query(&request.node_request, request.node_policy.ordering_identity);
        expected.query(
            &request.source.request,
            request.source.policy.ordering_identity,
        );
        expected.bytes(request.artifact.as_str().as_bytes());
        expected.epoch(candidate.epoch);
        expected.identity(candidate.content);
        expected.identity(candidate.manifest);
        expected.u64(u64::from(request.bounds.page_items_count));
        expected.u64(request.bounds.page_bytes);
        expected.u64(request.bounds.total_work_bytes);
        expected.u64(u64::from(next_index));
        let prior = &candidate.leaves[usize::from(next_index) - 1];
        expected.identity(prior.child);
        expected.identity(prior.source);
        expected.u64(prior.start_bytes);
        expected.u64(prior.end_bytes);
        expected.0.update(&prior.chronology.to_le_bytes());
        let expected = ContentIdentity::from_digest(*expected.0.finalize().as_bytes());
        assert_eq!(super::encode(&request, &candidate, next_index), expected);
    }
}
