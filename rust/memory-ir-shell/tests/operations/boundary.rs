type TestResult = Result<(), Box<dyn std::error::Error>>;

pub(super) const fn id(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

fn profile() -> neural_stream_memory_ir_core::operations::Profile {
    let services = neural_stream_memory_ir_core::operations::SERVICES;
    assert_eq!(services.len(), 16);
    assert!(services.contains(&neural_stream_memory_ir_core::operations::Service::Writer));
    neural_stream_memory_ir_core::operations::Profile {
        bindings: services
            .iter()
            .zip(1_u8..)
            .map(
                |(service, byte)| neural_stream_memory_ir_core::operations::Binding {
                    service: *service,
                    identities: neural_stream_memory_ir_core::operations::Identities {
                        binary: id(byte),
                        configuration: id(byte),
                        policy: id(0xa0),
                        schema: id(0xa1),
                        protocol: id(0xa2),
                        repository: id(0xa3),
                        model: id(byte),
                        adapter: id(byte),
                    },
                    host: id(byte.wrapping_add(0x40)),
                },
            )
            .collect(),
        links: Vec::new(),
        trust: vec![neural_stream_memory_ir_core::operations::Trust {
            service: neural_stream_memory_ir_core::operations::Service::Signer,
            effect: neural_stream_memory_ir_core::operations::Effect::Sign,
        }],
        ceilings: neural_stream_memory_ir_core::operations::Ceilings {
            protected_effect_count: 4,
            signing_request_count: 1,
            export_bytes: 256,
        },
        authority_epoch: id(0x90),
    }
}

fn adapters() -> neural_stream_memory_ir_shell::operations::Adapters {
    neural_stream_memory_ir_shell::operations::Adapters {
        writer: neural_stream_memory_ir_shell::operations::Writer {
            operation_count: 0,
            committed: Vec::new(),
            quarantined: Vec::new(),
        },
        custody: neural_stream_memory_ir_shell::operations::Custody::fixture(),
        feed: neural_stream_memory_ir_shell::operations::Feed::observed_at(9_000),
        switchboard: neural_stream_memory_ir_shell::operations::Switchboard {
            routes: neural_stream_memory_ir_core::operations::Routes {
                active: id(0xb0),
                canary: None,
                is_serving: true,
            },
            canaries: Vec::new(),
            is_switch_interrupted: false,
            switch_count: 0,
        },
        collector: neural_stream_memory_ir_shell::operations::Collector {
            exports: Vec::new(),
            bundles: Vec::new(),
        },
        console: neural_stream_memory_ir_shell::operations::Console {
            is_completion_observed: false,
            handed_count: 0,
        },
        fencer: neural_stream_memory_ir_shell::operations::Fencer {
            is_fence_observed: true,
            request_count: 0,
        },
        restorer: neural_stream_memory_ir_shell::operations::Restorer::completing(),
        ledger: neural_stream_memory_ir_shell::operations::Ledger {
            entries: Vec::new(),
        },
    }
}

pub(super) fn root() -> Result<neural_stream_memory_ir_shell::operations::Root, String> {
    let selection = neural_stream_memory_ir_core::operations::Selection {
        frozen: profile(),
        declared: profile(),
    };
    neural_stream_memory_ir_shell::operations::compose(&selection, adapters())
        .map_err(|refusal| format!("{:?}", refusal.error))
}

fn protection() -> neural_stream_memory_ir_shell::operations::Protection {
    neural_stream_memory_ir_shell::operations::Protection {
        effect: neural_stream_memory_ir_core::operations::Effect::Sign,
        subject: id(0xb1),
        policy: id(0xa0),
        actor: id(0x71),
        now_ms: 10_000,
        authority: neural_stream_memory_ir_core::operations::AuthorityPolicy {
            current_policy: id(0xa0),
            max_revocation_age_ms: 1_000,
        },
    }
}

// r[verify memory_operations.composition]
#[test]
pub(super) fn writerless_profile_is_refused_before_any_port_runs() {
    let mut selection = neural_stream_memory_ir_core::operations::Selection {
        frozen: profile(),
        declared: profile(),
    };
    selection
        .declared
        .bindings
        .retain(|row| row.service != neural_stream_memory_ir_core::operations::Service::Writer);
    let refusal = neural_stream_memory_ir_shell::operations::compose(&selection, adapters()).err();
    let refusal = refusal.map(|boxed| *boxed);
    assert_eq!(
        refusal.as_ref().map(|row| row.error),
        Some(neural_stream_memory_ir_core::operations::CompositionError::MissingWriter)
    );
    assert_eq!(refusal.map(|row| row.adapters), Some(adapters()));
}

// r[verify memory_operations.authority]
#[test]
fn signing_happens_once_and_stops_at_the_frozen_ceiling() -> TestResult {
    let mut root = root()?;
    let first = neural_stream_memory_ir_shell::operations::protect(&mut root, &protection())?;
    let second = neural_stream_memory_ir_shell::operations::protect(&mut root, &protection())?;
    assert!(matches!(
        first,
        neural_stream_memory_ir_shell::operations::Protected::Signed {
            revocation_age_ms: 1_000,
            ..
        }
    ));
    assert_eq!(
        second,
        neural_stream_memory_ir_shell::operations::Protected::CeilingReached
    );
    assert_eq!(root.adapters.custody.signing_request_count, 1);
    Ok(())
}

// r[verify memory_operations.authority]
#[test]
fn stale_revocation_denies_before_the_signer_is_called() -> TestResult {
    let mut root = root()?;
    root.adapters.feed = neural_stream_memory_ir_shell::operations::Feed::observed_at(8_999);
    let outcome = neural_stream_memory_ir_shell::operations::protect(&mut root, &protection())?;
    assert_eq!(
        outcome,
        neural_stream_memory_ir_shell::operations::Protected::Denied(
            neural_stream_memory_ir_core::operations::AuthorityDenial::StaleRevocation
        )
    );
    assert_eq!(root.adapters.custody.signing_request_count, 0);
    Ok(())
}

// r[verify memory_operations.ports]
#[test]
fn infrastructure_object_is_rejected_at_the_port() -> TestResult {
    let mut root = root()?;
    root.adapters.feed.class =
        neural_stream_memory_ir_shell::operations::FactClass::InfrastructureObject;
    let outcome = neural_stream_memory_ir_shell::operations::protect(&mut root, &protection());
    assert_eq!(
        outcome,
        Err(neural_stream_memory_ir_shell::operations::Error::InfrastructureValue)
    );
    assert_eq!(root.adapters.custody.signing_request_count, 0);
    Ok(())
}

// r[verify memory_operations.incidents]
#[test]
fn runbook_action_stays_a_plan_until_execution_is_observed() -> TestResult {
    let desk = neural_stream_memory_ir_shell::operations::Desk {
        capabilities: vec![neural_stream_memory_ir_core::operations::Capability {
            operator: id(0x40),
            role: neural_stream_memory_ir_core::operations::Role::Responder,
            action: neural_stream_memory_ir_core::operations::Action::Quarantine,
        }],
        authority_epoch: id(0x90),
    };
    let request = neural_stream_memory_ir_core::operations::ActionRequest {
        action: neural_stream_memory_ir_core::operations::Action::Quarantine,
        subject: id(0xd0),
        operator: id(0x40),
        role: neural_stream_memory_ir_core::operations::Role::Responder,
        reason: id(0xd1),
        idempotency: id(0xd2),
        authority_epoch: id(0x90),
    };
    let mut ledger = neural_stream_memory_ir_shell::operations::Ledger {
        entries: Vec::new(),
    };
    let mut unobserved = neural_stream_memory_ir_shell::operations::Console {
        is_completion_observed: false,
        handed_count: 0,
    };
    let planned = neural_stream_memory_ir_shell::operations::act(
        &desk,
        &request,
        &mut unobserved,
        &mut ledger,
    )?;
    let replayed = neural_stream_memory_ir_shell::operations::act(
        &desk,
        &request,
        &mut unobserved,
        &mut ledger,
    )?;
    assert_eq!(
        planned.standing(),
        Some(neural_stream_memory_ir_core::operations::Standing::Planned)
    );
    assert_eq!(
        replayed,
        neural_stream_memory_ir_shell::operations::Acted::Replayed
    );
    assert_eq!(unobserved.handed_count, 1);
    assert_eq!(ledger.entries.len(), 1);
    Ok(())
}
