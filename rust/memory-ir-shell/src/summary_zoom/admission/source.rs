//! Fresh raw-source admission without inventing a candidate summary node.

fn observed<Host: super::AdmissionPort>(
    host: &mut Host,
    request: &neural_stream_memory_ir_query_core::query::Request,
    record: &neural_stream_memory_ir_query_core::query::Record,
    core_request: &neural_stream_memory_ir_core::summary_zoom::admission::Request,
) -> Result<neural_stream_memory_ir_core::summary_zoom::admission::Item, super::super::lineage::Error>
{
    super::observations::item(
        host,
        super::Target {
            artifact: &record.artifact_id,
            content: record.content_identity,
            is_node: false,
        },
        super::observations::RecordedEpoch {
            identity: request.epoch,
            record_time: core_request.record_time,
        },
        core_request.principal,
        false,
    )
}

fn observation_denial(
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

fn admit_observed<Host: super::AdmissionPort>(
    host: &mut Host,
    request: &neural_stream_memory_ir_core::summary_zoom::admission::Request,
    item: &neural_stream_memory_ir_core::summary_zoom::admission::Item,
) -> Result<bool, super::super::lineage::Error> {
    let decision =
        neural_stream_memory_ir_core::summary_zoom::admission::decide_source(request, item);
    host.record_audit(&decision)
        .map_err(|_| super::super::lineage::Error::Unavailable)?;
    Ok(decision.visibility
        == neural_stream_memory_ir_core::summary_zoom::admission::Visibility::Available)
}

/// Freshly admit a raw source with no invented candidate node.
pub(crate) fn check<Host: super::AdmissionPort>(
    host: &mut Host,
    request: &neural_stream_memory_ir_query_core::query::Request,
    record: &neural_stream_memory_ir_query_core::query::Record,
) -> Result<bool, super::super::lineage::Error> {
    let binding = super::EpochBinding {
        node: request.epoch,
        descendants: request.epoch,
        is_prospective_node: false,
    };
    let (core_request, _) = super::request_for(host, request, &binding)?;
    let item = observed(host, request, record, &core_request);
    let Ok(item) = item else {
        host.record_audit(&observation_denial(record.content_identity))
            .map_err(|_| super::super::lineage::Error::Unavailable)?;
        return Ok(false);
    };
    admit_observed(host, &core_request, &item)
}
