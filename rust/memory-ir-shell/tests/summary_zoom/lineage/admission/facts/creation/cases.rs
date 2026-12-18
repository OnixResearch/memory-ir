//! The complete set of rejected source and prospective-node fact mutations.

#[derive(Clone, Copy)]
pub(super) enum Phase {
    Current,
    Recorded,
    Prospective,
}

pub(super) type Case = (
    &'static str,
    Phase,
    fn(&mut neural_stream_memory_ir_core::summary_zoom::admission::Facts),
);

pub(super) const CASES: [Case; 17] = [
    ("source-a", Phase::Current, |fact| {
        fact.sensitivity = neural_stream_memory_ir_contracts_core::Sensitivity::Restricted
    }),
    ("source-b", Phase::Recorded, |fact| fact.scopes.clear()),
    ("source-a", Phase::Current, |fact| {
        fact.derive_use = neural_stream_memory_ir_core::summary_zoom::admission::Permission::Unknown
    }),
    ("source-b", Phase::Current, |fact| {
        fact.derive_purpose =
            neural_stream_memory_ir_core::summary_zoom::admission::Permission::Denied
    }),
    ("source-a", Phase::Recorded, |fact| {
        fact.retention = neural_stream_memory_ir_core::summary_zoom::admission::Retention::Redacted
    }),
    ("source-b", Phase::Current, |fact| {
        fact.retention = neural_stream_memory_ir_core::summary_zoom::admission::Retention::Withdrawn
    }),
    ("derived-note", Phase::Current, |fact| {
        fact.authorized = false
    }),
    ("source-a", Phase::Current, |fact| {
        fact.conflict =
            neural_stream_memory_ir_core::summary_zoom::admission::Conflict::Unresolved {
                conflict: super::super::super::super::super::support::id(99),
            }
    }),
    ("source-a", Phase::Recorded, |fact| fact.recorded_at = 150),
    ("source-a", Phase::Current, |fact| {
        fact.dependencies_valid = false
    }),
    ("source-b", Phase::Current, |fact| {
        fact.authority_until = 110
    }),
    ("derived-note", Phase::Prospective, |fact| {
        fact.sensitivity = neural_stream_memory_ir_contracts_core::Sensitivity::Restricted
    }),
    ("source-a", Phase::Recorded, |fact| {
        fact.status = neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted
    }),
    ("source-b", Phase::Current, |fact| {
        fact.content = super::super::super::super::super::support::id(201)
    }),
    ("source-a", Phase::Recorded, |fact| {
        fact.valid_time.until = Some(10)
    }),
    ("source-a", Phase::Current, |fact| {
        fact.policy = super::super::super::super::super::support::id(99)
    }),
    ("source-b", Phase::Recorded, |fact| {
        fact.policy = super::super::super::super::super::support::id(99)
    }),
];
