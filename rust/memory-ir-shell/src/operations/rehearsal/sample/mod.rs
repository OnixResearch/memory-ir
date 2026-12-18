//! Frozen deterministic fixture facts for the operations campaign.

pub(super) mod reviewed;

/// Fixture clock supplied explicitly to every decision.
pub(super) const NOW_MS: u64 = 100_000;
/// Current reviewed policy byte.
pub(super) const POLICY_BYTE: u8 = 0xa0;
/// Superseded policy byte.
pub(super) const STALE_POLICY_BYTE: u8 = 0xa1;
/// Current authority epoch byte.
pub(super) const EPOCH_BYTE: u8 = 0x90;
/// Candidate release byte.
pub(super) const RELEASE_BYTE: u8 = 0xb1;
/// Verified predecessor release byte.
pub(super) const PREDECESSOR_BYTE: u8 = 0xb0;
/// Release whose canary fails the authority gate byte.
pub(super) const REGRESSED_BYTE: u8 = 0xb2;
/// Frozen canary cohort byte.
pub(super) const COHORT_BYTE: u8 = 0xc0;
/// Signing actor byte.
pub(super) const SIGNER_ACTOR_BYTE: u8 = 0x71;

/// Hash domain separating one family of fixture labels from every other.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Domain(pub(super) &'static str);

impl Domain {
    /// Domain-separated BLAKE3 identity of one fixture label.
    pub(super) fn named(
        self,
        label: &str,
    ) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"neural-stream.memory-operations.fixture.v1\0");
        hasher.update(self.0.as_bytes());
        hasher.update(&[0]);
        hasher.update(label.as_bytes());
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
            *hasher.finalize().as_bytes(),
        )
    }
}

fn binding(
    service: neural_stream_memory_ir_core::operations::Service,
) -> neural_stream_memory_ir_core::operations::Binding {
    let label = super::super::label(&service);
    neural_stream_memory_ir_core::operations::Binding {
        service,
        identities: neural_stream_memory_ir_core::operations::Identities {
            binary: Domain("binary").named(&label),
            configuration: Domain("configuration").named(&label),
            policy: super::super::id(POLICY_BYTE),
            schema: Domain("schema").named("memory-ir-payload-v2"),
            protocol: Domain("protocol").named("memory-operations-wire-v1"),
            repository: Domain("repository").named("pilot-repository"),
            model: Domain("model").named(&label),
            adapter: Domain("adapter").named(&label),
        },
        host: Domain("host").named(&label),
    }
}

type Service = neural_stream_memory_ir_core::operations::Service;
type Effect = neural_stream_memory_ir_core::operations::Effect;

const LINKS: [(
    neural_stream_memory_ir_core::operations::Service,
    neural_stream_memory_ir_core::operations::Service,
); 12] = [
    (Service::Ingress, Service::Writer),
    (Service::Writer, Service::Replica),
    (Service::Query, Service::Replica),
    (Service::TaskImage, Service::Query),
    (Service::Proposer, Service::Query),
    (Service::Coordinator, Service::Proposer),
    (Service::Trainer, Service::TensorStore),
    (Service::Evaluator, Service::TensorStore),
    (Service::Judge, Service::Evaluator),
    (Service::Promoter, Service::Signer),
    (Service::Exporter, Service::Replica),
    (Service::Backup, Service::Writer),
];

/// Reviewed effect class of every service, in canonical service order.
const TRUST: [neural_stream_memory_ir_core::operations::Effect; 16] = [
    Effect::Quarantine,
    Effect::Write,
    Effect::Read,
    Effect::Read,
    Effect::Read,
    Effect::Read,
    Effect::Read,
    Effect::Train,
    Effect::Read,
    Effect::Evaluate,
    Effect::Evaluate,
    Effect::Sign,
    Effect::Promote,
    Effect::Export,
    Effect::Restore,
    Effect::Operate,
];

/// The reviewed deployment profile.
pub(super) fn profile() -> neural_stream_memory_ir_core::operations::Profile {
    let services = neural_stream_memory_ir_core::operations::SERVICES;
    debug_assert_eq!(services.len(), TRUST.len());
    debug_assert!(!LINKS.is_empty());
    neural_stream_memory_ir_core::operations::Profile {
        bindings: services.iter().map(|service| binding(*service)).collect(),
        links: LINKS
            .iter()
            .map(
                |(source, target)| neural_stream_memory_ir_core::operations::Link {
                    source: *source,
                    target: *target,
                },
            )
            .collect(),
        trust: services
            .iter()
            .zip(TRUST)
            .map(
                |(service, effect)| neural_stream_memory_ir_core::operations::Trust {
                    service: *service,
                    effect,
                },
            )
            .collect(),
        ceilings: neural_stream_memory_ir_core::operations::Ceilings {
            protected_effect_count: 16,
            signing_request_count: 2,
            export_bytes: 4_096,
        },
        authority_epoch: super::super::id(EPOCH_BYTE),
    }
}

/// The reviewed profile declared exactly.
pub(super) fn selection() -> neural_stream_memory_ir_core::operations::Selection {
    neural_stream_memory_ir_core::operations::Selection {
        frozen: profile(),
        declared: profile(),
    }
}

/// Exact joins for every reviewed service.
pub(super) fn joins() -> Vec<neural_stream_memory_ir_core::operations::Join> {
    profile()
        .bindings
        .iter()
        .map(|row| neural_stream_memory_ir_core::operations::Join {
            service: row.service,
            observed: row.identities,
            host: row.host,
        })
        .collect()
}

/// Reviewed authority policy.
pub(super) const fn authority() -> neural_stream_memory_ir_core::operations::AuthorityPolicy {
    neural_stream_memory_ir_core::operations::AuthorityPolicy {
        current_policy: super::super::id(POLICY_BYTE),
        max_revocation_age_ms: 60_000,
    }
}

/// Signing request for the candidate release.
pub(super) const fn protection() -> super::super::drills::Protection {
    super::super::drills::Protection {
        effect: neural_stream_memory_ir_core::operations::Effect::Sign,
        subject: super::super::id(RELEASE_BYTE),
        policy: super::super::id(POLICY_BYTE),
        actor: super::super::id(SIGNER_ACTOR_BYTE),
        now_ms: NOW_MS,
        authority: authority(),
    }
}

/// One immutable policy release replacing the verified predecessor.
pub(super) const fn release(byte: u8) -> neural_stream_memory_ir_core::operations::Release {
    neural_stream_memory_ir_core::operations::Release {
        kind: neural_stream_memory_ir_core::operations::ReleaseKind::Policy,
        identity: super::super::id(byte),
        predecessor: super::super::id(PREDECESSOR_BYTE),
    }
}

/// Candidate facts for one release with every readiness fact observed.
pub(super) const fn candidate(byte: u8) -> super::super::drills::Candidate {
    super::super::drills::Candidate {
        release: release(byte),
        frozen_cohort: super::super::id(COHORT_BYTE),
        predecessor: neural_stream_memory_ir_core::operations::Predecessor {
            identity: super::super::id(PREDECESSOR_BYTE),
            is_verified: true,
        },
        is_authority_current: true,
        is_recovery_ready: true,
    }
}

/// Observed canary for one release, optionally failing one gate.
pub(super) fn canary(
    byte: u8,
    failed: Option<neural_stream_memory_ir_core::operations::Gate>,
) -> neural_stream_memory_ir_core::operations::Canary {
    neural_stream_memory_ir_core::operations::Canary {
        release: super::super::id(byte),
        cohort: super::super::id(COHORT_BYTE),
        results: neural_stream_memory_ir_core::operations::GATES
            .iter()
            .map(
                |gate| neural_stream_memory_ir_core::operations::GateResult {
                    gate: *gate,
                    is_passed: Some(*gate) != failed,
                },
            )
            .collect(),
        throughput_delta_ppm: if failed.is_some() { 350_000 } else { 20_000 },
    }
}

/// Healthy fake adapters.
pub(super) fn adapters() -> super::super::Adapters {
    super::super::Adapters {
        writer: super::super::fakes::Writer::default(),
        custody: super::super::fakes::Custody::fixture(),
        feed: super::super::fakes::Feed::observed_at(NOW_MS.saturating_sub(500)),
        switchboard: super::super::fakes::Switchboard {
            routes: neural_stream_memory_ir_core::operations::Routes {
                active: super::super::id(PREDECESSOR_BYTE),
                canary: None,
                is_serving: true,
            },
            canaries: vec![
                canary(RELEASE_BYTE, None),
                canary(
                    REGRESSED_BYTE,
                    Some(neural_stream_memory_ir_core::operations::Gate::Authority),
                ),
            ],
            is_switch_interrupted: false,
            switch_count: 0,
        },
        collector: super::super::fakes::Collector::default(),
        console: super::super::fakes::Console::default(),
        fencer: super::super::fakes::Fencer {
            is_fence_observed: true,
            request_count: 0,
        },
        restorer: super::super::fakes::Restorer::completing(),
        ledger: super::super::fakes::Ledger::default(),
    }
}

/// Compose a fresh root over healthy adapters.
pub(super) fn root() -> Result<super::super::Root, super::super::Error> {
    super::super::compose(&selection(), adapters())
        .map_err(|refusal| super::super::Error::Composition(refusal.error))
}
