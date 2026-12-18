pub type TestResult<T = ()> = Result<T, String>;
pub type Draft = neural_stream_memory_ir_core::latent::StoreDraft;
pub type Store = neural_stream_memory_ir_core::latent::LatentStore;
pub type Source = neural_stream_memory_ir_core::latent::EncodedSource;
pub type Failure = neural_stream_memory_ir_core::latent::Error;
pub type Context = neural_stream_memory_ir_core::latent::StoreContext;
pub type Cause = neural_stream_memory_ir_core::latent::StoreCause;
pub type Action = neural_stream_memory_ir_core::latent::StoreAction;
pub type Remediation = neural_stream_memory_ir_core::latent::StoreRemediation;
pub type Plan = neural_stream_memory_ir_core::latent::ReencodePlan;
pub type Observation = neural_stream_memory_ir_core::materialization::DependencyObservation;
pub type Status = neural_stream_memory_ir_core::materialization::DependencyStatus;
pub type Decision = neural_stream_memory_ir_core::latent::RouteDecision;
pub type Denial = neural_stream_memory_ir_core::latent::RouteDenial;

/// Number of identity fields `without_identity` can clear.
pub const IDENTITY_FIELDS: u8 = 15;

pub const fn identity(value: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([value; 32])
}

pub fn artifact(name: &str) -> TestResult<neural_stream_memory_ir_contracts_core::ArtifactId> {
    neural_stream_memory_ir_contracts_core::ArtifactId::parse(name)
        .map_err(|error| format!("{error:?}"))
}

pub fn source(name: &str, content: u8) -> TestResult<Source> {
    Ok(Source {
        artifact: artifact(name)?,
        content: identity(content),
    })
}

/// A training recipe whose four identities start at `first`.
pub const fn training(first: u8) -> neural_stream_memory_ir_core::materialization::TrainingBinding {
    neural_stream_memory_ir_core::materialization::TrainingBinding {
        semantic_inputs: identity(first),
        code: identity(first + 1),
        optimizer: identity(first + 2),
        seed_policy: identity(first + 3),
    }
}

/// A store that encoded `source-a` and `source-b`, listed in artifact order,
/// and builds 16 rows of a 4096-wide reader per query.
pub fn draft() -> TestResult<Draft> {
    Ok(Draft {
        identity: identity(1),
        repository_epoch: identity(2),
        sources: vec![source("source-a", 3)?, source("source-b", 4)?],
        encoder: neural_stream_memory_ir_core::latent::ComponentBinding {
            weights: identity(5),
            training: training(6),
        },
        retriever: neural_stream_memory_ir_core::latent::ComponentBinding {
            weights: identity(10),
            training: training(11),
        },
        reader: neural_stream_memory_ir_core::patch::ModelIdentity::from_content(identity(15)),
        shape: neural_stream_memory_ir_core::latent::RowShape {
            rows: 16,
            embedding_dimension: 4096,
        },
        policy: identity(16),
        evaluation_report: identity(17),
        reencodes: None,
    })
}

pub fn admit(input: Draft) -> TestResult<Store> {
    neural_stream_memory_ir_core::latent::admit_store(input).map_err(|error| format!("{error:?}"))
}

/// `draft()` with one required identity cleared, and the field name admission
/// must report for it.
pub fn without_identity(index: u8) -> TestResult<(Draft, &'static str)> {
    let mut input = draft()?;
    let zero = identity(0);
    let field = match index {
        0 => {
            input.identity = zero;
            "identity"
        }
        1 => {
            input.repository_epoch = zero;
            "repository_epoch"
        }
        2 => {
            input.encoder.weights = zero;
            "encoder.weights"
        }
        3 => {
            input.encoder.training.semantic_inputs = zero;
            "encoder.training.semantic_inputs"
        }
        4 => {
            input.encoder.training.code = zero;
            "encoder.training.code"
        }
        5 => {
            input.encoder.training.optimizer = zero;
            "encoder.training.optimizer"
        }
        6 => {
            input.encoder.training.seed_policy = zero;
            "encoder.training.seed_policy"
        }
        7 => {
            input.retriever.weights = zero;
            "retriever.weights"
        }
        8 => {
            input.retriever.training.semantic_inputs = zero;
            "retriever.training.semantic_inputs"
        }
        9 => {
            input.retriever.training.code = zero;
            "retriever.training.code"
        }
        10 => {
            input.retriever.training.optimizer = zero;
            "retriever.training.optimizer"
        }
        11 => {
            input.retriever.training.seed_policy = zero;
            "retriever.training.seed_policy"
        }
        12 => {
            input.reader = neural_stream_memory_ir_core::patch::ModelIdentity::from_content(zero);
            "reader"
        }
        13 => {
            input.policy = zero;
            "policy"
        }
        14 => {
            input.evaluation_report = zero;
            "evaluation_report"
        }
        _ => return Err(format!("no identity field {index}")),
    };
    Ok((input, field))
}

pub fn store() -> TestResult<Store> {
    admit(draft()?)
}

/// An admitted observation of `name` at `content`.
pub fn observation(name: &str, content: u8) -> TestResult<Observation> {
    Ok(Observation {
        artifact: artifact(name)?,
        content: identity(content),
        status: Status::Admitted,
    })
}

/// The exact current deployment of `store`, observing every source admitted
/// at its encoded content, in artifact order.
pub fn context(store: &Store) -> Context {
    let bindings = store.bindings();
    Context {
        reader: bindings.reader,
        encoder: bindings.encoder.weights,
        retriever: bindings.retriever.weights,
        policy: bindings.policy,
        dependencies: bindings
            .sources
            .iter()
            .map(|source| Observation {
                artifact: source.artifact.clone(),
                content: source.content,
                status: Status::Admitted,
            })
            .collect(),
    }
}

pub fn remediation(store: &Store, current: &Context) -> TestResult<Remediation> {
    neural_stream_memory_ir_core::latent::plan_store_remediation(store, current)
        .map_err(|error| format!("{error:?}"))
}

pub fn reencode(store: &Store, current: &Context) -> TestResult<Plan> {
    match remediation(store, current)? {
        Remediation::Reencode(plan) => Ok(plan),
        other => Err(format!("expected a re-encode plan, got {other:?}")),
    }
}

pub fn retire(
    store: &Store,
    current: &Context,
) -> TestResult<neural_stream_memory_ir_core::latent::RetirePlan> {
    match remediation(store, current)? {
        Remediation::Retire(plan) => Ok(plan),
        other => Err(format!("expected a retire plan, got {other:?}")),
    }
}

/// The re-encode plan for `store()` after `source-a` changed to content 9.
pub fn drift_plan(store: &Store) -> TestResult<Plan> {
    let mut current = context(store);
    current.dependencies[0].content = identity(9);
    reencode(store, &current)
}

/// A draft re-encoding `store` under `plan` and naming `store` as its
/// predecessor: a new identity, epoch, and evaluation report, the plan's
/// sources, and the same components and policy.
pub fn reencoded_draft(store: &Store, plan: &Plan) -> Draft {
    let mut input = store.bindings().clone();
    input.identity = identity(20);
    input.repository_epoch = identity(21);
    input.sources = plan.sources().to_vec();
    input.reencodes = Some(store.bindings().identity);
    input.evaluation_report = identity(22);
    input
}

/// One read of a store, with its lifecycle evidence and authority.
#[derive(Clone, Debug)]
pub struct RouteCase {
    pub store: Store,
    pub request: neural_stream_memory_ir_core::latent::RouteRequest,
    pub evidence: neural_stream_memory_ir_core::latent::RouteEvidence,
    pub authority: neural_stream_memory_ir_core::latent::RouteAuthority,
}

/// A read of `store` under its exact current deployment, as request 40: the
/// store observed promoted with its bound evaluation passed, and authority 41
/// for that request and store allowing the read, observed at 10, now 11,
/// until 20.
pub fn route_case(store: Store) -> RouteCase {
    let bindings = store.bindings();
    RouteCase {
        request: neural_stream_memory_ir_core::latent::RouteRequest {
            request: identity(40),
            store: bindings.identity,
            current: context(&store),
        },
        evidence: neural_stream_memory_ir_core::latent::RouteEvidence {
            store: bindings.identity,
            status: neural_stream_memory_ir_core::latent::StoreStatus::Promoted,
            evaluation: bindings.evaluation_report,
            passed: true,
        },
        authority: neural_stream_memory_ir_core::latent::RouteAuthority {
            request: identity(40),
            store: bindings.identity,
            decision: identity(41),
            read_allowed: true,
            observed_at: 10,
            current_time: 11,
            valid_until: 20,
        },
        store,
    }
}

pub fn route(case: &RouteCase) -> Decision {
    neural_stream_memory_ir_core::latent::decide_store_route(
        &case.store,
        &case.request,
        case.evidence,
        case.authority,
    )
}
