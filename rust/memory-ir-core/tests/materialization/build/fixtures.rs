pub type TestResult<T = ()> = super::training_fixtures::TestResult<T>;
pub type Request = neural_stream_memory_ir_core::materialization::training::Plan;
pub type Scope = neural_stream_memory_ir_core::materialization::build::Scope;
pub type Context = neural_stream_memory_ir_core::materialization::build::Context;
pub type Observation = neural_stream_memory_ir_core::materialization::build::Observation;
pub type Contents = neural_stream_memory_ir_core::materialization::build::Contents;
pub type Error = neural_stream_memory_ir_core::materialization::build::Error;
pub type Inspection = neural_stream_memory_ir_core::materialization::build::Inspection;

pub const fn id(value: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    super::training_fixtures::id(value)
}

pub const fn scope() -> Scope {
    Scope {
        training: id(50),
        invocation: id(51),
        executable: id(52),
        builder: id(53),
        worker: id(54),
        store: id(55),
    }
}

pub fn request() -> TestResult<Request> {
    let request = super::training_fixtures::admit(super::training_fixtures::draft()?)?;
    let facts = super::training_fixtures::facts(&request, scope().training);
    neural_stream_memory_ir_core::materialization::training::plan(request, scope().training, facts)
        .map_err(|error| format!("{error:?}"))
}

/// The fixture plan with its readiness facts changed by `change`.
pub fn request_with(
    change: impl FnOnce(&mut super::training_fixtures::Facts),
) -> TestResult<Request> {
    let request = super::training_fixtures::admit(super::training_fixtures::draft()?)?;
    let mut facts = super::training_fixtures::facts(&request, scope().training);
    change(&mut facts);
    neural_stream_memory_ir_core::materialization::training::plan(request, scope().training, facts)
        .map_err(|error| format!("{error:?}"))
}

pub fn context(request: &Request) -> Context {
    let draft = request.request().bindings();
    assert_eq!(request.binding(), scope().training);
    assert!(!draft.build.network_allowed);
    Context {
        witness: Some(
            neural_stream_memory_ir_core::materialization::build::Witness {
                scope: scope(),
                build: draft.build,
                outputs: draft.output,
                limits: draft.limits,
                inputs_verified: true,
                observation: id(56),
                receipt: id(57),
            },
        ),
        authority: neural_stream_memory_ir_core::materialization::build::Authority {
            scope: scope(),
            profile: draft.services.authority_scope,
            decision: id(58),
            allowed: true,
            observed_at: 100,
            now: 100,
            valid_until: 110,
        },
    }
}

pub fn observation() -> Observation {
    Observation {
        identity: id(56),
        invocation: scope().invocation,
        builder: scope().builder,
        worker: scope().worker,
        store: scope().store,
        outcome: neural_stream_memory_ir_core::materialization::build::Outcome::Success,
        cache: neural_stream_memory_ir_core::materialization::build::Cache::None,
        receipt: Some(id(59)),
        products: vec![
            neural_stream_memory_ir_core::materialization::build::Product {
                role: neural_stream_memory_ir_core::materialization::build::Role::Tensor,
                artifact: id(60),
                store: scope().store,
            },
            neural_stream_memory_ir_core::materialization::build::Product {
                role: neural_stream_memory_ir_core::materialization::build::Role::Transcript,
                artifact: id(61),
                store: scope().store,
            },
        ],
    }
}

pub fn contents() -> Contents {
    Contents {
        scope: scope(),
        authority_decision: id(58),
        admitted_at: 100,
        products: [
            neural_stream_memory_ir_core::materialization::build::MeasuredProduct {
                role: neural_stream_memory_ir_core::materialization::build::Role::Tensor,
                content: id(60),
                store: scope().store,
                bytes: 128,
            },
            neural_stream_memory_ir_core::materialization::build::MeasuredProduct {
                role: neural_stream_memory_ir_core::materialization::build::Role::Transcript,
                content: id(61),
                store: scope().store,
                bytes: 512,
            },
        ],
    }
}

pub fn inspect(
    request: &Request,
    current: Context,
    value: Observation,
) -> Result<Inspection, Error> {
    neural_stream_memory_ir_core::materialization::build::inspect(request, scope(), current, value)
}

pub fn inspection(request: &Request) -> TestResult<Inspection> {
    inspect(request, context(request), observation()).map_err(|error| format!("{error:?}"))
}

pub fn accept(
    request: &Request,
    plan: Inspection,
    current: Context,
    value: Contents,
) -> Result<neural_stream_memory_ir_core::materialization::build::Evidence, Error> {
    neural_stream_memory_ir_core::materialization::build::accept_contents(
        request, plan, current, value,
    )
}
