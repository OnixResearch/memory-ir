//! Predetermined last-chronological-leaf pair, not answer-directed navigation.

/// Inspect the complete admitted hierarchy and expose only the preregistered
/// pair containing its last chronological source. Odd leaf promotion exposes
/// one source; no fictitious one-child node is constructed.
pub fn execute_fixed<Host>(
    host: &mut Host,
    request: super::Request<'_>,
) -> Result<super::Response, super::Error>
where
    Host: super::super::admission::AdmissionPort
        + super::super::ContentPort
        + super::super::SourcePort
        + crate::query::RepositoryPort
        + crate::query::ReceiptPort
        + super::AuditPort,
{
    let result = checked_bounds(&request)
        .map(|()| {
            super::super::lineage::inspection::inspect_selected(
                host,
                super::super::SourceSelection {
                    request: request.node_request.clone(),
                    policy: request.node_policy,
                },
                request.source.clone(),
                request.artifact,
                |candidate| select_pair(candidate, &request),
            )
        })
        .and_then(Result::ok);
    let mut selected_leaves = Vec::with_capacity(2);
    if let Some((candidate, _, indices)) = &result {
        debug_assert!(indices.len() <= 2);
        debug_assert!(
            indices
                .iter()
                .all(|index| usize::from(*index) < candidate.leaves.len())
        );
        for index in indices {
            selected_leaves.push(candidate.leaves[usize::from(*index)].clone());
        }
    }
    host.record_zoom(&super::Audit {
        artifact: request.artifact,
        principal: request.node_request.principal_identity,
        node_epoch: request.node_request.epoch,
        source_epoch: request.source.request.epoch,
        policy: request.source.request.policy_identity,
        bounds: request.bounds,
        candidate: result.as_ref().map(|(candidate, _, _)| candidate),
        leaves: &selected_leaves,
        admitted: result.is_some(),
    })
    .map_err(|_| super::Error::Audit)?;
    let Some((candidate, bytes, indices)) = result else {
        return Ok(super::Response::Unavailable);
    };
    if bytes.len() != indices.len() {
        return Ok(super::Response::Unavailable);
    }
    let spans = indices
        .into_iter()
        .zip(bytes)
        .map(|(index, bytes)| super::Span {
            leaf: candidate.leaves[usize::from(index)].clone(),
            bytes,
        })
        .collect();
    Ok(super::Response::Page {
        epoch: candidate.epoch,
        spans,
        continuation: None,
    })
}

fn checked_bounds(request: &super::Request<'_>) -> Option<()> {
    let max_work_bytes = 64_u64
        .checked_mul(neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES)?;
    (request.continuation.is_none()
        && request.bounds.page_items_count <= 2
        && request.bounds.page_items_count > 0
        && request.bounds.total_work_bytes
            >= neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES
        && request.bounds.total_work_bytes <= max_work_bytes
        && request.bounds.page_bytes > 0
        && request.bounds.page_bytes <= request.bounds.total_work_bytes
        && request.node_request.principal_identity == request.source.request.principal_identity)
        .then_some(())
}

fn select_pair(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    request: &super::Request<'_>,
) -> Result<Vec<u16>, super::super::lineage::Error> {
    let unavailable = || super::super::lineage::Error::Unavailable;
    let generation = candidate.generation.as_ref().ok_or_else(unavailable)?;
    let count = u8::try_from(candidate.leaves.len()).map_err(|_| unavailable())?;
    let plan = neural_stream_memory_ir_core::summary_zoom::evaluation::plan(count)
        .map_err(|_| unavailable())?;
    let start = usize::from(plan.zoom_first_leaf);
    let end = usize::from(plan.zoom_last_leaf)
        .checked_add(1)
        .ok_or_else(unavailable)?;
    let selected_count = end.checked_sub(start).ok_or_else(unavailable)?;
    let is_structure_valid = generation.input_children.len() == 2
        && generation.raw_order.len() == candidate.leaves.len();
    let is_source_bound = candidate.epoch == request.source.request.epoch
        && candidate.policy == request.source.request.policy_identity
        && request.node_request.policy_identity == request.node_policy.identity
        && request.source.request.policy_identity == request.source.policy.identity;
    if !is_structure_valid
        || !is_source_bound
        || usize::from(request.bounds.page_items_count) != selected_count
    {
        return Err(unavailable());
    }
    let mut selected = generation
        .raw_order
        .get(start..end)
        .ok_or_else(unavailable)?
        .to_vec();
    selected.sort_unstable();
    if selected.windows(2).any(|pair| pair[0] == pair[1])
        || selected
            .iter()
            .any(|index| usize::from(*index) >= candidate.leaves.len())
    {
        return Err(unavailable());
    }
    debug_assert_eq!(selected.len(), selected_count);
    debug_assert!(selected.len() <= 2);
    let selected_bytes = selected
        .iter()
        .map(|index| &candidate.leaves[usize::from(*index)])
        .try_fold(0_u64, |total_bytes, leaf| {
            total_bytes.checked_add(leaf.end_bytes.saturating_sub(leaf.start_bytes))
        })
        .ok_or_else(unavailable)?;
    let total_work_bytes = u64::from(count)
        .checked_mul(neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES)
        .ok_or_else(unavailable)?;
    if selected_bytes > request.bounds.page_bytes
        || total_work_bytes > request.bounds.total_work_bytes
    {
        return Err(unavailable());
    }
    Ok(selected)
}

#[cfg(test)]
mod tests {
    use neural_stream_memory_ir_contracts_core::{
        ArtifactId, ArtifactStatus, ContentIdentity, Sensitivity, ValidTime,
        contracts::{ArtifactFamily, DomainText},
    };
    use neural_stream_memory_ir_core::summary_zoom::{Candidate, RawLeaf, generation};
    use neural_stream_memory_ir_query_core::query::{
        AuthorityFacts, Bounds as QueryBounds, Field, Filters, Policy, Request as QueryRequest,
    };
    use neural_stream_memory_ir_store_core::store::EpochIdentity;

    fn identity(byte: u8) -> ContentIdentity {
        ContentIdentity::from_digest([byte; 32])
    }

    fn query_policy() -> Policy {
        Policy {
            identity: identity(5),
            ordering_identity: identity(6),
            max_families: 8,
            max_statuses: 8,
            max_fields: 8,
            max_authority_scopes: 8,
            max_page_items: 8,
            max_total_items: 8,
            max_scan_items: 8,
        }
    }

    fn query_request(epoch: EpochIdentity, policy: Policy) -> QueryRequest {
        let principal = identity(2);
        let scope = DomainText::parse("scope", "fixture").expect("valid scope");
        QueryRequest {
            repository_identity: identity(1),
            epoch,
            principal_identity: principal,
            authority: AuthorityFacts {
                decision_identity: identity(3),
                principal_identity: principal,
                can_read: true,
                allowed_scopes: vec![scope.clone()],
                sensitivity_ceiling: Sensitivity::Restricted,
                allowed_fields: vec![
                    Field::Identity,
                    Field::Metadata,
                    Field::Content,
                    Field::Provenance,
                    Field::Authority,
                ],
                observed_at: 0,
                valid_until: 100,
            },
            filters: Filters {
                identity: identity(4),
                families: vec![ArtifactFamily::CandidateClaim],
                scope,
                valid_time: ValidTime {
                    from: Some(0),
                    until: None,
                },
                statuses: vec![ArtifactStatus::Candidate],
                sensitivity_ceiling: Sensitivity::Restricted,
                fields: vec![Field::Content, Field::Provenance],
            },
            bounds: QueryBounds {
                page_items: 1,
                total_items: 8,
            },
            policy_identity: policy.identity,
            continuation: None,
            current_time: Some(10),
        }
    }

    fn zoom_request<'a>(
        artifact: &'a ArtifactId,
        page_items_count: u16,
        page_bytes: u64,
        total_work_bytes: u64,
    ) -> super::super::Request<'a> {
        let epoch = EpochIdentity::from_content(identity(7));
        let policy = query_policy();
        let query = query_request(epoch, policy);
        super::super::Request {
            node_request: query.clone(),
            node_policy: policy,
            source: super::super::super::SourceSelection {
                request: query,
                policy,
            },
            artifact,
            bounds: neural_stream_memory_ir_core::summary_zoom::zoom::Bounds {
                page_items_count,
                page_bytes,
                total_work_bytes,
            },
            continuation: None,
        }
    }

    fn make_candidate(raw_order: &[u16], spans: &[(u64, u64)]) -> Candidate {
        let epoch = EpochIdentity::from_content(identity(7));
        let mut chronology = vec![0_i64; spans.len()];
        for (position, index) in raw_order.iter().copied().enumerate() {
            chronology[usize::from(index)] = i64::try_from(position).expect("small fixture");
        }
        let raw_artifacts: Vec<_> = (0..spans.len())
            .map(|index| format!("raw-{index}"))
            .collect();
        let first_raw_index = usize::from(raw_order[0]);
        let mut input_children = vec![generation::InputChild::Raw {
            artifact: raw_artifacts[first_raw_index].clone(),
            leaf: 0,
            recorded_minute: 0,
            valid_minute: chronology[first_raw_index],
        }];
        if spans.len() == 2 {
            let second_raw_index = usize::from(raw_order[1]);
            input_children.push(generation::InputChild::Raw {
                artifact: raw_artifacts[second_raw_index].clone(),
                leaf: 1,
                recorded_minute: 0,
                valid_minute: chronology[second_raw_index],
            });
        } else {
            input_children.push(generation::InputChild::Summary {
                artifact: "summary-rest".to_owned(),
                node_epoch: epoch,
                content: identity(14),
                manifest: identity(15),
                first_leaf: 1,
                last_leaf: u16::try_from(spans.len() - 1).expect("small fixture"),
            });
        }
        let leaves: Vec<_> = spans
            .iter()
            .enumerate()
            .map(|(index, (start_bytes, end_bytes))| RawLeaf {
                child: identity(20 + u8::try_from(index).expect("small fixture")),
                source: identity(40 + u8::try_from(index).expect("small fixture")),
                start_bytes: *start_bytes,
                end_bytes: *end_bytes,
                chronology: chronology[index],
            })
            .collect();
        let candidate = Candidate {
            epoch,
            content: identity(8),
            manifest: identity(9),
            children: leaves.iter().map(|leaf| leaf.child).collect(),
            from: 0,
            until: i64::try_from(leaves.len() - 1).expect("small fixture"),
            compiler_version: identity(10),
            compiler_config: identity(11),
            policy: identity(5),
            authority: identity(12),
            tests: vec![identity(13)],
            known_loss: "fixture loss".to_owned(),
            uncertainty: "fixture uncertainty".to_owned(),
            leaves,
            generation: Some(generation::Record {
                repository_parent: epoch,
                input_manifest: identity(14),
                input_manifest_bytes: vec![1],
                input_children,
                raw_order: raw_order.to_vec(),
                raw_artifacts,
                template_identity: identity(15),
                template: generation::Template {
                    framing: generation::Framing::Verbatim,
                    prefix: Vec::new(),
                    separator: Vec::new(),
                    suffix: Vec::new(),
                },
                input_identity: identity(16),
                rendered_input: vec![1],
                model_revision: identity(17),
                decoding: generation::Decoding {
                    max_output_tokens: 1,
                    temperature_ppm: 0,
                    top_p_ppm: 1_000_000,
                    top_k: 1,
                    seed: 1,
                },
                output_identity: identity(18),
                output: vec![1],
            }),
        };
        assert_eq!(
            neural_stream_memory_ir_core::summary_zoom::validate_structure(&candidate),
            Ok(())
        );
        candidate
    }

    fn selection(
        candidate: &Candidate,
        request: &super::super::Request<'_>,
    ) -> Result<Vec<u16>, &'static str> {
        super::select_pair(candidate, request).map_err(|error| match error {
            super::super::super::lineage::Error::Unavailable => "Unavailable",
            _ => "unexpected error",
        })
    }

    // Pins the predetermined last pair in canonical raw-leaf order.
    #[test]
    fn selected_pair_is_sorted_by_canonical_leaf_index() {
        let artifact = ArtifactId::parse("zoom-node").expect("valid artifact");
        let candidate = make_candidate(&[3, 1, 2, 0], &[(0, 2); 4]);
        let request = zoom_request(
            &artifact,
            2,
            4,
            4 * neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES,
        );
        assert_eq!(selection(&candidate, &request), Ok(vec![0, 2]));
    }

    // Pins checked half-open pair arithmetic for an odd leaf count.
    #[test]
    fn odd_leaf_plan_selects_the_final_promoted_source() {
        let artifact = ArtifactId::parse("zoom-node").expect("valid artifact");
        let candidate = make_candidate(&[2, 1, 0], &[(0, 1); 3]);
        let request = zoom_request(
            &artifact,
            1,
            1,
            3 * neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES,
        );
        assert_eq!(selection(&candidate, &request), Ok(vec![0]));
    }

    // Pins independent selected-byte and complete-work budgets at and beyond their limits.
    #[test]
    fn selected_pair_obeys_exact_page_and_work_budgets() {
        let artifact = ArtifactId::parse("zoom-node").expect("valid artifact");
        let candidate = make_candidate(&[0, 1], &[(0, 2); 2]);
        let work = 2 * neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES;
        let exact = zoom_request(&artifact, 2, 4, work);
        assert_eq!(selection(&candidate, &exact), Ok(vec![0, 1]));

        let short_page = zoom_request(&artifact, 2, 3, work);
        assert_eq!(selection(&candidate, &short_page), Err("Unavailable"));

        let short_work = zoom_request(
            &artifact,
            2,
            4,
            neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES,
        );
        assert_eq!(selection(&candidate, &short_work), Err("Unavailable"));

        let displaced = make_candidate(&[0, 1], &[(4, 6); 2]);
        let exact_displaced = zoom_request(&artifact, 2, 4, work);
        assert_eq!(selection(&displaced, &exact_displaced), Ok(vec![0, 1]));
    }

    // Pins the exact item count required by the fixed adjacent-pair plan.
    #[test]
    fn requested_pair_count_must_match_fixed_plan() {
        let artifact = ArtifactId::parse("zoom-node").expect("valid artifact");
        let candidate = make_candidate(&[0, 1], &[(0, 2); 2]);
        let work = 2 * neural_stream_memory_ir_core::summary_zoom::zoom::SOURCE_READ_LIMIT_BYTES;
        let wrong_count = zoom_request(&artifact, 1, 4, work);
        assert_eq!(selection(&candidate, &wrong_count), Err("Unavailable"));
    }
}
