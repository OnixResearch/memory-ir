type Plan = neural_stream_memory_ir_core::patch::ValidationPlan;

/// Result of one Ouro proposal through the composition root and patch flow.
pub struct Attempt {
    /// Patch-flow result.
    pub result: Result<Plan, crate::patch::Error>,
    /// Fake runtime generation calls.
    pub calls: u32,
    /// Accounted generations retained by the adapter.
    pub records: Vec<crate::looped::Record>,
    /// Whether the composition root selected Ouro.
    pub is_ouro: bool,
}

/// Integration and boundary observations.
pub struct Outcome {
    /// Candidate-only integration row.
    pub integration: super::model::IntegrationRow,
    /// Boundary and integration controls.
    pub controls: Vec<super::Control>,
}

/// Run one scripted proposal through the visible composition root.
#[must_use]
pub fn attempt(
    decision: neural_stream_memory_ir_core::looped::Decision,
    scripted: crate::looped::GenerationObservation,
    input: crate::patch::CompileInput,
) -> Attempt {
    let settings = super::sample::settings(scripted.trace.invocation.exit);
    let mut runtime = super::fake::Runtime::new(scripted);
    let wiring = crate::looped::Wiring {
        registry: super::sample::reviewed_registry(),
        observed: super::sample::pilot_observations()[0],
        port: &mut runtime,
        settings,
        fallback: crate::patch::fixture::Proposer::new(crate::patch::fixture::sample::proposal()),
    };
    let mut selected = crate::looped::select(decision, wiring);
    let is_ouro = selected.is_ouro();
    let result = crate::patch::compile(&mut selected, input);
    let records = selected
        .ouro()
        .map_or_else(Vec::new, |proposer| proposer.records().to_vec());
    drop(selected);
    debug_assert!(records.len() <= runtime.requests().len());
    debug_assert!(is_ouro || runtime.calls() == 0);
    Attempt {
        result,
        calls: runtime.calls(),
        records,
        is_ouro,
    }
}

/// Scripted fixed-depth observation around one decoded output.
#[must_use]
pub fn scripted(decoded: crate::looped::Decoded) -> crate::looped::GenerationObservation {
    let settings =
        super::sample::settings(neural_stream_memory_ir_core::looped::ExitPolicy::FixedDepth);
    let trace = super::sample::trace(
        settings,
        4,
        neural_stream_memory_ir_core::looped::ExitEvidence::PostHocSelection,
    );
    super::sample::observation(trace, decoded)
}

/// Evaluate composition, hidden-state, decode, and proposal-only integration controls.
pub fn evaluate() -> Result<Outcome, crate::patch::Error> {
    let admitted = neural_stream_memory_ir_core::looped::Decision::Admitted;
    let candidate = crate::looped::Decoded::Candidate(Box::new(super::sample::proposal()));
    let blocked = attempt(
        neural_stream_memory_ir_core::looped::Decision::Blocked(
            neural_stream_memory_ir_core::looped::BlockReason::SourceNotAdmitted,
        ),
        scripted(candidate.clone()),
        crate::patch::fixture::sample::compile_input(),
    );
    let selected = attempt(
        admitted,
        scripted(candidate.clone()),
        super::sample::compile_input(),
    );
    let plan = selected.result?;
    let wrong_family = attempt(
        admitted,
        scripted(candidate),
        crate::patch::fixture::sample::compile_input(),
    );
    let (self_calls, is_self_denied) = self_approval()?;
    let integration = super::model::IntegrationRow {
        family: "language-model",
        operation_count: plan.candidate.operations.len(),
        check_count: plan.checks.len(),
        transaction_begun: plan.transaction_begun,
        has_promotion_authority: plan.candidate.has_promotion_authority(),
        self_approval_call_count: self_calls,
    };
    let mut controls = vec![
        control("blocked-decision-selects-fallback", {
            blocked.result.is_ok() && !blocked.is_ouro && blocked.calls == 0
        }),
        control("admitted-decision-selects-ouro", selected.is_ouro),
        control("ouro-port-called-once", {
            selected.calls == 1 && selected.records.len() == 1
        }),
        control("language-model-family-only", {
            wrong_family.calls == 0 && wrong_family.result.is_err()
        }),
        control("decoded-candidate-validated", {
            integration.operation_count == 9
                && integration.check_count == 9
                && !integration.transaction_begun
                && !integration.has_promotion_authority
        }),
        control("model-self-approval-promotion-denied", is_self_denied),
    ];
    controls.extend(rejections());
    debug_assert_eq!(
        plan.candidate.family,
        neural_stream_memory_ir_core::patch::ModelFamily::LanguageModel
    );
    debug_assert!(!plan.transaction_begun);
    Ok(Outcome {
        integration,
        controls,
    })
}

fn rejections() -> Vec<super::Control> {
    let admitted = neural_stream_memory_ir_core::looped::Decision::Admitted;
    // Each drill passes only on the adapter refusal it targets, after one
    // accounted call.
    let rejected = |decoded, expected: &str| {
        let outcome = attempt(admitted, scripted(decoded), super::sample::compile_input());
        let is_expected = matches!(
            outcome.result,
            Err(crate::patch::Error::ProposalAdapter(message)) if message == expected
        );
        is_expected && outcome.calls == 1 && outcome.records.len() == 1
    };
    let mut hidden = scripted(crate::looped::Decoded::Candidate(Box::new(
        super::sample::proposal(),
    )));
    hidden.private = Some(crate::looped::PrivatePayload::HiddenState(2_048));
    debug_assert!(matches!(
        hidden.decoded,
        crate::looped::Decoded::Candidate(_)
    ));
    let leaked = attempt(admitted, hidden, super::sample::compile_input());
    debug_assert!(leaked.calls <= 1);
    vec![
        control(
            "direct-commit-rejected",
            rejected(
                crate::looped::Decoded::DirectCommit,
                "direct repository commit request rejected",
            ),
        ),
        control(
            "self-approval-claim-rejected",
            rejected(
                crate::looped::Decoded::SelfApproval,
                "self-approval claim rejected",
            ),
        ),
        control(
            "undecodable-output-rejected",
            rejected(
                crate::looped::Decoded::Undecodable,
                "output protocol decode failed",
            ),
        ),
        control("hidden-state-mapping-rejected", {
            matches!(leaked.result, Err(crate::patch::Error::ProposalAdapter(_)))
        }),
        control("hidden-state-not-retained", leaked.records.is_empty()),
        control("final-family-leak-invalid", is_family_leak_invalid()),
    ]
}

fn self_approval() -> Result<(u32, bool), crate::patch::Error> {
    let mut request = crate::patch::fixture::study::promotion();
    request.proposer = super::sample::id(51);
    request.reviewer = request.proposer;
    request.promoter = request.proposer;
    let decision = neural_stream_memory_ir_core::patch::decide_promotion(request);
    let mut port = crate::patch::fixture::study::PromotionAdapter::new();
    let receipt = crate::patch::execute_promotion(decision, &mut port)?;
    let is_denied = receipt.denial
        == Some(neural_stream_memory_ir_core::patch::PromotionDenial::RoleSeparationFailed);
    Ok((port.calls(), is_denied && port.calls() == 0))
}

fn is_family_leak_invalid() -> bool {
    let mut corpus = crate::patch::fixture::study::corpus();
    let development = corpus.examples[0].family;
    if let Some(last) = corpus.examples.last_mut() {
        last.family = development;
    }
    let is_leak_rejected = matches!(
        neural_stream_memory_ir_core::patch::admit_corpus(corpus),
        Err(neural_stream_memory_ir_core::patch::PatchError::FamilyLeakage)
    );
    let is_clean_admitted =
        neural_stream_memory_ir_core::patch::admit_corpus(crate::patch::fixture::study::corpus())
            .is_ok();
    is_leak_rejected && is_clean_admitted
}

const fn control(name: &'static str, is_passed: bool) -> super::Control {
    super::Control { name, is_passed }
}
