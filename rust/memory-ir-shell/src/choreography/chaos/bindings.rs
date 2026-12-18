pub(super) fn campaign_config(
    compiled: &crate::choreography::CompiledProtocol,
    schedule_digest: String,
) -> chaoscontrol_sim_core::ProtocolSimulationConfig {
    let artifacts = std::collections::BTreeMap::from([
        ("actor".to_string(), exact([6; 32])),
        ("checkpoint".to_string(), exact([111; 32])),
        ("fault".to_string(), schedule_digest.clone()),
        ("location".to_string(), exact([202; 32])),
        ("oracle".to_string(), digest(b"no-effect-repeat-oracle-v1")),
        (
            "projection".to_string(),
            format!("blake3:{}", compiled.observation().local_set_identity),
        ),
        (
            "protocol".to_string(),
            exact(compiled.contract().identity().bytes()),
        ),
        (
            "replay".to_string(),
            digest(b"idempotent-unacknowledged-only-v1"),
        ),
        (
            "resource".to_string(),
            digest(b"bounded-in-memory-simulation-v1"),
        ),
    ]);
    let config = chaoscontrol_sim_core::ProtocolSimulationConfig {
        schema: chaoscontrol_sim_core::PROTOCOL_SIMULATION_CONFIG_SCHEMA.to_string(),
        seed: super::model::CAMPAIGN_SEED,
        schedule: chaoscontrol_sim_core::ProtocolScheduleRef {
            schedule_id: "critical-memory-actor-loss-v1".to_string(),
            digest: schedule_digest,
        },
        scheduler: chaoscontrol_sim_core::ProtocolSchedulerPolicy {
            policy_id: "deterministic-sequence-v1".to_string(),
            maximum_steps: 8,
        },
        virtual_clock: chaoscontrol_sim_core::ProtocolVirtualClockPolicy {
            policy_id: "simulation-ticks-v1".to_string(),
            initial_tick: super::model::FAULT_TICK,
            tick_quantum: 1,
        },
        rng: chaoscontrol_sim_core::ProtocolRngPolicy {
            algorithm: "chacha20-v1".to_string(),
            seed_derivation: "config-seed-v1".to_string(),
        },
        protocol: chaoscontrol_sim_core::ProtocolIdentity {
            protocol_id: super::setup::identity_hex(compiled.contract().identity().bytes()),
            protocol_version: compiled.contract().version().to_string(),
            adapter_id: "neural-stream-choregraph-adapter".to_string(),
            adapter_version: crate::choreography::CHOREGRAPH_REVISION.to_string(),
        },
        artifact_digests: artifacts,
    };
    debug_assert_eq!(config.artifact_digests.len(), 9);
    debug_assert_eq!(config.seed, super::model::CAMPAIGN_SEED);
    config
}

fn digest(bytes: &[u8]) -> String {
    format!("blake3:{}", blake3::hash(bytes).to_hex())
}

fn exact(bytes: [u8; 32]) -> String {
    format!("blake3:{}", super::setup::identity_hex(bytes))
}
