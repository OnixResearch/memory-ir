//! Reviewed synthetic provenance attached to every admitted candidate.

struct Provenance {
    manifest: neural_stream_memory_ir_contracts_core::ContentIdentity,
    compiler_version: neural_stream_memory_ir_contracts_core::ContentIdentity,
    compiler_config: neural_stream_memory_ir_contracts_core::ContentIdentity,
    policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    authority: neural_stream_memory_ir_contracts_core::ContentIdentity,
    tests: Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    known_loss: String,
    uncertainty: String,
}

struct Chronology {
    from: i64,
    until: i64,
}

fn chronology(
    leaves: &[neural_stream_memory_ir_core::summary_zoom::RawLeaf],
) -> Result<Chronology, &'static str> {
    let from = leaves
        .iter()
        .map(|leaf| leaf.chronology)
        .min()
        .ok_or("missing valid time")?;
    let until = leaves
        .iter()
        .map(|leaf| leaf.chronology)
        .max()
        .ok_or("missing valid time")?;
    Ok(Chronology { from, until })
}

pub(super) fn assemble_candidate(
    input: &super::CandidateInput<'_>,
    leaves: Vec<neural_stream_memory_ir_core::summary_zoom::RawLeaf>,
) -> Result<neural_stream_memory_ir_core::summary_zoom::Candidate, &'static str> {
    let interval = chronology(&leaves)?;
    Ok(candidate_record(input, provenance(input), interval, leaves))
}

fn candidate_record(
    input: &super::CandidateInput<'_>,
    provenance: Provenance,
    interval: Chronology,
    leaves: Vec<neural_stream_memory_ir_core::summary_zoom::RawLeaf>,
) -> neural_stream_memory_ir_core::summary_zoom::Candidate {
    neural_stream_memory_ir_core::summary_zoom::Candidate {
        generation: None,
        epoch: input.plan.epoch,
        content: input.draft,
        manifest: provenance.manifest,
        children: leaves.iter().map(|leaf| leaf.child).collect(),
        leaves,
        from: interval.from,
        until: interval.until,
        compiler_version: provenance.compiler_version,
        compiler_config: provenance.compiler_config,
        policy: provenance.policy,
        authority: provenance.authority,
        tests: provenance.tests,
        known_loss: provenance.known_loss,
        uncertainty: provenance.uncertainty,
    }
}

fn provenance(input: &super::CandidateInput<'_>) -> Provenance {
    const VERSION: &[u8] = b"neural-stream.synthetic-summary-compiler.v1";
    const CONFIG: &[u8] = b"neural-stream.synthetic-summary-config.v1";
    Provenance {
        manifest: super::super::authority::label(input.case, "draft-manifest"),
        compiler_version: super::super::authority::identity(VERSION),
        compiler_config: super::super::authority::identity(CONFIG),
        policy: input.config.query_policy_identity,
        authority: input.config.query_authority_identity,
        tests: vec![super::super::authority::label(
            input.case,
            "synthetic-review-test",
        )],
        known_loss: "source detail may be omitted".to_string(),
        uncertainty: "synthetic observations can conflict; model output is untrusted".to_string(),
    }
}
