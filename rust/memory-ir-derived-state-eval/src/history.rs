//! Validated, index-based replay of a fixture's events.

/// Maximum artifacts in one scenario; every index also fits an identity.
pub(crate) const MAX_ARTIFACTS: usize = 256;
const MAX_CHECKPOINTS: usize = 64;
const MAX_QUERIES: usize = 64;
const MAX_EVENTS: usize = 1_024;
/// The conflict policy's own bound on the claims in one conflict, on a minimum
/// support, and on the supports and the counterexamples of one claim.
const POLICY_BOUND: usize = 64;

/// One dependency edge between artifact indices.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct Link {
    pub(crate) source: usize,
    pub(crate) target: usize,
    pub(crate) relation: neural_stream_memory_ir_planner_core::RelationKind,
    pub(crate) provenance: neural_stream_memory_ir_planner_core::EdgeProvenance,
}

/// History state after one checkpoint's events.
#[derive(Clone, Debug)]
pub(crate) struct Step {
    pub(crate) name: &'static str,
    /// Records introduced so far, including retracted ones.
    pub(crate) introduced: alloc::collections::BTreeSet<usize>,
    /// Records retracted so far.
    pub(crate) retracted: alloc::collections::BTreeSet<usize>,
    /// Current dependency edges.
    pub(crate) edges: alloc::collections::BTreeSet<Link>,
    /// Every artifact, sources before the artifacts that depend on them.
    pub(crate) order: alloc::vec::Vec<usize>,
    /// Records introduced at this checkpoint.
    pub(crate) introduced_now: alloc::collections::BTreeSet<usize>,
    /// Records retracted at this checkpoint.
    pub(crate) retracted_now: alloc::collections::BTreeSet<usize>,
    /// Targets of edges linked or unlinked at this checkpoint.
    pub(crate) relinked: alloc::collections::BTreeSet<usize>,
}

impl Step {
    pub(crate) fn is_present(&self, index: usize) -> bool {
        self.introduced.contains(&index) && !self.retracted.contains(&index)
    }
}

/// A scenario whose names, events, and edges have been validated.
pub(crate) struct History<'a> {
    pub(crate) scenario: &'a crate::fixture::Scenario,
    pub(crate) steps: alloc::vec::Vec<Step>,
    ids: alloc::collections::BTreeMap<&'static str, usize>,
}

impl<'a> History<'a> {
    pub(crate) fn build(scenario: &'a crate::fixture::Scenario) -> Result<Self, crate::Error> {
        validate_shape(scenario)?;
        let ids = artifact_ids(scenario)?;
        let mut history = Self {
            scenario,
            steps: alloc::vec::Vec::with_capacity(scenario.checkpoints.len()),
            ids,
        };
        validate_queries(&history)?;
        validate_checkpoint_names(scenario)?;
        let mut state = Step {
            name: "",
            introduced: alloc::collections::BTreeSet::new(),
            retracted: alloc::collections::BTreeSet::new(),
            edges: alloc::collections::BTreeSet::new(),
            order: alloc::vec::Vec::new(),
            introduced_now: alloc::collections::BTreeSet::new(),
            retracted_now: alloc::collections::BTreeSet::new(),
            relinked: alloc::collections::BTreeSet::new(),
        };
        for (position, checkpoint) in scenario.checkpoints.iter().enumerate() {
            state.name = checkpoint.name;
            state.introduced_now.clear();
            state.retracted_now.clear();
            state.relinked.clear();
            for event in checkpoint.events {
                history.apply(&mut state, *event, position == 0)?;
            }
            state.order = topological_order(scenario.artifacts.len(), &state.edges).ok_or(
                crate::Error::Cycle {
                    checkpoint: checkpoint.name,
                },
            )?;
            if position == 0 {
                history.validate_resolutions(&state)?;
            }
            history.validate_claim_evidence(&state)?;
            history.validate_provenance(&state)?;
            history.steps.push(state.clone());
        }
        Ok(history)
    }

    pub(crate) fn artifact(&self, index: usize) -> &'static crate::fixture::Artifact {
        &self.scenario.artifacts[index]
    }

    pub(crate) fn index(&self, id: &str) -> Result<usize, crate::Error> {
        self.ids
            .get(id)
            .copied()
            .ok_or(crate::Error::Unknown { name: "artifact" })
    }

    /// Every artifact whose key is `key`, in index order.
    pub(crate) fn holders_of(&self, key: &str) -> alloc::vec::Vec<usize> {
        self.scenario
            .artifacts
            .iter()
            .enumerate()
            .filter(|(_, artifact)| artifact.key == key)
            .map(|(index, _)| index)
            .collect()
    }

    fn lookup(&self, id: &'static str) -> Result<usize, crate::Error> {
        self.ids
            .get(id)
            .copied()
            .ok_or(crate::Error::Unknown { name: id })
    }

    fn record(&self, id: &'static str) -> Result<usize, crate::Error> {
        let index = self.lookup(id)?;
        if !matches!(self.artifact(index).kind, crate::fixture::Kind::Record(_)) {
            return Err(crate::Error::NotARecord { artifact: id });
        }
        Ok(index)
    }

    fn apply(
        &self,
        state: &mut Step,
        event: crate::fixture::Event,
        is_first: bool,
    ) -> Result<(), crate::Error> {
        match event {
            crate::fixture::Event::Introduce(id) => {
                let index = self.record(id)?;
                if !state.introduced.insert(index) {
                    return Err(crate::Error::RecordLifecycle { artifact: id });
                }
                state.introduced_now.insert(index);
            }
            crate::fixture::Event::Retract(id) => {
                let index = self.record(id)?;
                if !state.introduced.contains(&index) || !state.retracted.insert(index) {
                    return Err(crate::Error::RecordLifecycle { artifact: id });
                }
                state.retracted_now.insert(index);
            }
            crate::fixture::Event::Link(edge) => {
                let link = self.link(state, edge, is_first)?;
                let is_repeated = state.edges.iter().any(|existing| {
                    existing.source == link.source
                        && existing.target == link.target
                        && existing.relation == link.relation
                });
                if is_repeated {
                    return Err(edge_lifecycle(edge));
                }
                state.edges.insert(link);
                state.relinked.insert(link.target);
            }
            crate::fixture::Event::Unlink(edge) => {
                let link = self.link(state, edge, false)?;
                if !state.edges.remove(&link) {
                    return Err(edge_lifecycle(edge));
                }
                state.relinked.insert(link.target);
            }
        }
        Ok(())
    }

    /// Resolve and check one edge named by a link or unlink event.
    fn link(
        &self,
        state: &Step,
        edge: crate::fixture::Edge,
        may_feed_resolution: bool,
    ) -> Result<Link, crate::Error> {
        let source = self.lookup(edge.source)?;
        let target = self.lookup(edge.target)?;
        if source == target {
            return Err(edge_lifecycle(edge));
        }
        for endpoint in [source, target] {
            let is_record = matches!(
                self.artifact(endpoint).kind,
                crate::fixture::Kind::Record(_)
            );
            if is_record && !state.introduced.contains(&endpoint) {
                return Err(edge_lifecycle(edge));
            }
        }
        let source_kind = self.artifact(source).kind;
        let target_kind = self.artifact(target).kind;
        if matches!(source_kind, crate::fixture::Kind::Computed(_))
            && !matches!(target_kind, crate::fixture::Kind::Computed(_))
        {
            return Err(crate::Error::ComputedInput {
                artifact: edge.source,
            });
        }
        if target_kind == crate::fixture::Kind::Resolution {
            let is_claim_input = edge.relation
                == neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom
                && is_claim(self.artifact(source));
            if !may_feed_resolution || !is_claim_input {
                return Err(crate::Error::Resolution {
                    artifact: edge.target,
                });
            }
        }
        Ok(Link {
            source,
            target,
            relation: edge.relation,
            provenance: edge.provenance,
        })
    }

    /// Every resolution must satisfy the conflict policy before replay.
    fn validate_resolutions(&self, state: &Step) -> Result<(), crate::Error> {
        for (index, artifact) in self.scenario.artifacts.iter().enumerate() {
            if artifact.kind != crate::fixture::Kind::Resolution {
                continue;
            }
            let claims: alloc::vec::Vec<usize> = state
                .edges
                .iter()
                .filter(|edge| edge.target == index)
                .map(|edge| edge.source)
                .collect();
            let first_support = claims
                .first()
                .map(|claim| self.artifact(*claim).minimum_support);
            let is_support_shared = first_support.is_some_and(|minimum| {
                minimum > 0
                    && usize::from(minimum) <= POLICY_BOUND
                    && claims
                        .iter()
                        .all(|claim| self.artifact(*claim).minimum_support == minimum)
            });
            let is_count_valid = claims.len() >= 2 && claims.len() <= POLICY_BOUND;
            if !is_count_valid || !is_support_shared || artifact.minimum_support != 0 {
                return Err(crate::Error::Resolution {
                    artifact: artifact.id,
                });
            }
        }
        Ok(())
    }

    /// Gathering along the derivation reads every stored artifact with every
    /// edge into it, and the query core refuses more than its bound of edges
    /// into one record. A computed state is never stored, so never read.
    fn validate_provenance(&self, state: &Step) -> Result<(), crate::Error> {
        let mut incoming = alloc::vec![0_usize; self.scenario.artifacts.len()];
        for edge in &state.edges {
            incoming[edge.target] = incoming[edge.target].saturating_add(1);
        }
        let is_bounded = incoming.iter().enumerate().all(|(index, count)| {
            matches!(self.artifact(index).kind, crate::fixture::Kind::Computed(_))
                || *count <= neural_stream_memory_ir_query_core::query::MAX_PROVENANCE_EDGES
        });
        if !is_bounded {
            return Err(crate::Error::TooLarge {
                resource: "provenance edges",
            });
        }
        Ok(())
    }

    /// The conflict policy refuses a claim with more supports or
    /// counterexamples than its bound, or with one source on both sides.
    fn validate_claim_evidence(&self, state: &Step) -> Result<(), crate::Error> {
        for (index, artifact) in self.scenario.artifacts.iter().enumerate() {
            if artifact.kind != crate::fixture::Kind::Resolution {
                continue;
            }
            for claim in crate::rules::sources(
                &state.edges,
                index,
                neural_stream_memory_ir_planner_core::RelationKind::DerivedFrom,
            ) {
                let supports: alloc::collections::BTreeSet<usize> = crate::rules::sources(
                    &state.edges,
                    claim,
                    neural_stream_memory_ir_planner_core::RelationKind::Supports,
                )
                .collect();
                let counterexamples: alloc::collections::BTreeSet<usize> = crate::rules::sources(
                    &state.edges,
                    claim,
                    neural_stream_memory_ir_planner_core::RelationKind::Contradicts,
                )
                .collect();
                let is_bounded =
                    supports.len() <= POLICY_BOUND && counterexamples.len() <= POLICY_BOUND;
                if !is_bounded || !supports.is_disjoint(&counterexamples) {
                    return Err(crate::Error::Resolution {
                        artifact: artifact.id,
                    });
                }
            }
        }
        Ok(())
    }
}

fn validate_shape(scenario: &crate::fixture::Scenario) -> Result<(), crate::Error> {
    if scenario.artifacts.is_empty()
        || scenario.checkpoints.is_empty()
        || scenario.queries.is_empty()
    {
        return Err(crate::Error::EmptyScenario);
    }
    let event_count: usize = scenario
        .checkpoints
        .iter()
        .map(|checkpoint| checkpoint.events.len())
        .sum();
    let bounds = [
        ("artifacts", scenario.artifacts.len(), MAX_ARTIFACTS),
        ("checkpoints", scenario.checkpoints.len(), MAX_CHECKPOINTS),
        ("queries", scenario.queries.len(), MAX_QUERIES),
        ("events", event_count, MAX_EVENTS),
    ];
    for (resource, observed, limit) in bounds {
        if observed > limit {
            return Err(crate::Error::TooLarge { resource });
        }
    }
    require_text("scenario.name", scenario.name)
}

fn artifact_ids(
    scenario: &crate::fixture::Scenario,
) -> Result<alloc::collections::BTreeMap<&'static str, usize>, crate::Error> {
    let mut ids = alloc::collections::BTreeMap::new();
    for (index, artifact) in scenario.artifacts.iter().enumerate() {
        require_text("artifact.id", artifact.id)?;
        require_text("artifact.key", artifact.key)?;
        if let Some(value) = artifact.kind.stated_value() {
            require_text("artifact.value", value)?;
        }
        if ids.insert(artifact.id, index).is_some() {
            return Err(crate::Error::Duplicate { name: artifact.id });
        }
    }
    Ok(ids)
}

fn validate_queries(history: &History<'_>) -> Result<(), crate::Error> {
    let mut names = alloc::collections::BTreeSet::new();
    for query in history.scenario.queries {
        require_text("query.name", query.name)?;
        require_text("query.key", query.key)?;
        if !names.insert(query.name) {
            return Err(crate::Error::Duplicate { name: query.name });
        }
        if history.holders_of(query.key).is_empty() {
            return Err(crate::Error::Unknown { name: query.key });
        }
        if query.families.is_empty() {
            return Err(crate::Error::EmptyFamilies { query: query.name });
        }
        let mut families = alloc::collections::BTreeSet::new();
        if !query.families.iter().all(|family| families.insert(*family)) {
            return Err(crate::Error::Duplicate { name: query.name });
        }
    }
    Ok(())
}

fn validate_checkpoint_names(scenario: &crate::fixture::Scenario) -> Result<(), crate::Error> {
    let mut names = alloc::collections::BTreeSet::new();
    for checkpoint in scenario.checkpoints {
        require_text("checkpoint.name", checkpoint.name)?;
        if !names.insert(checkpoint.name) {
            return Err(crate::Error::Duplicate {
                name: checkpoint.name,
            });
        }
    }
    Ok(())
}

fn require_text(field: &'static str, value: &str) -> Result<(), crate::Error> {
    if value.is_empty() {
        return Err(crate::Error::EmptyText { field });
    }
    Ok(())
}

fn is_claim(artifact: &crate::fixture::Artifact) -> bool {
    let is_claim_family = matches!(
        artifact.family,
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim
            | neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::VerifiedClaim
    );
    is_claim_family && matches!(artifact.kind, crate::fixture::Kind::Record(_))
}

const fn edge_lifecycle(edge: crate::fixture::Edge) -> crate::Error {
    crate::Error::EdgeLifecycle {
        source: edge.source,
        target: edge.target,
    }
}

/// Kahn's algorithm with the smallest ready index first, so the order is
/// deterministic. `None` means the edges cycle.
fn topological_order(
    count: usize,
    edges: &alloc::collections::BTreeSet<Link>,
) -> Option<alloc::vec::Vec<usize>> {
    let mut indegree = alloc::vec![0_usize; count];
    for edge in edges {
        indegree[edge.target] = indegree[edge.target].saturating_add(1);
    }
    let mut ready: alloc::collections::BTreeSet<usize> =
        (0..count).filter(|index| indegree[*index] == 0).collect();
    let mut order = alloc::vec::Vec::with_capacity(count);
    while let Some(index) = ready.pop_first() {
        order.push(index);
        for edge in edges.iter().filter(|edge| edge.source == index) {
            indegree[edge.target] = indegree[edge.target].saturating_sub(1);
            if indegree[edge.target] == 0 {
                ready.insert(edge.target);
            }
        }
    }
    (order.len() == count).then_some(order)
}
