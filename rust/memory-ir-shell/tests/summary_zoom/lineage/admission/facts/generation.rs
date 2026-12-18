use super::*;

#[test]
fn public_intent_cannot_infer_from_restricted_child() -> TestResult {
    let (mut host, _, mut source, policy, candidate) = super::super::super::fixture::sample()?;
    host.source_records[0].sensitivity =
        neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    source.filters.sensitivity_ceiling =
        neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    source.authority.sensitivity_ceiling =
        neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    override_fact(
        &mut host,
        "generated-a",
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Prospective(source.epoch),
        |fact| {
            fact.sensitivity = neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
        },
    )?;
    override_fact(
        &mut host,
        "generated-a",
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current,
        |fact| {
            fact.sensitivity = neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
        },
    )?;
    host.model_output = b"would launder restricted detail".to_vec();
    let result = neural_stream_memory_ir_shell::summary_zoom::generation::generate(
        &mut host,
        neural_stream_memory_ir_shell::summary_zoom::generation::Request {
            source: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                request: source.clone(),
                policy,
            },
            node: super::super::super::helpers::node_selection(&source, policy, 22),
            candidate,
            invocation: super::super::super::helpers::invocation(
                super::super::super::helpers::template(),
            ),
            intent: super::super::super::helpers::intent_for(
                "generated-a",
                super::super::super::super::support::epoch(2),
                22,
            )?,
        },
    );
    assert!(matches!(
        result,
        Ok(neural_stream_memory_ir_shell::summary_zoom::generation::Outcome::Unavailable)
    ));
    assert!(host.model_inputs.is_empty());
    assert_eq!((host.source_reads, host.atomic_calls), (0, 0));
    Ok(())
}

#[test]
fn unknown_use_prevents_model_input_and_no_output_is_exposed() -> TestResult {
    let (mut host, _, source, policy, candidate) = super::super::super::fixture::sample()?;
    override_fact(
        &mut host,
        "source-a",
        neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current,
        |fact| {
            fact.derive_use =
                neural_stream_memory_ir_core::summary_zoom::admission::Permission::Unknown
        },
    )?;
    host.model_output = b"must not run".to_vec();
    let result = neural_stream_memory_ir_shell::summary_zoom::generation::generate(
        &mut host,
        neural_stream_memory_ir_shell::summary_zoom::generation::Request {
            source: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                request: source.clone(),
                policy,
            },
            node: super::super::super::helpers::node_selection(&source, policy, 22),
            candidate,
            invocation: super::super::super::helpers::invocation(
                super::super::super::helpers::template(),
            ),
            intent: super::super::super::helpers::intent_for(
                "generated-a",
                super::super::super::super::support::epoch(2),
                22,
            )?,
        },
    );
    assert!(matches!(
        result,
        Ok(neural_stream_memory_ir_shell::summary_zoom::generation::Outcome::Unavailable)
    ));
    assert!(host.model_inputs.is_empty());
    assert_eq!((host.source_reads, host.atomic_calls), (0, 0));
    Ok(())
}

#[test]
fn missing_and_one_or_two_hidden_children_share_unavailable_response() -> TestResult {
    for hidden_count in 0..=2 {
        let (mut host, _, source, policy, candidate) = super::super::super::fixture::sample()?;
        host.model_output = b"must not expose".to_vec();
        if hidden_count == 0 {
            host.source_records.clear();
            host.source_bytes.clear();
        } else {
            override_fact(
                &mut host,
                "source-a",
                neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current,
                |fact| {
                    fact.expose_use =
                        neural_stream_memory_ir_core::summary_zoom::admission::Permission::Denied;
                },
            )?;
            if hidden_count == 2 {
                override_fact(
                    &mut host,
                    "source-b",
                    neural_stream_memory_ir_shell::summary_zoom::admission::Snapshot::Current,
                    |fact| {
                        fact.expose_use = neural_stream_memory_ir_core::summary_zoom::admission::Permission::Denied;
                    },
                )?;
            }
        }
        let response = neural_stream_memory_ir_shell::summary_zoom::generation::generate(
            &mut host,
            neural_stream_memory_ir_shell::summary_zoom::generation::Request {
                source: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                    request: source.clone(),
                    policy,
                },
                node: super::super::super::helpers::node_selection(&source, policy, 22),
                candidate,
                invocation: super::super::super::helpers::invocation(
                    super::super::super::helpers::template(),
                ),
                intent: super::super::super::helpers::intent_for(
                    "generated-a",
                    super::super::super::super::support::epoch(2),
                    22,
                )?,
            },
        )
        .map_err(|_| "coarse generation result")?;
        assert!(matches!(
            response,
            neural_stream_memory_ir_shell::summary_zoom::generation::Outcome::Unavailable
        ));
        assert!(host.model_inputs.is_empty());
        assert_eq!(host.atomic_calls, 0);
    }
    Ok(())
}

#[test]
fn withdrawal_after_observed_commit_keeps_receipt_but_hides_model_output() -> TestResult {
    let (mut host, _, source, policy, candidate) = super::super::super::fixture::sample()?;
    host.model_output = b"untrusted private summary".to_vec();
    host.withdraw_after_commit = true;
    let result = neural_stream_memory_ir_shell::summary_zoom::generation::generate(
        &mut host,
        neural_stream_memory_ir_shell::summary_zoom::generation::Request {
            source: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                request: source.clone(),
                policy,
            },
            node: super::super::super::helpers::node_selection(&source, policy, 22),
            candidate,
            invocation: super::super::super::helpers::invocation(
                super::super::super::helpers::template(),
            ),
            intent: super::super::super::helpers::intent_for(
                "generated-a",
                super::super::super::super::support::epoch(2),
                22,
            )?,
        },
    )
    .map_err(|_| "generation outcome")?;
    assert!(matches!(
        result,
        neural_stream_memory_ir_shell::summary_zoom::generation::Outcome::Unavailable
    ));
    assert_eq!(host.atomic_calls, 1);
    assert_eq!(host.canonical.len(), 1);
    assert!(
        host.admission_receipts
            .iter()
            .any(|receipt| receipt.persisted)
    );
    Ok(())
}

#[test]
fn withdrawal_after_inference_prevents_persistence() -> TestResult {
    let (mut host, _, source, policy, candidate) = super::super::super::fixture::sample()?;
    host.model_output = b"untrusted output".to_vec();
    host.withdraw_after_model = true;
    let result = neural_stream_memory_ir_shell::summary_zoom::generation::generate(
        &mut host,
        neural_stream_memory_ir_shell::summary_zoom::generation::Request {
            source: neural_stream_memory_ir_shell::summary_zoom::SourceSelection {
                request: source.clone(),
                policy,
            },
            node: super::super::super::helpers::node_selection(&source, policy, 22),
            candidate,
            invocation: super::super::super::helpers::invocation(
                super::super::super::helpers::template(),
            ),
            intent: super::super::super::helpers::intent_for(
                "generated-a",
                super::super::super::super::support::epoch(2),
                22,
            )?,
        },
    );
    assert!(matches!(
        result,
        Ok(neural_stream_memory_ir_shell::summary_zoom::generation::Outcome::Unavailable)
    ));
    assert_eq!(host.model_inputs.len(), 1);
    assert_eq!(host.atomic_calls, 0);
    assert!(host.canonical.is_empty());
    Ok(())
}
