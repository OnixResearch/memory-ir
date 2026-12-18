//! Exact target observation and restricted audit handling.

pub(super) struct RecordedEpoch {
    pub(super) identity: neural_stream_memory_ir_store_core::store::EpochIdentity,
    pub(super) record_time: i64,
}

const fn recorded_snapshot(
    epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    is_prospective_node: bool,
) -> super::Snapshot {
    if is_prospective_node {
        super::Snapshot::Prospective(epoch)
    } else {
        super::Snapshot::Recorded(epoch)
    }
}

fn policy<Host: super::AdmissionPort>(
    host: &mut Host,
    target: super::Target<'_>,
    snapshot: super::Snapshot,
    principal: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, super::super::lineage::Error> {
    if let Ok(policy) = host.policy_identity(target, snapshot, principal) {
        return Ok(policy);
    }
    // A reviewed policy fact that could not be obtained is audited exactly as
    // an observation that could not be obtained.
    host.record_audit(&denied_observation(target.content))
        .map_err(|_| super::super::lineage::Error::Unavailable)?;
    Err(super::super::lineage::Error::Unavailable)
}

fn policies<Host: super::AdmissionPort>(
    host: &mut Host,
    target: super::Target<'_>,
    snapshot: super::Snapshot,
    principal: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<
    (
        neural_stream_memory_ir_contracts_core::ContentIdentity,
        neural_stream_memory_ir_contracts_core::ContentIdentity,
    ),
    super::super::lineage::Error,
> {
    let recorded = policy(host, target, snapshot, principal)?;
    let current = policy(host, target, super::Snapshot::Current, principal)?;
    Ok((recorded, current))
}

fn facts<Host: super::AdmissionPort>(
    host: &mut Host,
    target: super::Target<'_>,
    snapshot: super::Snapshot,
    principal: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<
    (
        neural_stream_memory_ir_core::summary_zoom::admission::Facts,
        neural_stream_memory_ir_core::summary_zoom::admission::Facts,
    ),
    super::super::lineage::Error,
> {
    let recorded = observe(host, target, snapshot, principal)?;
    let current = observe(host, target, super::Snapshot::Current, principal)?;
    Ok((recorded, current))
}

pub(super) fn item<Host: super::AdmissionPort>(
    host: &mut Host,
    target: super::Target<'_>,
    epoch: RecordedEpoch,
    principal: neural_stream_memory_ir_contracts_core::ContentIdentity,
    is_prospective_node: bool,
) -> Result<neural_stream_memory_ir_core::summary_zoom::admission::Item, super::super::lineage::Error>
{
    let snapshot = recorded_snapshot(epoch.identity, is_prospective_node);
    let (recorded_policy, current_policy) = policies(host, target, snapshot, principal)?;
    let (recorded, current) = facts(host, target, snapshot, principal)?;
    Ok(
        neural_stream_memory_ir_core::summary_zoom::admission::Item {
            content: target.content,
            is_node: target.is_node,
            record_time: epoch.record_time,
            recorded_policy,
            current_policy,
            recorded,
            current,
        },
    )
}

/// Restricted audit of an observation the port could not supply: the fact is
/// unavailable, which says nothing about the principal's authority.
fn denied_observation(
    content: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> neural_stream_memory_ir_core::summary_zoom::admission::Decision {
    neural_stream_memory_ir_core::summary_zoom::admission::Decision {
        visibility: neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Unavailable,
        exclusions: vec![
            neural_stream_memory_ir_core::summary_zoom::admission::Exclusion {
                content,
                reason: neural_stream_memory_ir_core::summary_zoom::admission::Reason::ObservationUnavailable,
            },
        ],
        effective_sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
    }
}

fn observe<Host: super::AdmissionPort>(
    host: &mut Host,
    target: super::Target<'_>,
    snapshot: super::Snapshot,
    principal: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<
    neural_stream_memory_ir_core::summary_zoom::admission::Facts,
    super::super::lineage::Error,
> {
    if let Ok(observed) = host.observe(target, snapshot, principal) {
        return Ok(observed);
    }
    host.record_audit(&denied_observation(target.content))
        .map_err(|_| super::super::lineage::Error::Unavailable)?;
    Err(super::super::lineage::Error::Unavailable)
}
