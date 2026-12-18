fn reencode_error(
    error: neural_stream_memory_ir_core::latent::ReencodeError,
) -> Result<super::support::Store, super::support::Failure> {
    Err(super::support::Failure::Reencode(error))
}

fn admit_reencoded(
    previous: &super::support::Store,
    input: super::support::Draft,
) -> super::support::TestResult<super::support::Store> {
    neural_stream_memory_ir_core::latent::admit_reencoded(previous, input)
        .map_err(|error| format!("{error:?}"))
}

// A draft naming its predecessor, with a new identity, epoch, and evaluation
// report, the plan's sources in any order, and the same components and policy
// is admitted against that predecessor and answers the plan, and the facts
// that planned it find the new store current.
// r[verify parametric_memory.invalidation]
#[test]
fn a_reencoding_is_admitted_and_answers_its_plan() -> super::support::TestResult {
    let store = super::support::store()?;
    let mut current = super::support::context(&store);
    current.dependencies[0].content = super::support::identity(9);
    let plan = super::support::reencode(&store, &current)?;
    let input = super::support::reencoded_draft(&store, &plan);
    let reencoded = admit_reencoded(&store, input.clone())?;
    assert_eq!(reencoded.bindings(), &input);
    assert_eq!(plan.accepts(&reencoded), Ok(()));
    assert_eq!(
        super::support::remediation(&reencoded, &current)?,
        super::support::Remediation::Unchanged
    );
    let mut reversed = input;
    reversed.sources.reverse();
    assert_eq!(admit_reencoded(&store, reversed)?, reencoded);
    let mut current = super::support::context(&store);
    current.dependencies[1].status = super::support::Status::Retracted;
    let plan = super::support::reencode(&store, &current)?;
    let input = super::support::reencoded_draft(&store, &plan);
    assert_eq!(input.sources, vec![super::support::source("source-a", 3)?]);
    let reencoded = admit_reencoded(&store, input.clone())?;
    assert_eq!(reencoded.bindings(), &input);
    assert_eq!(plan.accepts(&reencoded), Ok(()));
    Ok(())
}

// Admitting a re-encoding reads only its own manifest and its predecessor's,
// never current facts: once accepted as the answer to its predecessor's plan,
// it is admitted again from its own manifest however its predecessor's sources
// change later, while a later plan whose sources differ does not accept it.
// r[verify parametric_memory.invalidation]
#[test]
fn a_reencoded_store_is_admitted_again_from_its_own_manifest() -> super::support::TestResult {
    let store = super::support::store()?;
    let mut current = super::support::context(&store);
    current.dependencies[0].content = super::support::identity(9);
    current.dependencies[1].status = super::support::Status::Retracted;
    let plan = super::support::reencode(&store, &current)?;
    let reencoded = admit_reencoded(&store, super::support::reencoded_draft(&store, &plan))?;
    assert_eq!(plan.accepts(&reencoded), Ok(()));
    let manifest = reencoded.bindings().clone();
    assert_eq!(
        neural_stream_memory_ir_core::latent::admit_store(manifest.clone()).map(|_| ()),
        Err(super::support::Failure::UnverifiedReencoding)
    );
    let mut readmitted = current.clone();
    readmitted.dependencies[1].status = super::support::Status::Admitted;
    let mut unobserved = readmitted.clone();
    unobserved.dependencies.remove(1);
    let mut drifted = current;
    drifted.dependencies[0].content = super::support::identity(10);
    for later in [&readmitted, &unobserved, &drifted] {
        assert_eq!(
            admit_reencoded(&store, manifest.clone())?,
            reencoded,
            "{later:?}"
        );
        match super::support::remediation(&store, later)? {
            super::support::Remediation::Reencode(plan) => assert_eq!(
                plan.accepts(&reencoded),
                Err(neural_stream_memory_ir_core::latent::ReencodeError::SourceMismatch)
            ),
            super::support::Remediation::Retire(plan) => assert_eq!(
                plan.causes(),
                &[
                    super::support::Cause::MissingSource(super::support::artifact("source-b")?),
                    super::support::Cause::SourceContentDrift(super::support::artifact(
                        "source-a"
                    )?)
                ]
            ),
            super::support::Remediation::Unchanged => {
                return Err(format!("no change found in {later:?}"));
            }
        }
    }
    let mut own = super::support::context(&reencoded);
    own.dependencies[0].content = super::support::identity(10);
    assert_eq!(
        super::support::reencode(&reencoded, &own)?.sources(),
        &[super::support::source("source-a", 10)?]
    );
    Ok(())
}

// A plan accepts a store as its answer only when the store re-encodes the
// plan's store and binds exactly the plan's sources at their current content:
// a stale content, a dropped or extra source, a new store, or a re-encoding of
// another store is refused, whatever its admission said.
// r[verify parametric_memory.invalidation]
#[test]
fn a_plan_accepts_only_a_reencoding_of_its_store_with_exactly_its_sources(
) -> super::support::TestResult {
    let mut input = super::support::draft()?;
    input.sources.push(super::support::source("source-c", 5)?);
    let store = super::support::admit(input)?;
    let mut current = super::support::context(&store);
    current.dependencies[0].content = super::support::identity(9);
    current.dependencies[1].status = super::support::Status::Retracted;
    let plan = super::support::reencode(&store, &current)?;
    assert_eq!(
        plan.sources(),
        &[
            super::support::source("source-a", 9)?,
            super::support::source("source-c", 5)?
        ]
    );
    let mut reversed = super::support::reencoded_draft(&store, &plan);
    reversed.sources.reverse();
    assert_eq!(plan.accepts(&admit_reencoded(&store, reversed)?), Ok(()));
    let cases = [
        vec![("source-a", 3), ("source-c", 5)],
        vec![("source-a", 9), ("source-c", 9)],
        vec![("source-a", 9)],
        vec![("source-c", 5)],
        vec![("source-a", 9), ("source-b", 4), ("source-c", 5)],
    ];
    for sources in cases {
        let mut input = super::support::reencoded_draft(&store, &plan);
        input.sources = sources
            .iter()
            .map(|(name, content)| super::support::source(name, *content))
            .collect::<super::support::TestResult<Vec<_>>>()?;
        assert_eq!(
            plan.accepts(&admit_reencoded(&store, input)?),
            Err(neural_stream_memory_ir_core::latent::ReencodeError::SourceMismatch),
            "{sources:?}"
        );
    }
    let mut fresh = super::support::reencoded_draft(&store, &plan);
    fresh.reencodes = None;
    let mut other = store.bindings().clone();
    other.identity = super::support::identity(30);
    let other = super::support::admit(other)?;
    let mut foreign = super::support::reencoded_draft(&other, &plan);
    foreign.identity = super::support::identity(31);
    for answer in [
        super::support::admit(fresh)?,
        admit_reencoded(&other, foreign)?,
    ] {
        assert_eq!(
            plan.accepts(&answer),
            Err(neural_stream_memory_ir_core::latent::ReencodeError::PredecessorMismatch)
        );
    }
    Ok(())
}

// A re-encoding keeps, updates, or drops its predecessor's sources but never
// adds one, wherever the added source falls in artifact order.
// r[verify parametric_memory.invalidation]
#[test]
fn a_reencoding_binds_only_sources_its_predecessor_encoded() -> super::support::TestResult {
    let store = super::support::store()?;
    let plan = super::support::drift_plan(&store)?;
    for name in ["source-0", "source-ab", "source-z"] {
        let mut input = super::support::reencoded_draft(&store, &plan);
        input.sources.push(super::support::source(name, 6)?);
        assert_eq!(
            neural_stream_memory_ir_core::latent::admit_reencoded(&store, input),
            reencode_error(neural_stream_memory_ir_core::latent::ReencodeError::AddedSource),
            "{name}"
        );
    }
    let mut input = super::support::reencoded_draft(&store, &plan);
    input.sources[1] = super::support::source("source-c", 4)?;
    assert_eq!(
        neural_stream_memory_ir_core::latent::admit_reencoded(&store, input),
        reencode_error(neural_stream_memory_ir_core::latent::ReencodeError::AddedSource)
    );
    Ok(())
}

// The re-encoding keeps the encoder and retriever with their recipes, the
// reader, the row shape, and the policy: changing any of them makes a new
// store, not a re-encoding.
// r[verify parametric_memory.invalidation]
#[test]
fn a_reencoding_keeps_its_components_and_policy() -> super::support::TestResult {
    let store = super::support::store()?;
    let plan = super::support::drift_plan(&store)?;
    let changed = super::support::identity(90);
    for index in 0..8 {
        let mut input = super::support::reencoded_draft(&store, &plan);
        match index {
            0 => input.encoder.weights = changed,
            1 => input.encoder.training.seed_policy = changed,
            2 => input.retriever.weights = changed,
            3 => input.retriever.training.semantic_inputs = changed,
            4 => {
                input.reader =
                    neural_stream_memory_ir_core::patch::ModelIdentity::from_content(changed)
            }
            5 => input.shape.rows = 32,
            6 => input.shape.embedding_dimension = 2048,
            _ => input.policy = changed,
        }
        assert_eq!(
            neural_stream_memory_ir_core::latent::admit_reencoded(&store, input),
            reencode_error(neural_stream_memory_ir_core::latent::ReencodeError::ComponentMismatch),
            "case {index}"
        );
    }
    Ok(())
}

// A re-encoding is a new store that is evaluated again: reusing its store's
// identity or evaluation report is refused.
// r[verify parametric_memory.invalidation]
#[test]
fn a_reencoding_needs_its_own_identity_and_a_new_evaluation() -> super::support::TestResult {
    let store = super::support::store()?;
    let plan = super::support::drift_plan(&store)?;
    let mut input = super::support::reencoded_draft(&store, &plan);
    input.identity = store.bindings().identity;
    assert_eq!(
        neural_stream_memory_ir_core::latent::admit_reencoded(&store, input),
        reencode_error(neural_stream_memory_ir_core::latent::ReencodeError::IdentityReused)
    );
    let mut input = super::support::reencoded_draft(&store, &plan);
    input.evaluation_report = store.bindings().evaluation_report;
    assert_eq!(
        neural_stream_memory_ir_core::latent::admit_reencoded(&store, input),
        reencode_error(neural_stream_memory_ir_core::latent::ReencodeError::EvaluationReused)
    );
    Ok(())
}

// A re-encoding that changed a source's content read it at a new repository
// epoch: one immutable epoch cannot hold both contents, so the predecessor's
// epoch is refused, wherever the changed source falls. A re-encoding that only
// keeps or drops sources may keep that epoch.
// r[verify parametric_memory.invalidation]
#[test]
fn a_reencoding_of_changed_content_binds_a_new_epoch() -> super::support::TestResult {
    let store = super::support::store()?;
    let epoch = store.bindings().repository_epoch;
    let mut plans = Vec::new();
    for index in [0, 1] {
        let mut current = super::support::context(&store);
        current.dependencies[index].content = super::support::identity(9);
        plans.push(super::support::reencode(&store, &current)?);
    }
    let mut current = super::support::context(&store);
    current.dependencies[0].content = super::support::identity(9);
    current.dependencies[1].status = super::support::Status::Retracted;
    plans.push(super::support::reencode(&store, &current)?);
    for plan in &plans {
        let mut input = super::support::reencoded_draft(&store, plan);
        assert!(admit_reencoded(&store, input.clone()).is_ok());
        input.repository_epoch = epoch;
        assert_eq!(
            neural_stream_memory_ir_core::latent::admit_reencoded(&store, input),
            reencode_error(neural_stream_memory_ir_core::latent::ReencodeError::EpochReused),
            "{:?}",
            plan.sources()
        );
    }
    let plan = super::support::drift_plan(&store)?;
    for sources in [
        store.bindings().sources.clone(),
        vec![super::support::source("source-b", 4)?],
    ] {
        let mut input = super::support::reencoded_draft(&store, &plan);
        input.repository_epoch = epoch;
        input.sources = sources;
        assert_eq!(admit_reencoded(&store, input.clone())?.bindings(), &input);
    }
    Ok(())
}

// A re-encoding is admitted only against the store it names as its
// predecessor, which is never the absent identity, and only when it is a
// complete store itself.
// r[verify parametric_memory.invalidation]
#[test]
fn a_reencoding_is_admitted_only_against_its_predecessor() -> super::support::TestResult {
    let store = super::support::store()?;
    let plan = super::support::drift_plan(&store)?;
    let mut input = super::support::draft()?;
    input.identity = super::support::identity(30);
    let other = super::support::admit(input)?;
    assert!(admit_reencoded(&other, super::support::reencoded_draft(&other, &plan)).is_ok());
    let mismatch = super::support::Failure::Reencode(
        neural_stream_memory_ir_core::latent::ReencodeError::PredecessorMismatch,
    );
    let mut cases = vec![(
        &other,
        super::support::reencoded_draft(&store, &plan),
        mismatch,
    )];
    for reencodes in [
        None,
        Some(super::support::identity(30)),
        Some(super::support::identity(20)),
    ] {
        let mut input = super::support::reencoded_draft(&store, &plan);
        input.reencodes = reencodes;
        cases.push((&store, input, mismatch));
    }
    let mut input = super::support::reencoded_draft(&store, &plan);
    input.reencodes = Some(super::support::identity(0));
    cases.push((
        &store,
        input,
        super::support::Failure::MissingIdentity("reencodes"),
    ));
    let mut input = super::support::reencoded_draft(&store, &plan);
    input.repository_epoch = super::support::identity(0);
    cases.push((
        &store,
        input,
        super::support::Failure::MissingIdentity("repository_epoch"),
    ));
    let mut input = super::support::reencoded_draft(&store, &plan);
    input.shape.rows = 0;
    cases.push((&store, input, super::support::Failure::InvalidShape));
    for (previous, input, expected) in cases {
        assert_eq!(
            neural_stream_memory_ir_core::latent::admit_reencoded(previous, input),
            Err(expected)
        );
    }
    Ok(())
}

// A draft that names the store it re-encodes is admitted only against that
// store: submitted as a new store it is refused once its structure passes,
// even when admit_reencoded would also refuse it, and a named predecessor is
// never the absent identity.
// r[verify parametric_memory.invalidation]
#[test]
fn a_declared_reencoding_is_not_admitted_as_a_new_store() -> super::support::TestResult {
    let store = super::support::store()?;
    let plan = super::support::drift_plan(&store)?;
    let input = super::support::reencoded_draft(&store, &plan);
    assert!(admit_reencoded(&store, input.clone()).is_ok());
    let mut undeclared = input.clone();
    undeclared.reencodes = None;
    assert_eq!(
        super::support::admit(undeclared.clone())?.bindings(),
        &undeclared
    );
    let mut reused = input.clone();
    reused.evaluation_report = store.bindings().evaluation_report;
    for draft in [input.clone(), reused] {
        assert_eq!(
            neural_stream_memory_ir_core::latent::admit_store(draft),
            Err(super::support::Failure::UnverifiedReencoding)
        );
    }
    let mut absent = input.clone();
    absent.reencodes = Some(super::support::identity(0));
    assert_eq!(
        neural_stream_memory_ir_core::latent::admit_store(absent),
        Err(super::support::Failure::MissingIdentity("reencodes"))
    );
    let mut malformed = input;
    malformed.shape.rows = 0;
    assert_eq!(
        neural_stream_memory_ir_core::latent::admit_store(malformed),
        Err(super::support::Failure::InvalidShape)
    );
    Ok(())
}

// Re-encoding refusals keep a fixed precedence: the draft's own structure, then
// the predecessor it names, then its identity, added sources, epoch,
// components, and evaluation. A plan checks the predecessor before the sources.
// r[verify parametric_memory.invalidation]
#[test]
fn reencoding_refusals_keep_a_fixed_precedence() -> super::support::TestResult {
    let store = super::support::store()?;
    let plan = super::support::drift_plan(&store)?;
    let previous = store.bindings();
    let failure = |error| super::support::Failure::Reencode(error);
    let mut cases = Vec::new();
    let mut input = super::support::reencoded_draft(&store, &plan);
    input.evaluation_report = super::support::identity(0);
    input.reencodes = None;
    cases.push((
        input,
        super::support::Failure::MissingIdentity("evaluation_report"),
    ));
    let mut input = super::support::reencoded_draft(&store, &plan);
    input.reencodes = None;
    input.identity = previous.identity;
    cases.push((
        input,
        failure(neural_stream_memory_ir_core::latent::ReencodeError::PredecessorMismatch),
    ));
    let mut input = super::support::reencoded_draft(&store, &plan);
    input.identity = previous.identity;
    input.sources.push(super::support::source("source-z", 6)?);
    cases.push((
        input,
        failure(neural_stream_memory_ir_core::latent::ReencodeError::IdentityReused),
    ));
    let mut input = super::support::reencoded_draft(&store, &plan);
    input.sources.push(super::support::source("source-z", 6)?);
    input.repository_epoch = previous.repository_epoch;
    cases.push((
        input,
        failure(neural_stream_memory_ir_core::latent::ReencodeError::AddedSource),
    ));
    let mut input = super::support::reencoded_draft(&store, &plan);
    input.repository_epoch = previous.repository_epoch;
    input.policy = super::support::identity(90);
    cases.push((
        input,
        failure(neural_stream_memory_ir_core::latent::ReencodeError::EpochReused),
    ));
    let mut input = super::support::reencoded_draft(&store, &plan);
    input.policy = super::support::identity(90);
    input.evaluation_report = previous.evaluation_report;
    cases.push((
        input,
        failure(neural_stream_memory_ir_core::latent::ReencodeError::ComponentMismatch),
    ));
    for (input, expected) in cases {
        assert_eq!(
            neural_stream_memory_ir_core::latent::admit_reencoded(&store, input),
            Err(expected)
        );
    }
    let mut other = previous.clone();
    other.identity = super::support::identity(30);
    let other = super::support::admit(other)?;
    let mut foreign = super::support::reencoded_draft(&other, &plan);
    foreign.sources.truncate(1);
    assert_eq!(
        plan.accepts(&admit_reencoded(&other, foreign)?),
        Err(neural_stream_memory_ir_core::latent::ReencodeError::PredecessorMismatch)
    );
    Ok(())
}
