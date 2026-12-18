pub(super) fn purge(
    original: &neural_stream_memory_ir_shell::summary_zoom::custody::OriginalSource,
    vault_location: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> neural_stream_memory_ir_shell::retention::DeletionRequest {
    neural_stream_memory_ir_shell::retention::DeletionRequest {
        artifact_id: original.artifact.clone(),
        content_identity: original.content,
        location_identity: vault_location,
        location_class: neural_stream_memory_ir_core::retention::LocationClass::Replica,
        action: neural_stream_memory_ir_core::retention::LocationAction::Purge,
        authority_decision: Some(super::super::super::super::super::support::id(151)),
    }
}
