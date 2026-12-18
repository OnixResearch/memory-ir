//! Calls into the Memory IR cores, used as black boxes.
//!
//! Every identity is synthetic and non-zero; every authority is current and
//! permits exactly what the replay needs. The cores still validate each request
//! in full, so a fixture that cannot be expressed through them fails closed.

const SCOPE: &str = "derived-state-fixture";
const AUTHORITY: &str = "fixture-source";
/// Page and scan bound. It covers every artifact a scenario may hold, so a
/// retrieval page is never truncated and every context is complete.
const PAGE_ITEMS: u16 = 256;
const _: () = assert!(crate::history::MAX_ARTIFACTS <= PAGE_ITEMS as usize);
const MAX_AGE_SECONDS: i64 = 31_536_000;

const TAG_ARTIFACT: u8 = 1;
const TAG_REPOSITORY: u8 = 2;
const TAG_PRINCIPAL: u8 = 3;
const TAG_READ_DECISION: u8 = 4;
const TAG_FILTERS: u8 = 5;
const TAG_QUERY_POLICY: u8 = 6;
const TAG_ORDERING: u8 = 7;
const TAG_EPOCH: u8 = 8;
const TAG_CONFLICT_POLICY: u8 = 9;
const TAG_RESOLVER: u8 = 10;
const TAG_CONFLICT: u8 = 11;
const TAG_TRANSITION: u8 = 12;
const TAG_EVENT: u8 = 13;

/// Every lifecycle status, so the provenance lookup sees every stored
/// artifact.
const EVERY_STATUS: [neural_stream_memory_ir_contracts_core::ArtifactStatus; 7] = [
    neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate,
    neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
    neural_stream_memory_ir_contracts_core::ArtifactStatus::Invalid,
    neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted,
    neural_stream_memory_ir_contracts_core::ArtifactStatus::Superseded,
    neural_stream_memory_ir_contracts_core::ArtifactStatus::Tainted,
    neural_stream_memory_ir_contracts_core::ArtifactStatus::Disabled,
];

/// A non-zero synthetic identity, distinct for each tag, index, and step.
fn identity(
    tag: u8,
    index: usize,
    step: usize,
) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    let mut bytes = [0_u8; 32];
    bytes[0] = tag;
    bytes[1..9].copy_from_slice(&(index as u64).to_be_bytes());
    bytes[9..17].copy_from_slice(&(step as u64).to_be_bytes());
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(bytes)
}

/// Caller-supplied time for one checkpoint. The cores never read a clock.
fn time(checkpoint: usize) -> i64 {
    i64::try_from(checkpoint).map_or(i64::MAX, |position| {
        position.saturating_add(1).saturating_mul(1_000)
    })
}

fn artifact_id(
    history: &crate::history::History<'_>,
    index: usize,
) -> Result<neural_stream_memory_ir_contracts_core::ArtifactId, crate::Error> {
    Ok(neural_stream_memory_ir_contracts_core::ArtifactId::parse(
        history.artifact(index).id,
    )?)
}

/// Merge `plan_invalidation` over every root: the strongest outcome each
/// stored artifact receives. Only stored artifacts and the edges between them
/// form the planner's graph; computed states are never stored.
pub(crate) fn closure(
    history: &crate::history::History<'_>,
    step: &crate::history::Step,
    stored: &alloc::collections::BTreeSet<usize>,
    roots: &alloc::collections::BTreeSet<usize>,
) -> Result<
    alloc::collections::BTreeMap<usize, neural_stream_memory_ir_planner_core::InvalidationOutcome>,
    crate::Error,
> {
    let mut merged = alloc::collections::BTreeMap::new();
    if roots.is_empty() {
        return Ok(merged);
    }
    let nodes = stored
        .iter()
        .map(|index| artifact_id(history, *index))
        .collect::<Result<alloc::vec::Vec<_>, _>>()?;
    let edges = step
        .edges
        .iter()
        .filter(|edge| stored.contains(&edge.source) && stored.contains(&edge.target))
        .map(|edge| {
            Ok(neural_stream_memory_ir_planner_core::DependencyEdge {
                source: artifact_id(history, edge.source)?,
                target: artifact_id(history, edge.target)?,
                relation: edge.relation,
                provenance: edge.provenance,
            })
        })
        .collect::<Result<alloc::vec::Vec<_>, crate::Error>>()?;
    for root in roots {
        let plan = neural_stream_memory_ir_planner_core::plan_invalidation(
            &nodes,
            &edges,
            &artifact_id(history, *root)?,
        )?;
        for planned in plan.steps {
            let index = history.index(planned.artifact_id.as_str())?;
            let outcome = merged.entry(index).or_insert(planned.outcome);
            *outcome = core::cmp::max(*outcome, planned.outcome);
        }
    }
    Ok(merged)
}

/// One stored artifact as the provenance lookup returned it.
#[derive(Clone, Debug)]
pub(crate) struct Recorded {
    pub(crate) status: neural_stream_memory_ir_contracts_core::ArtifactStatus,
    /// Sources of the recorded dependency edges into it.
    pub(crate) sources: alloc::vec::Vec<usize>,
}

/// Retrieve every active stored artifact of `families` through the
/// epoch-bound query core, in one complete page.
pub(crate) fn retrieve(
    history: &crate::history::History<'_>,
    repository: &crate::replay::Repository,
    checkpoint: usize,
    families: &alloc::collections::BTreeSet<
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
    >,
) -> Result<alloc::collections::BTreeSet<usize>, crate::Error> {
    let (_, page) = query(
        history,
        repository,
        checkpoint,
        families,
        &[neural_stream_memory_ir_contracts_core::ArtifactStatus::Active],
    )?;
    page.records
        .iter()
        .map(|record| history.index(record.artifact_id.as_str()))
        .collect()
}

/// Every stored artifact of the scenario's families, whatever its status,
/// with the provenance the query core returned for it.
///
/// The adapter reads each returned record's incoming edges from the stored
/// graph; `query::provenance` checks that read against the page before
/// anything uses it.
pub(crate) fn lookup(
    history: &crate::history::History<'_>,
    step: &crate::history::Step,
    repository: &crate::replay::Repository,
    checkpoint: usize,
) -> Result<alloc::collections::BTreeMap<usize, Recorded>, crate::Error> {
    let families: alloc::collections::BTreeSet<_> = history
        .scenario
        .artifacts
        .iter()
        .map(|artifact| artifact.family)
        .collect();
    let (plan, page) = query(history, repository, checkpoint, &families, &EVERY_STATUS)?;
    let observed = page
        .records
        .iter()
        .map(|record| {
            let target = history.index(record.artifact_id.as_str())?;
            let edges = step
                .edges
                .iter()
                .filter(|edge| edge.target == target && repository.stored[edge.source].is_some())
                .map(|edge| {
                    Ok(neural_stream_memory_ir_planner_core::DependencyEdge {
                        source: artifact_id(history, edge.source)?,
                        target: record.artifact_id.clone(),
                        relation: edge.relation,
                        provenance: edge.provenance,
                    })
                })
                .collect::<Result<alloc::vec::Vec<_>, crate::Error>>()?;
            Ok(neural_stream_memory_ir_query_core::query::Provenance {
                artifact_id: record.artifact_id.clone(),
                edges,
            })
        })
        .collect::<Result<alloc::vec::Vec<_>, crate::Error>>()?;
    let binding = neural_stream_memory_ir_query_core::query::Binding::from_plan(&plan);
    let validated =
        neural_stream_memory_ir_query_core::query::provenance(&plan, &page, &binding, observed)?;
    page.records
        .iter()
        .zip(validated)
        .map(|(record, entry)| {
            let sources = entry
                .edges
                .iter()
                .map(|edge| history.index(edge.source.as_str()))
                .collect::<Result<alloc::vec::Vec<_>, _>>()?;
            Ok((
                history.index(entry.artifact_id.as_str())?,
                Recorded {
                    status: record.status,
                    sources,
                },
            ))
        })
        .collect()
}

/// Plan one query and scan the repository's stored artifacts.
fn query(
    history: &crate::history::History<'_>,
    repository: &crate::replay::Repository,
    checkpoint: usize,
    families: &alloc::collections::BTreeSet<
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
    >,
    statuses: &[neural_stream_memory_ir_contracts_core::ArtifactStatus],
) -> Result<
    (
        neural_stream_memory_ir_query_core::query::Plan,
        neural_stream_memory_ir_query_core::query::Page,
    ),
    crate::Error,
> {
    let scope =
        neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("query.scope", SCOPE)?;
    let principal = identity(TAG_PRINCIPAL, 0, 0);
    let policy = neural_stream_memory_ir_query_core::query::Policy {
        identity: identity(TAG_QUERY_POLICY, 0, 0),
        ordering_identity: identity(TAG_ORDERING, 0, 0),
        max_families: 16,
        max_statuses: 7,
        max_fields: 3,
        max_authority_scopes: 1,
        max_page_items: PAGE_ITEMS,
        max_total_items: u32::from(PAGE_ITEMS),
        max_scan_items: u32::from(PAGE_ITEMS),
    };
    let fields = alloc::vec![
        neural_stream_memory_ir_query_core::query::Field::Identity,
        neural_stream_memory_ir_query_core::query::Field::Content,
        neural_stream_memory_ir_query_core::query::Field::Provenance,
    ];
    let family_mask = families.iter().fold(0_usize, |mask, family| {
        mask | (1_usize << (*family as usize))
    });
    let status_mask = statuses.iter().fold(0_usize, |mask, status| {
        mask | (1_usize << (*status as usize))
    });
    let request = neural_stream_memory_ir_query_core::query::Request {
        repository_identity: identity(TAG_REPOSITORY, 0, 0),
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(identity(
            TAG_EPOCH, checkpoint, 0,
        )),
        principal_identity: principal,
        authority: neural_stream_memory_ir_query_core::query::AuthorityFacts {
            decision_identity: identity(TAG_READ_DECISION, 0, 0),
            principal_identity: principal,
            can_read: true,
            allowed_scopes: alloc::vec![scope.clone()],
            sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
            allowed_fields: fields.clone(),
            observed_at: 0,
            valid_until: i64::MAX,
        },
        filters: neural_stream_memory_ir_query_core::query::Filters {
            identity: identity(TAG_FILTERS, family_mask, status_mask),
            families: families.iter().copied().collect(),
            scope: scope.clone(),
            valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
                from: None,
                until: None,
            },
            statuses: statuses.to_vec(),
            sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
            fields: fields.clone(),
        },
        bounds: neural_stream_memory_ir_query_core::query::Bounds {
            page_items: PAGE_ITEMS,
            total_items: u32::from(PAGE_ITEMS),
        },
        policy_identity: identity(TAG_QUERY_POLICY, 0, 0),
        continuation: None,
        current_time: Some(time(checkpoint)),
    };
    let plan = neural_stream_memory_ir_query_core::query::plan(request, policy)?;
    let mut records = alloc::vec::Vec::new();
    for (index, stored) in repository.stored.iter().enumerate() {
        let Some(stored) = stored else {
            continue;
        };
        records.push(neural_stream_memory_ir_query_core::query::Record {
            artifact_id: artifact_id(history, index)?,
            content_identity: identity(TAG_ARTIFACT, index, 0),
            family: history.artifact(index).family,
            scope: scope.clone(),
            valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
                from: None,
                until: None,
            },
            status: stored.status,
            sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
            available_fields: fields.clone(),
        });
    }
    let page = neural_stream_memory_ir_query_core::query::scan(&plan, records)?;
    debug_assert!(page.complete);
    Ok((plan, page))
}

/// The conflict state a resolution starts from before its first decision.
/// Claim identities ascend with the artifact index, as the policy retains
/// them.
pub(crate) fn open_conflict(
    step: &crate::history::Step,
    resolution: usize,
) -> neural_stream_memory_ir_policy_core::resolution::ConflictState {
    neural_stream_memory_ir_policy_core::resolution::ConflictState::Open(
        neural_stream_memory_ir_policy_core::resolution::OpenState {
            conflict_identity: identity(TAG_CONFLICT, resolution, 0),
            claims: claim_indices(step, resolution)
                .map(|claim| identity(TAG_ARTIFACT, claim, 0))
                .collect(),
            evidence: alloc::vec::Vec::new(),
        },
    )
}

/// One `decide_conflict` call for a resolution, from the repository's view of
/// its claims and their supports. `decision` keeps transition identities
/// distinct across calls.
pub(crate) fn decide(
    history: &crate::history::History<'_>,
    step: &crate::history::Step,
    repository: &crate::replay::Repository,
    resolution: usize,
    checkpoint: usize,
    prior: &neural_stream_memory_ir_policy_core::resolution::ConflictState,
    decision: usize,
) -> Result<neural_stream_memory_ir_policy_core::resolution::ConflictDecision, crate::Error> {
    let claims = claim_indices(step, resolution)
        .map(|claim| claim_facts(history, step, repository, claim, checkpoint))
        .collect::<Result<alloc::vec::Vec<_>, _>>()?;
    let minimum = claim_indices(step, resolution)
        .map(|claim| history.artifact(claim).minimum_support)
        .next()
        .ok_or(crate::Error::Resolution {
            artifact: history.artifact(resolution).id,
        })?;
    let policy = policy(minimum)?;
    let actor = neural_stream_memory_ir_policy_core::resolution::ActorFacts {
        decision_identity: identity(TAG_RESOLVER, 0, 0),
        capabilities: alloc::vec![
            neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Resolve,
            neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Reopen,
        ],
        observed_at: 0,
        valid_until: i64::MAX,
        model_recommendation: None,
    };
    Ok(
        neural_stream_memory_ir_policy_core::resolution::decide_conflict(
            neural_stream_memory_ir_policy_core::resolution::ConflictRequest {
                policy: &policy,
                policy_identity: Some(policy.identity()),
                conflict_identity: identity(TAG_CONFLICT, resolution, 0),
                prior_state: prior,
                claims: &claims,
                actor: &actor,
                current_time: Some(time(checkpoint)),
                transition_artifact_identity: identity(TAG_TRANSITION, resolution, decision),
                event_identity: identity(TAG_EVENT, resolution, decision),
            },
        )?,
    )
}

/// The claim a resolution state selected, as an artifact index.
pub(crate) fn selected_claim(
    step: &crate::history::Step,
    resolution: usize,
    selected: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Option<usize> {
    claim_indices(step, resolution).find(|claim| identity(TAG_ARTIFACT, *claim, 0) == selected)
}

fn claim_indices(
    step: &crate::history::Step,
    resolution: usize,
) -> impl Iterator<Item = usize> + '_ {
    crate::rules::sources(
        &step.edges,
        resolution,
        neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom,
    )
}

/// One claim as the conflict policy sees it. The policy counts the claim's
/// support itself; the claim record's own status reaches it in the policy's
/// vocabulary only. A withdrawn claim (retracted or superseded) keeps its place
/// in the conflict cohort, as the policy requires, but its validity ends at
/// this checkpoint. Every source of a `Contradicts` edge into it is a
/// counterexample.
fn claim_facts(
    history: &crate::history::History<'_>,
    step: &crate::history::Step,
    repository: &crate::replay::Repository,
    claim: usize,
    checkpoint: usize,
) -> Result<neural_stream_memory_ir_policy_core::resolution::ClaimFacts, crate::Error> {
    let is_withdrawn = matches!(
        repository.status(claim),
        Some(
            neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted
                | neural_stream_memory_ir_contracts_core::ArtifactStatus::Superseded
        )
    );
    let evidence = |relation| -> alloc::vec::Vec<_> {
        crate::rules::sources(&step.edges, claim, relation)
            .map(|source| {
                let status = repository.status(source);
                neural_stream_memory_ir_policy_core::resolution::EvidenceFact {
                    identity: identity(TAG_ARTIFACT, source, 0),
                    admitted: status
                        == Some(neural_stream_memory_ir_contracts_core::ArtifactStatus::Active),
                    retracted: status
                        == Some(neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted),
                    valid_until: None,
                }
            })
            .collect()
    };
    Ok(
        neural_stream_memory_ir_policy_core::resolution::ClaimFacts {
            identity: identity(TAG_ARTIFACT, claim, 0),
            family: history.artifact(claim).family,
            source_authority: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
                "claim.source_authority",
                AUTHORITY,
            )?,
            source_scope: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
                "claim.source_scope",
                SCOPE,
            )?,
            confidence: neural_stream_memory_ir_contracts_core::Confidence::from_confidence_ppm(
                500_000,
            )?,
            salience: neural_stream_memory_ir_contracts_core::Salience::from_salience_ppm(500_000)?,
            recorded_at: 0,
            valid_until: is_withdrawn.then(|| time(checkpoint)),
            support: evidence(neural_stream_memory_ir_planner_core::RelationKind::Supports),
            counterexamples: evidence(
                neural_stream_memory_ir_planner_core::RelationKind::Contradicts,
            ),
        },
    )
}

/// The reviewed conflict policy the replay decides under: one admitted source
/// scope, the claims' shared minimum support, and every reopening trigger.
fn policy(
    minimum_support: u16,
) -> Result<neural_stream_memory_ir_policy_core::resolution::MemoryPolicy, crate::Error> {
    let source = neural_stream_memory_ir_policy_core::resolution::SourceScope {
        authority: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
            "policy.authority",
            AUTHORITY,
        )?,
        scope: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
            "policy.scope",
            SCOPE,
        )?,
    };
    Ok(
        neural_stream_memory_ir_policy_core::resolution::MemoryPolicy::admit(
            neural_stream_memory_ir_policy_core::resolution::PolicyDraft {
                identity: identity(TAG_CONFLICT_POLICY, 0, 0),
                source_scopes: alloc::vec![source],
                max_age_seconds: MAX_AGE_SECONDS,
                require_current_time: true,
                grouping:
                    neural_stream_memory_ir_policy_core::resolution::ConflictGrouping::ExplicitConflictIdentity,
                equivalence:
                    neural_stream_memory_ir_policy_core::resolution::ClaimEquivalence::ExactFamilyScopeAndContent,
                minimum_support:
                    neural_stream_memory_ir_policy_core::resolution::SupportCount::from_count(
                        minimum_support,
                    )?,
                counterexample_veto: true,
                resolver_capabilities: alloc::vec![
                    neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Resolve,
                    neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Reopen,
                ],
                abstain_on_equal_support: true,
                abstain_on_insufficient_support: true,
                reopen_on_evidence_retraction: true,
                reopen_on_support_invalidation: true,
                reopen_on_temporal_expiry: true,
                reopen_on_policy_drift: true,
                stable_ordering:
                    neural_stream_memory_ir_policy_core::resolution::StableOrdering::ClaimContentBlake3Ascending,
            },
        )?,
    )
}
