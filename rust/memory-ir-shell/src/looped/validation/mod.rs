//! Decode a bounded external proposal and compile it as a candidate only.
//!
//! This bridge never calls the repository transaction or promotion ports.

mod context;
mod generation;
mod parse;
mod wire;

struct ObservedProposal(Option<neural_stream_memory_ir_core::patch::ProposalDraft>);

impl crate::patch::ProposalPort for ObservedProposal {
    fn propose(
        &mut self,
        _request: &neural_stream_memory_ir_core::patch::ModelRequest,
    ) -> Result<neural_stream_memory_ir_core::patch::ProposalDraft, &'static str> {
        self.0.take().ok_or("proposal-consumed")
    }
}

/// Validate one observed JSON candidate against explicit fixture facts.
/// A validated result is only a candidate; no transaction or promotion occurs.
#[must_use]
pub fn evaluate(raw: &str) -> serde_json::Value {
    let request: wire::Request = match serde_json::from_str(raw) {
        Ok(request) => request,
        Err(error) => return denied("transport-decode", error.to_string()),
    };
    if request.schema != "neural-stream.looped-compile-input.v1" {
        return denied(
            "input-schema-drift",
            String::from("unexpected input schema"),
        );
    }
    if let (neural_stream_memory_ir_core::patch::ModelFamily::LanguageModel, Some(observed)) = (
        request.expected_family.domain(),
        request.generation.as_ref(),
    ) {
        return generation::compile(
            observed,
            &request.model_id,
            request.candidate,
            &request.context,
            request.expected_family,
        );
    }
    if request.generation.is_some() {
        return denied(
            "generation-family-drift",
            String::from("generation requires language-model family"),
        );
    }
    let candidate = match request.candidate.unique() {
        Ok(candidate) => candidate,
        // A repeated known field anywhere else in the request also fails transport.
        Err(key) => {
            return denied(
                "transport-decode",
                format!("duplicate field `{key}` in candidate"),
            );
        }
    };
    let proposed: wire::Proposal = match serde_json::from_value(candidate) {
        Ok(candidate) => candidate,
        Err(error) => return denied("proposal-decode", error.to_string()),
    };
    let draft = match parse::proposal(proposed, &request.context, &request.model_id) {
        Ok(draft) => draft,
        Err(code) => return denied(code, String::from(code)),
    };
    let input = match context::compile_input(&request.context, request.expected_family) {
        Ok(input) => input,
        Err(code) => return denied(code, String::from(code)),
    };
    match crate::patch::compile(&mut ObservedProposal(Some(draft)), input) {
        Ok(plan) => {
            debug_assert!(!plan.transaction_begun);
            debug_assert!(!plan.candidate.has_promotion_authority());
            serde_json::json!({
                "schema": "neural-stream.looped-compile-result.v1",
                "status": "validated-candidate",
                "transaction_begun": plan.transaction_begun,
                "has_promotion_authority": plan.candidate.has_promotion_authority(),
                "checks": plan.checks.len(),
            })
        }
        Err(error) => denied("core-denied", format!("{error:?}")),
    }
}

fn denied(code: &str, detail: String) -> serde_json::Value {
    serde_json::json!({
        "schema": "neural-stream.looped-compile-result.v1",
        "status": "rejected", "code": code, "detail": detail,
        "transaction_begun": false, "has_promotion_authority": false,
    })
}
