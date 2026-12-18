pub type TestResult = Result<(), &'static str>;

pub const fn id(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

pub const CEILINGS: neural_stream_memory_ir_core::operations::Ceilings =
    neural_stream_memory_ir_core::operations::Ceilings {
        protected_effect_count: 8,
        signing_request_count: 2,
        export_bytes: 4096,
    };

pub const fn identities(byte: u8) -> neural_stream_memory_ir_core::operations::Identities {
    neural_stream_memory_ir_core::operations::Identities {
        binary: id(byte),
        configuration: id(byte.wrapping_add(1)),
        policy: id(200),
        schema: id(201),
        protocol: id(202),
        repository: id(203),
        model: id(byte.wrapping_add(2)),
        adapter: id(byte.wrapping_add(3)),
    }
}

pub fn bindings() -> Vec<neural_stream_memory_ir_core::operations::Binding> {
    neural_stream_memory_ir_core::operations::SERVICES
        .iter()
        .zip((10_u8..).step_by(4))
        .map(
            |(service, byte)| neural_stream_memory_ir_core::operations::Binding {
                service: *service,
                identities: identities(byte),
                host: id(byte.wrapping_add(100)),
            },
        )
        .collect()
}

pub fn links() -> Vec<neural_stream_memory_ir_core::operations::Link> {
    vec![
        neural_stream_memory_ir_core::operations::Link {
            source: neural_stream_memory_ir_core::operations::Service::Ingress,
            target: neural_stream_memory_ir_core::operations::Service::Writer,
        },
        neural_stream_memory_ir_core::operations::Link {
            source: neural_stream_memory_ir_core::operations::Service::Promoter,
            target: neural_stream_memory_ir_core::operations::Service::Signer,
        },
    ]
}

pub fn trust() -> Vec<neural_stream_memory_ir_core::operations::Trust> {
    [
        (
            neural_stream_memory_ir_core::operations::Service::Writer,
            neural_stream_memory_ir_core::operations::Effect::Write,
        ),
        (
            neural_stream_memory_ir_core::operations::Service::Promoter,
            neural_stream_memory_ir_core::operations::Effect::Promote,
        ),
        (
            neural_stream_memory_ir_core::operations::Service::Signer,
            neural_stream_memory_ir_core::operations::Effect::Sign,
        ),
        (
            neural_stream_memory_ir_core::operations::Service::Query,
            neural_stream_memory_ir_core::operations::Effect::Read,
        ),
    ]
    .into_iter()
    .map(|(service, effect)| neural_stream_memory_ir_core::operations::Trust { service, effect })
    .collect()
}

pub fn profile() -> neural_stream_memory_ir_core::operations::Profile {
    neural_stream_memory_ir_core::operations::Profile {
        bindings: bindings(),
        links: links(),
        trust: trust(),
        ceilings: CEILINGS,
        authority_epoch: id(90),
    }
}

pub fn selection() -> neural_stream_memory_ir_core::operations::Selection {
    neural_stream_memory_ir_core::operations::Selection {
        frozen: profile(),
        declared: profile(),
    }
}

pub fn deployment() -> Result<neural_stream_memory_ir_core::operations::Deployment, &'static str> {
    neural_stream_memory_ir_core::operations::compose(&selection())
        .map_err(|_error| "reviewed profile must compose")
}

pub fn binding_of(
    service: neural_stream_memory_ir_core::operations::Service,
) -> Result<neural_stream_memory_ir_core::operations::Binding, &'static str> {
    bindings()
        .into_iter()
        .find(|row| row.service == service)
        .ok_or("service must be bound")
}
