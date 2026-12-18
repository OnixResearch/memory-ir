const REENCODE: [super::support::Action; 3] = [
    super::support::Action::BlockNewRoutes,
    super::support::Action::ReencodeSources,
    super::support::Action::ReevaluateStore,
];

const RETIRE: [super::support::Action; 2] = [
    super::support::Action::BlockNewRoutes,
    super::support::Action::DisableStore,
];

// The exact current deployment, observing every source admitted at its
// encoded content, leaves the store unchanged in any observation order.
// r[verify parametric_memory.invalidation]
#[test]
fn an_exact_current_deployment_leaves_the_store_unchanged() -> super::support::TestResult {
    let store = super::support::store()?;
    let mut current = super::support::context(&store);
    assert_eq!(
        super::support::remediation(&store, &current)?,
        super::support::Remediation::Unchanged
    );
    current.dependencies.reverse();
    assert_eq!(
        super::support::remediation(&store, &current)?,
        super::support::Remediation::Unchanged
    );
    Ok(())
}

// Content drift in an encoded source blocks new reads and re-encodes every
// surviving source, each at its current content, then re-evaluates.
// r[verify parametric_memory.invalidation]
#[test]
fn content_drift_reencodes_every_surviving_source_at_current_content() -> super::support::TestResult
{
    let store = super::support::store()?;
    let mut current = super::support::context(&store);
    current.dependencies[0].content = super::support::identity(9);
    let plan = super::support::reencode(&store, &current)?;
    assert_eq!(plan.store(), super::support::identity(1));
    assert_eq!(
        plan.causes(),
        &[super::support::Cause::SourceContentDrift(
            super::support::artifact("source-a")?
        )]
    );
    assert_eq!(
        plan.sources(),
        &[
            super::support::source("source-a", 9)?,
            super::support::source("source-b", 4)?
        ]
    );
    assert_eq!(plan.actions(), REENCODE);
    current.dependencies[1].content = super::support::identity(8);
    let plan = super::support::reencode(&store, &current)?;
    assert_eq!(
        plan.causes(),
        &[
            super::support::Cause::SourceContentDrift(super::support::artifact("source-a")?),
            super::support::Cause::SourceContentDrift(super::support::artifact("source-b")?)
        ]
    );
    assert_eq!(
        plan.sources(),
        &[
            super::support::source("source-a", 9)?,
            super::support::source("source-b", 8)?
        ]
    );
    Ok(())
}

// An observed retraction or invalidation drops that source from the
// re-encoding, which keeps the other source, whichever of the two left.
// r[verify parametric_memory.invalidation]
#[test]
fn a_retracted_or_invalidated_source_is_dropped_from_the_reencoding() -> super::support::TestResult
{
    let store = super::support::store()?;
    for (index, kept) in [
        (0, super::support::source("source-b", 4)?),
        (1, super::support::source("source-a", 3)?),
    ] {
        let gone = store.bindings().sources[index].artifact.clone();
        let mut cases = Vec::new();
        for status in [
            super::support::Status::Retracted,
            super::support::Status::Invalidated,
        ] {
            let mut current = super::support::context(&store);
            current.dependencies[index].status = status;
            cases.push((
                current,
                vec![super::support::Cause::SourceNotAdmitted(gone.clone())],
            ));
        }
        let mut current = super::support::context(&store);
        current.dependencies[index].status = super::support::Status::Retracted;
        current.dependencies[index].content = super::support::identity(9);
        cases.push((
            current,
            vec![
                super::support::Cause::SourceNotAdmitted(gone.clone()),
                super::support::Cause::SourceContentDrift(gone.clone()),
            ],
        ));
        for (current, causes) in cases {
            let plan = super::support::reencode(&store, &current)?;
            assert_eq!(plan.causes(), causes.as_slice());
            assert_eq!(plan.sources(), std::slice::from_ref(&kept));
            assert_eq!(plan.actions(), REENCODE);
        }
    }
    Ok(())
}

// When every encoded source is observed retracted or invalidated, nothing is
// left to encode, so the store is retired: new reads are blocked and the
// store is disabled.
// r[verify parametric_memory.invalidation]
#[test]
fn losing_every_source_retires_the_store() -> super::support::TestResult {
    let store = super::support::store()?;
    let first = super::support::artifact("source-a")?;
    let second = super::support::artifact("source-b")?;
    let mut cases = Vec::new();
    let mut current = super::support::context(&store);
    current.dependencies[0].status = super::support::Status::Invalidated;
    current.dependencies[1].status = super::support::Status::Retracted;
    cases.push((
        current,
        vec![
            super::support::Cause::SourceNotAdmitted(first.clone()),
            super::support::Cause::SourceNotAdmitted(second.clone()),
        ],
    ));
    let mut current = super::support::context(&store);
    current.dependencies[0].status = super::support::Status::Retracted;
    current.dependencies[0].content = super::support::identity(9);
    current.dependencies[1].status = super::support::Status::Invalidated;
    cases.push((
        current,
        vec![
            super::support::Cause::SourceNotAdmitted(first.clone()),
            super::support::Cause::SourceNotAdmitted(second),
            super::support::Cause::SourceContentDrift(first),
        ],
    ));
    for (current, causes) in cases {
        let plan = super::support::retire(&store, &current)?;
        assert_eq!(plan.store(), super::support::identity(1));
        assert_eq!(plan.causes(), causes.as_slice());
        assert_eq!(plan.actions(), RETIRE);
    }
    Ok(())
}

// A source missing from the snapshot retires the store, as a missing source
// taints a parametric patch: a partial snapshot cannot say what a re-encoding
// should contain, even when every observed source is admitted unchanged or
// another source changed in a way re-encoding would answer.
// r[verify parametric_memory.invalidation]
#[test]
fn a_source_missing_from_the_snapshot_retires_the_store() -> super::support::TestResult {
    let store = super::support::store()?;
    let first = super::support::artifact("source-a")?;
    let second = super::support::artifact("source-b")?;
    let mut cases = Vec::new();
    for (index, gone) in [(0, first.clone()), (1, second.clone())] {
        let mut current = super::support::context(&store);
        current.dependencies.remove(index);
        cases.push((current, vec![super::support::Cause::MissingSource(gone)]));
    }
    let mut current = super::support::context(&store);
    current.dependencies[1].content = super::support::identity(9);
    current.dependencies.remove(0);
    cases.push((
        current,
        vec![
            super::support::Cause::MissingSource(first.clone()),
            super::support::Cause::SourceContentDrift(second.clone()),
        ],
    ));
    let mut current = super::support::context(&store);
    current.dependencies.clear();
    cases.push((
        current,
        vec![
            super::support::Cause::MissingSource(first),
            super::support::Cause::MissingSource(second.clone()),
        ],
    ));
    for (current, causes) in cases {
        let plan = super::support::retire(&store, &current)?;
        assert_eq!(plan.store(), super::support::identity(1));
        assert_eq!(plan.causes(), causes.as_slice());
        assert_eq!(plan.actions(), RETIRE);
    }
    let mut input = super::support::draft()?;
    input.sources.push(super::support::source("source-c", 5)?);
    let wide = super::support::admit(input)?;
    let mut current = super::support::context(&wide);
    current.dependencies.truncate(1);
    assert_eq!(
        super::support::retire(&wide, &current)?.causes(),
        &[
            super::support::Cause::MissingSource(second),
            super::support::Cause::MissingSource(super::support::artifact("source-c")?)
        ]
    );
    Ok(())
}

// A changed reader, encoder, retriever, or policy retires the store, even when
// a source drifted as well: re-encoding with the bound components cannot make
// a store the current deployment reads.
// r[verify parametric_memory.invalidation]
#[test]
fn component_or_policy_drift_retires_the_store() -> super::support::TestResult {
    let store = super::support::store()?;
    let changed = super::support::identity(90);
    let drift = super::support::Cause::SourceContentDrift(super::support::artifact("source-a")?);
    for index in 0..4 {
        let mut current = super::support::context(&store);
        let cause = match index {
            0 => {
                current.reader =
                    neural_stream_memory_ir_core::patch::ModelIdentity::from_content(changed);
                super::support::Cause::ReaderDrift
            }
            1 => {
                current.encoder = changed;
                super::support::Cause::EncoderDrift
            }
            2 => {
                current.retriever = changed;
                super::support::Cause::RetrieverDrift
            }
            _ => {
                current.policy = changed;
                super::support::Cause::PolicyDrift
            }
        };
        let plan = super::support::retire(&store, &current)?;
        assert_eq!(plan.causes(), std::slice::from_ref(&cause));
        assert_eq!(plan.actions(), RETIRE);
        current.dependencies[0].content = super::support::identity(9);
        assert_eq!(
            super::support::retire(&store, &current)?.causes(),
            &[cause, drift.clone()]
        );
    }
    let mut current = super::support::context(&store);
    current.reader = neural_stream_memory_ir_core::patch::ModelIdentity::from_content(changed);
    current.encoder = changed;
    current.retriever = changed;
    current.policy = changed;
    assert_eq!(
        super::support::retire(&store, &current)?.causes(),
        &[
            super::support::Cause::ReaderDrift,
            super::support::Cause::EncoderDrift,
            super::support::Cause::RetrieverDrift,
            super::support::Cause::PolicyDrift
        ]
    );
    Ok(())
}

// Causes are canonical (deployment drift, then missing, unadmitted, and
// changed sources, each by artifact), kept sources are ordered by artifact,
// and neither depends on the order of the snapshot or of the draft's sources.
// r[verify parametric_memory.invalidation]
#[test]
fn plans_are_canonical_in_any_order() -> super::support::TestResult {
    let mut input = super::support::draft()?;
    input.sources = vec![
        super::support::source("source-d", 6)?,
        super::support::source("source-c", 5)?,
        super::support::source("source-b", 4)?,
        super::support::source("source-a", 3)?,
    ];
    let store = super::support::admit(input.clone())?;
    input.sources.reverse();
    let reordered = super::support::admit(input)?;
    let mut current = super::support::context(&store);
    current.dependencies[0].content = super::support::identity(9);
    current.dependencies[1].status = super::support::Status::Invalidated;
    current.dependencies[3].status = super::support::Status::Retracted;
    current.dependencies[3].content = super::support::identity(8);
    let plan = super::support::reencode(&store, &current)?;
    assert_eq!(
        plan.causes(),
        &[
            super::support::Cause::SourceNotAdmitted(super::support::artifact("source-b")?),
            super::support::Cause::SourceNotAdmitted(super::support::artifact("source-d")?),
            super::support::Cause::SourceContentDrift(super::support::artifact("source-a")?),
            super::support::Cause::SourceContentDrift(super::support::artifact("source-d")?)
        ]
    );
    assert_eq!(
        plan.sources(),
        &[
            super::support::source("source-a", 9)?,
            super::support::source("source-c", 5)?
        ]
    );
    let mut reversed = current.clone();
    reversed.dependencies.reverse();
    assert_eq!(super::support::reencode(&store, &reversed)?, plan);
    assert_eq!(super::support::reencode(&reordered, &reversed)?, plan);
    current.policy = super::support::identity(90);
    current.dependencies.remove(2);
    let plan = super::support::retire(&store, &current)?;
    assert_eq!(
        plan.causes(),
        &[
            super::support::Cause::PolicyDrift,
            super::support::Cause::MissingSource(super::support::artifact("source-c")?),
            super::support::Cause::SourceNotAdmitted(super::support::artifact("source-b")?),
            super::support::Cause::SourceNotAdmitted(super::support::artifact("source-d")?),
            super::support::Cause::SourceContentDrift(super::support::artifact("source-a")?),
            super::support::Cause::SourceContentDrift(super::support::artifact("source-d")?)
        ]
    );
    current.dependencies.reverse();
    assert_eq!(super::support::retire(&reordered, &current)?, plan);
    Ok(())
}

// An all-zero current identity or observed content is absent, not drift, and
// is refused under its own field name before any plan.
// r[verify parametric_memory.invalidation]
#[test]
fn absent_current_facts_are_refused_without_a_plan() -> super::support::TestResult {
    let store = super::support::store()?;
    let zero = super::support::identity(0);
    for index in 0..4 {
        let mut current = super::support::context(&store);
        let field = match index {
            0 => {
                current.reader =
                    neural_stream_memory_ir_core::patch::ModelIdentity::from_content(zero);
                "current.reader"
            }
            1 => {
                current.encoder = zero;
                "current.encoder"
            }
            2 => {
                current.retriever = zero;
                "current.retriever"
            }
            _ => {
                current.policy = zero;
                "current.policy"
            }
        };
        assert_eq!(
            neural_stream_memory_ir_core::latent::plan_store_remediation(&store, &current),
            Err(super::support::Failure::MissingIdentity(field))
        );
    }
    for index in [0, 1] {
        let mut current = super::support::context(&store);
        current.dependencies[index].content = zero;
        assert_eq!(
            neural_stream_memory_ir_core::latent::plan_store_remediation(&store, &current),
            Err(super::support::Failure::MissingIdentity(
                "observation.content"
            ))
        );
    }
    Ok(())
}

// A snapshot holds at most MAX_SOURCES observations, inclusive, observes each
// artifact once, and names only artifacts the store encodes.
// r[verify parametric_memory.invalidation]
#[test]
fn malformed_snapshots_are_refused_without_a_plan() -> super::support::TestResult {
    let store = super::support::store()?;
    let mut cases = Vec::new();
    for content in [3, 9] {
        let mut current = super::support::context(&store);
        current
            .dependencies
            .push(super::support::observation("source-a", content)?);
        cases.push((current, super::support::Failure::InvalidObservationSet));
    }
    let mut current = super::support::context(&store);
    current.dependencies[1].artifact = super::support::artifact("source-z")?;
    cases.push((current, super::support::Failure::UnexpectedObservation));
    let mut current = super::support::context(&store);
    current
        .dependencies
        .push(super::support::observation("source-z", 5)?);
    cases.push((current, super::support::Failure::UnexpectedObservation));
    for (current, expected) in cases {
        assert_eq!(
            neural_stream_memory_ir_core::latent::plan_store_remediation(&store, &current),
            Err(expected)
        );
    }
    let mut input = super::support::draft()?;
    input.sources = (0..neural_stream_memory_ir_core::latent::MAX_SOURCES)
        .map(|index| super::support::source(&format!("source-{index:04}"), 3))
        .collect::<super::support::TestResult<Vec<_>>>()?;
    let large = super::support::admit(input)?;
    let mut current = super::support::context(&large);
    assert_eq!(
        super::support::remediation(&large, &current)?,
        super::support::Remediation::Unchanged
    );
    current
        .dependencies
        .push(super::support::observation("source-over-bound", 3)?);
    assert_eq!(
        neural_stream_memory_ir_core::latent::plan_store_remediation(&large, &current),
        Err(super::support::Failure::InvalidObservationSet)
    );
    Ok(())
}

// Snapshot refusals keep a fixed precedence: current identities, then the
// snapshot size, then observed contents, then repeated artifacts, then
// artifacts outside the store, whatever the observation order.
// r[verify parametric_memory.invalidation]
#[test]
fn snapshot_refusals_keep_a_fixed_precedence() -> super::support::TestResult {
    let store = super::support::store()?;
    let over_bound = (0..=neural_stream_memory_ir_core::latent::MAX_SOURCES)
        .map(|index| super::support::observation(&format!("source-{index:04}"), 3))
        .collect::<super::support::TestResult<Vec<_>>>()?;
    let mut cases = Vec::new();
    let mut current = super::support::context(&store);
    current.policy = super::support::identity(0);
    current.dependencies = over_bound.clone();
    cases.push((
        current,
        super::support::Failure::MissingIdentity("current.policy"),
    ));
    let mut current = super::support::context(&store);
    current.dependencies = over_bound;
    current.dependencies[0].content = super::support::identity(0);
    cases.push((current, super::support::Failure::InvalidObservationSet));
    let mut current = super::support::context(&store);
    current.dependencies = vec![
        super::support::observation("source-a", 3)?,
        super::support::observation("source-a", 3)?,
        super::support::observation("source-b", 0)?,
    ];
    cases.push((
        current,
        super::support::Failure::MissingIdentity("observation.content"),
    ));
    let mut current = super::support::context(&store);
    current.dependencies = vec![
        super::support::observation("source-z", 5)?,
        super::support::observation("source-a", 3)?,
        super::support::observation("source-a", 3)?,
    ];
    cases.push((current, super::support::Failure::InvalidObservationSet));
    for (current, expected) in cases {
        let mut reversed = current.clone();
        reversed.dependencies.reverse();
        assert_eq!(
            neural_stream_memory_ir_core::latent::plan_store_remediation(&store, &current),
            Err(expected)
        );
        assert_eq!(
            neural_stream_memory_ir_core::latent::plan_store_remediation(&store, &reversed),
            Err(expected)
        );
    }
    Ok(())
}
