//! Provenance read for a page: one entry per returned record, bound to the
//! page's epoch, each carrying exactly the recorded edges into that record.

use neural_stream_memory_ir_planner_core::{DependencyEdge, EdgeProvenance, RelationKind};
use neural_stream_memory_ir_query_core::query::{
    plan, provenance, scan, Binding, Continuation, Error, Field, Page, Plan, Provenance,
    MAX_PROVENANCE_EDGES,
};

fn id(name: &str) -> Result<neural_stream_memory_ir_contracts_core::ArtifactId, &'static str> {
    neural_stream_memory_ir_contracts_core::ArtifactId::parse(name)
        .map_err(|_error| "artifact id must validate")
}

fn edge(
    source: &str,
    target: &str,
    relation: RelationKind,
    provenance: EdgeProvenance,
) -> Result<DependencyEdge, &'static str> {
    Ok(DependencyEdge {
        source: id(source)?,
        target: id(target)?,
        relation,
        provenance,
    })
}

/// A plan that requests provenance, and its first page: `evidence-a`, then
/// `episode-b`.
fn requested() -> Result<(Plan, Page), &'static str> {
    let mut request = super::support::request()?;
    request.filters.fields.push(Field::Provenance);
    request.authority.allowed_fields.push(Field::Provenance);
    let planned = plan(request, super::support::policy()).map_err(|_error| "query must plan")?;
    let mut records = super::support::records()?;
    for record in &mut records {
        record.available_fields.push(Field::Provenance);
    }
    let page = scan(&planned, records).map_err(|_error| "scan must succeed")?;
    assert_eq!(page.records[0].artifact_id, id("evidence-a")?);
    assert_eq!(page.records[1].artifact_id, id("episode-b")?);
    Ok((planned, page))
}

/// The leaf `evidence-a`, and `episode-b` with a declared input and an
/// inferred support, listed out of canonical order.
fn read() -> Result<Vec<Provenance>, &'static str> {
    Ok(vec![
        Provenance {
            artifact_id: id("evidence-a")?,
            edges: Vec::new(),
        },
        Provenance {
            artifact_id: id("episode-b")?,
            edges: vec![
                edge(
                    "evidence-a",
                    "episode-b",
                    RelationKind::DerivedFrom,
                    EdgeProvenance::Declared,
                )?,
                edge(
                    "episode-c",
                    "episode-b",
                    RelationKind::Supports,
                    EdgeProvenance::Inferred,
                )?,
            ],
        },
    ])
}

// r[verify memory_query.planner]
#[test]
fn provenance_returns_each_records_edges_in_canonical_order() -> super::support::TestResult {
    let (planned, page) = requested()?;
    let returned = provenance(&planned, &page, &page.binding, read()?)
        .map_err(|_error| "provenance must validate")?;
    assert_eq!(
        returned,
        [
            Provenance {
                artifact_id: id("evidence-a")?,
                edges: Vec::new(),
            },
            Provenance {
                artifact_id: id("episode-b")?,
                edges: vec![
                    edge(
                        "episode-c",
                        "episode-b",
                        RelationKind::Supports,
                        EdgeProvenance::Inferred,
                    )?,
                    edge(
                        "evidence-a",
                        "episode-b",
                        RelationKind::DerivedFrom,
                        EdgeProvenance::Declared,
                    )?,
                ],
            },
        ]
    );
    Ok(())
}

// r[verify memory_query.planner]
#[test]
fn provenance_is_refused_unless_the_plan_requests_it() -> super::support::TestResult {
    let (planned, page) = requested()?;
    let mut unrequested = planned.clone();
    unrequested
        .filters
        .fields
        .retain(|field| *field != Field::Provenance);
    let binding = Binding::from_plan(&unrequested);
    let mut unrequested_page = page;
    unrequested_page.binding = binding.clone();
    assert_eq!(
        provenance(&unrequested, &unrequested_page, &binding, read()?),
        Err(Error::ProvenanceNotRequested)
    );
    Ok(())
}

// r[verify memory_query.snapshot]
#[test]
fn provenance_binds_the_page_and_the_queried_epoch() -> super::support::TestResult {
    let (planned, page) = requested()?;

    // The read comes from another epoch.
    let mut other_epoch = page.binding.clone();
    other_epoch.epoch = super::support::epoch(9);
    assert_eq!(
        provenance(&planned, &page, &other_epoch, read()?),
        Err(Error::StaleProvenance)
    );

    // The read is bound to this plan, but the page comes from another plan: one
    // with a continuation boundary.
    let mut other_page = page.clone();
    other_page.binding.boundary_artifact_id = Some(id("evidence-a")?);
    assert_eq!(
        provenance(&planned, &other_page, &page.binding, read()?),
        Err(Error::StaleProvenance)
    );

    // The page and its read agree with each other, but both come from another
    // epoch: the plan, not the page, anchors the binding.
    let mut foreign = page.clone();
    foreign.binding.epoch = super::support::epoch(9);
    assert_eq!(
        provenance(&planned, &foreign, &foreign.binding, read()?),
        Err(Error::StaleProvenance)
    );
    Ok(())
}

/// Validate the read for `page` under `plan`, with the page and the read both
/// carrying the plan's own binding.
fn read_bound_to(plan: &Plan, page: &Page) -> Result<Result<Vec<Provenance>, Error>, &'static str> {
    let binding = Binding::from_plan(plan);
    let mut bound = page.clone();
    bound.binding = binding.clone();
    Ok(provenance(plan, &bound, &binding, read()?))
}

// A provenance read cannot be bound to an absent identity: a plan whose epoch,
// policy, filters, ordering, or prior boundary is the all-zero digest is
// refused, even when the page and the read carry that same binding.
// r[verify memory_query.snapshot]
#[test]
fn provenance_refuses_a_plan_that_binds_an_absent_identity() -> super::support::TestResult {
    let (planned, page) = requested()?;
    assert_eq!(
        read_bound_to(&planned, &page)?.map(|returned| returned.len()),
        Ok(2)
    );

    for adjust in [
        (|plan: &mut Plan| plan.epoch = super::support::epoch(0)) as fn(&mut Plan),
        |plan: &mut Plan| plan.policy_identity = super::support::identity(0),
        |plan: &mut Plan| plan.filters.identity = super::support::identity(0),
        |plan: &mut Plan| plan.ordering_identity = super::support::identity(0),
    ] {
        let mut altered = planned.clone();
        adjust(&mut altered);
        assert_eq!(read_bound_to(&altered, &page)?, Err(Error::MissingIdentity));
    }

    // A present prior boundary validates; an absent one is refused.
    for (boundary, expected) in [(9, Ok(2)), (0, Err(Error::MissingIdentity))] {
        let mut continued = planned.clone();
        continued.continuation = Some(Continuation {
            identity: super::support::identity(50),
            epoch: continued.epoch,
            policy_identity: continued.policy_identity,
            filters_identity: continued.filters.identity,
            ordering_identity: continued.ordering_identity,
            last_content_identity: super::support::identity(boundary),
            last_artifact_id: id("page-boundary")?,
        });
        assert_eq!(
            read_bound_to(&continued, &page)?.map(|returned| returned.len()),
            expected
        );
    }

    // The absent identity is reported before the page's foreign binding.
    let mut unbound = planned;
    unbound.epoch = super::support::epoch(0);
    assert_eq!(
        provenance(&unbound, &page, &page.binding, read()?),
        Err(Error::MissingIdentity)
    );
    Ok(())
}

// r[verify memory_query.planner]
#[test]
fn provenance_names_exactly_the_returned_records_in_page_order() -> super::support::TestResult {
    let (planned, page) = requested()?;

    let mut missing = read()?;
    missing.pop();
    assert_eq!(
        provenance(&planned, &page, &page.binding, missing),
        Err(Error::ProvenanceMismatch)
    );

    let mut reordered = read()?;
    reordered.reverse();
    assert_eq!(
        provenance(&planned, &page, &page.binding, reordered),
        Err(Error::ProvenanceMismatch)
    );

    let mut extra = read()?;
    extra.push(Provenance {
        artifact_id: id("episode-c")?,
        edges: Vec::new(),
    });
    assert_eq!(
        provenance(&planned, &page, &page.binding, extra),
        Err(Error::ProvenanceMismatch)
    );

    // Every position is checked, not only the first.
    let mut substituted = read()?;
    substituted[1] = Provenance {
        artifact_id: id("episode-c")?,
        edges: Vec::new(),
    };
    assert_eq!(
        provenance(&planned, &page, &page.binding, substituted),
        Err(Error::ProvenanceMismatch)
    );
    Ok(())
}

// A page names each record once: a hand-built page that repeats a record is
// refused whatever the read carries, so the result cannot depend on the order
// of the read's entries for it.
// r[verify memory_query.planner]
#[test]
fn provenance_refuses_a_page_that_names_a_record_twice() -> super::support::TestResult {
    let (planned, page) = requested()?;
    let entry = |target: &str, sources: &[&str]| -> Result<Provenance, &'static str> {
        Ok(Provenance {
            artifact_id: id(target)?,
            edges: sources
                .iter()
                .map(|source| {
                    edge(
                        source,
                        target,
                        RelationKind::Supports,
                        EdgeProvenance::Declared,
                    )
                })
                .collect::<Result<_, _>>()?,
        })
    };

    // `evidence-a` twice, with reads that differ per entry, in both orders,
    // and with identical reads.
    let mut repeated = page.clone();
    repeated.records[1] = repeated.records[0].clone();
    for observed in [
        vec![
            entry("evidence-a", &["episode-b"])?,
            entry("evidence-a", &["episode-c"])?,
        ],
        vec![
            entry("evidence-a", &["episode-c"])?,
            entry("evidence-a", &["episode-b"])?,
        ],
        vec![entry("evidence-a", &[])?, entry("evidence-a", &[])?],
    ] {
        assert_eq!(
            provenance(&planned, &repeated, &page.binding, observed),
            Err(Error::DuplicateRecord)
        );
    }

    // A repeat that is not adjacent, and one of a later record.
    for name in ["evidence-a", "episode-b"] {
        let mut extended = page.clone();
        let again = extended
            .records
            .iter()
            .find(|record| record.artifact_id.as_str() == name)
            .cloned()
            .ok_or("fixture record")?;
        extended.records.push(again);
        let mut observed = read()?;
        observed.push(entry(name, &[])?);
        assert_eq!(
            provenance(&planned, &extended, &page.binding, observed),
            Err(Error::DuplicateRecord)
        );
    }

    // The repeat is reported after a foreign binding and before a read that
    // does not name the page.
    let mut foreign = repeated.clone();
    foreign.binding.epoch = super::support::epoch(9);
    assert_eq!(
        provenance(&planned, &foreign, &foreign.binding, read()?),
        Err(Error::StaleProvenance)
    );
    assert_eq!(
        provenance(&planned, &repeated, &page.binding, read()?),
        Err(Error::DuplicateRecord)
    );

    // Control: the page of distinct records validates.
    assert_eq!(
        provenance(&planned, &page, &page.binding, read()?).map(|returned| returned.len()),
        Ok(2)
    );
    Ok(())
}
// A provenance read is bound to the plan's continuation too: a plan whose
// continuation names no identity or binds another epoch, policy, filters, or
// ordering is refused, even when the page and the read carry its binding.
// r[verify memory_query.snapshot]
#[test]
fn provenance_refuses_a_continuation_bound_to_another_query() -> super::support::TestResult {
    let (planned, first) = requested()?;
    let draft = first
        .continuation
        .clone()
        .ok_or("the first page must continue")?;
    let mut records = super::support::records()?;
    for record in &mut records {
        record.available_fields.push(Field::Provenance);
    }
    let entries = || -> Result<Vec<Provenance>, &'static str> {
        Ok(vec![Provenance {
            artifact_id: id("episode-c")?,
            edges: Vec::new(),
        }])
    };

    // Control: the plan resumed after its own first page validates the read
    // for its second page.
    let mut continued = planned.clone();
    continued.continuation = Some(super::support::continuation(draft.clone()));
    let second = scan(&continued, records).map_err(|_error| "resumed scan must succeed")?;
    assert_eq!(
        provenance(&continued, &second, &second.binding, entries()?).map(|returned| returned.len()),
        Ok(1)
    );

    // Epoch 2's continuation in an epoch-7 plan, with the page and the read
    // bound to that plan.
    let mut foreign = continued.clone();
    foreign.epoch = super::support::epoch(7);
    let binding = Binding::from_plan(&foreign);
    let mut bound = second.clone();
    bound.binding = binding.clone();
    assert_eq!(
        provenance(&foreign, &bound, &binding, entries()?),
        Err(Error::StaleContinuation)
    );

    // A continuation bound to other filters, ordering, or policy, or naming no
    // identity; the plan's own binding, and so the page's, is unchanged.
    for adjust in [
        (|boundary: &mut Continuation| boundary.filters_identity = super::support::identity(77))
            as fn(&mut Continuation),
        |boundary: &mut Continuation| boundary.ordering_identity = super::support::identity(78),
        |boundary: &mut Continuation| boundary.policy_identity = super::support::identity(79),
        |boundary: &mut Continuation| boundary.identity = super::support::identity(0),
    ] {
        let mut stale = continued.clone();
        if let Some(boundary) = stale.continuation.as_mut() {
            adjust(boundary);
        }
        assert_eq!(Binding::from_plan(&stale), second.binding);
        assert_eq!(
            provenance(&stale, &second, &second.binding, entries()?),
            Err(Error::StaleContinuation)
        );
    }

    // The continuation is checked after the request for provenance and the
    // absent identities, and before the page's binding.
    let mut unrequested = foreign.clone();
    unrequested
        .filters
        .fields
        .retain(|field| *field != Field::Provenance);
    assert_eq!(
        provenance(&unrequested, &bound, &binding, entries()?),
        Err(Error::ProvenanceNotRequested)
    );
    let mut unbound = foreign.clone();
    unbound.epoch = super::support::epoch(0);
    assert_eq!(
        provenance(&unbound, &bound, &binding, entries()?),
        Err(Error::MissingIdentity)
    );
    assert_eq!(
        provenance(&foreign, &first, &first.binding, read()?),
        Err(Error::StaleContinuation)
    );
    Ok(())
}

// r[verify memory_query.planner]
#[test]
fn provenance_edges_end_at_their_record_once() -> super::support::TestResult {
    let (planned, page) = requested()?;
    let refuse = |edges: Vec<DependencyEdge>| -> Result<(), &'static str> {
        let mut observed = read()?;
        observed[1].edges = edges;
        assert_eq!(
            provenance(&planned, &page, &page.binding, observed),
            Err(Error::InvalidProvenance)
        );
        Ok(())
    };

    // An edge into another record.
    refuse(vec![edge(
        "evidence-a",
        "episode-c",
        RelationKind::DerivedFrom,
        EdgeProvenance::Declared,
    )?])?;
    // An edge from the record to itself.
    refuse(vec![edge(
        "episode-b",
        "episode-b",
        RelationKind::Supports,
        EdgeProvenance::Declared,
    )?])?;
    // The same edge twice.
    let repeated = edge(
        "evidence-a",
        "episode-b",
        RelationKind::DerivedFrom,
        EdgeProvenance::Declared,
    )?;
    refuse(vec![repeated.clone(), repeated])?;

    // Edges from one source that differ in relation or in how they entered the
    // graph are distinct, as they are to the planner.
    let mut distinct = read()?;
    distinct[1].edges.extend([
        edge(
            "evidence-a",
            "episode-b",
            RelationKind::Supports,
            EdgeProvenance::Inferred,
        )?,
        edge(
            "evidence-a",
            "episode-b",
            RelationKind::DerivedFrom,
            EdgeProvenance::Inferred,
        )?,
    ]);
    let returned = provenance(&planned, &page, &page.binding, distinct)
        .map_err(|_error| "distinct edges must validate")?;
    assert_eq!(returned[1].edges.len(), 4);
    Ok(())
}

// r[verify memory_query.planner]
#[test]
fn provenance_edges_per_record_are_bounded() -> super::support::TestResult {
    let (planned, page) = requested()?;
    let edges = |target: &str, count: usize| -> Result<Vec<DependencyEdge>, &'static str> {
        (0..count)
            .map(|index| {
                edge(
                    &format!("source-{index:03}"),
                    target,
                    RelationKind::Supports,
                    EdgeProvenance::Declared,
                )
            })
            .collect()
    };
    let with = |first: usize, second: usize| -> Result<Vec<Provenance>, &'static str> {
        let mut observed = read()?;
        observed[0].edges = edges("evidence-a", first)?;
        observed[1].edges = edges("episode-b", second)?;
        Ok(observed)
    };
    assert_eq!(MAX_PROVENANCE_EDGES, 256);
    // The bound is per record: two records at the bound pass together.
    let accepted = provenance(&planned, &page, &page.binding, with(256, 256)?)
        .map_err(|_error| "256 edges per record must validate")?;
    assert_eq!(accepted[0].edges.len() + accepted[1].edges.len(), 512);
    assert_eq!(
        provenance(&planned, &page, &page.binding, with(0, 257)?),
        Err(Error::ProvenanceLimitExceeded)
    );
    Ok(())
}
