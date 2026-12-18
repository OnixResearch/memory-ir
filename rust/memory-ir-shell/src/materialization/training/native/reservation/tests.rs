// Synthetic owner phase evidence checks translation, not injected kernel failure.
#[test]
fn visibility_and_failed_parent_sync_are_refused() {
    for (durability, final_phase) in [
        (
            durable_file_publication::core::DurabilityMode::VisibilityOnly,
            None,
        ),
        (
            durable_file_publication::core::DurabilityMode::DurabilityRequired,
            Some(durable_file_publication::core::PhaseObservation::Failed(
                durable_file_publication::core::OperationPhase::ParentSync,
            )),
        ),
    ] {
        let report = classified(durability, final_phase);
        let expected = report.clone();
        let result = super::Reserved::from_report(report);
        assert!(result.is_err());
        assert!(matches!(result, Err(super::Error::Publication(observed)) if observed == expected));
    }
}

#[test]
fn synchronized_report_is_retained_without_added_execution_claims() {
    let report = classified(
        durable_file_publication::core::DurabilityMode::DurabilityRequired,
        Some(durable_file_publication::core::PhaseObservation::ParentSynchronized),
    );
    let expected = report.clone();
    let reserved = super::Reserved::from_report(report).expect("synchronized classification");
    assert_eq!(reserved.report(), &expected);
    assert_eq!(reserved.report().observations.len(), 6);
}

fn classified(
    durability: durable_file_publication::core::DurabilityMode,
    final_phase: Option<durable_file_publication::core::PhaseObservation>,
) -> durable_file_publication::core::Classification {
    let request = durable_file_publication::core::PublicationRequest {
        destination_leaf: "reservation".into(),
        payload_bytes: 1,
        maximum_payload_bytes: 1,
        collision_attempt_limit: 1,
        final_mode: 0o600,
        replacement: durable_file_publication::core::ReplacementMode::NoReplace,
        durability,
    };
    let mut phases = vec![
        durable_file_publication::core::PhaseObservation::StageCreated {
            leaf: ".stage".into(),
        },
        durable_file_publication::core::PhaseObservation::PayloadWritten { bytes: 1 },
        durable_file_publication::core::PhaseObservation::PermissionsApplied,
        durable_file_publication::core::PhaseObservation::PayloadSynchronized,
        durable_file_publication::core::PhaseObservation::Renamed,
    ];
    phases.extend(final_phase);
    assert!(phases.len() <= 6);
    assert_ne!(request.destination_leaf, ".stage");
    durable_file_publication::core::classify_publication(&request, &phases)
        .expect("valid owner phases")
}
