pub(super) fn request() -> Result<neural_stream_memory_ir_image_core::image::Request, super::Failure>
{
    let scope = text("task:image")?;
    let candidates = candidates()?;
    let request = neural_stream_memory_ir_image_core::image::Request {
        task: neural_stream_memory_ir_image_core::image::TaskState {
            task_identity: identity(1),
            state_identity: identity(2),
            scope: scope.clone(),
            progress: vec![neural_stream_memory_ir_image_core::image::ProgressItem {
                identity: identity(3),
                state: text("pending subgoal")?,
                complete: false,
                provenance: vec![identity(4)],
            }],
        },
        principal_identity: identity(5),
        authority: neural_stream_memory_ir_image_core::image::AuthorityFacts {
            decision_identity: identity(6),
            principal_identity: identity(5),
            can_link: true,
            allowed_scopes: vec![scope],
            sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
            observed_at: 100,
            valid_until: 200,
        },
        current_time: Some(110),
        candidates,
        budget: neural_stream_memory_ir_image_core::image::Budget {
            artifact_items: 3,
            context_tokens: 300,
            belief_items: 1,
            experience_items: 2,
            progress_items: 1,
        },
        policy_identity: identity(40),
    };
    debug_assert_eq!(request.candidates.len(), 5);
    debug_assert!(request.authority.can_link);
    Ok(request)
}

pub(super) fn candidates()
-> Result<Vec<neural_stream_memory_ir_image_core::image::Candidate>, super::Failure> {
    let dependency = candidate(
        "dependency",
        10,
        neural_stream_memory_ir_image_core::image::Use::Experience,
        300,
    )?;
    let mut rule = candidate(
        "rule",
        20,
        neural_stream_memory_ir_image_core::image::Use::Experience,
        900,
    )?;
    rule.dependencies.push(dependency.artifact_id.clone());
    let mut exact = candidate(
        "exact",
        30,
        neural_stream_memory_ir_image_core::image::Use::Constraint,
        800,
    )?;
    exact.topic_identity = identity(90);
    let mut parametric = candidate(
        "parametric",
        31,
        neural_stream_memory_ir_image_core::image::Use::Parametric,
        1_000_000,
    )?;
    parametric.topic_identity = identity(90);
    let mut retracted = candidate(
        "retracted",
        32,
        neural_stream_memory_ir_image_core::image::Use::Experience,
        1_000_000,
    )?;
    retracted.status = neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted;
    let candidates = vec![parametric, retracted, exact, dependency, rule];
    debug_assert_eq!(candidates.len(), 5);
    debug_assert!(candidates.iter().any(|item| !item.dependencies.is_empty()));
    Ok(candidates)
}

pub(super) fn candidate(
    name: &str,
    content_byte: u8,
    use_class: neural_stream_memory_ir_image_core::image::Use,
    relevance_ppm: u32,
) -> Result<neural_stream_memory_ir_image_core::image::Candidate, super::Failure> {
    Ok(neural_stream_memory_ir_image_core::image::Candidate {
        artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(name)
            .map_err(|_| super::Failure::Input)?,
        content_identity: identity(content_byte),
        family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
        scope: text("task:image")?,
        valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
            from: Some(50),
            until: Some(250),
        },
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
        sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
        conflict: neural_stream_memory_ir_image_core::image::ConflictState::None,
        use_authorized: true,
        use_class,
        topic_identity: identity(content_byte.saturating_add(100)),
        relevance_ppm,
        context_tokens: 100,
        dependencies: Vec::new(),
        provenance: vec![identity(content_byte.saturating_add(150))],
    })
}

pub(super) const fn policy() -> neural_stream_memory_ir_image_core::image::Policy {
    neural_stream_memory_ir_image_core::image::Policy {
        identity: identity(40),
        ordering_identity: identity(41),
        max_candidates: 16,
        max_authority_scopes: 4,
        max_dependencies: 8,
        max_provenance: 8,
        minimum_relevance_ppm: 100,
        derive_views: true,
    }
}

pub(super) fn benchmark() -> neural_stream_memory_ir_core::memory_benefit::Benchmark {
    let arms = [
        neural_stream_memory_ir_core::memory_benefit::Arm::MemoryOff,
        neural_stream_memory_ir_core::memory_benefit::Arm::RawEpisodeBaseline,
        neural_stream_memory_ir_core::memory_benefit::Arm::CompiledMemory,
    ]
    .map(metrics)
    .to_vec();
    let benchmark = neural_stream_memory_ir_core::memory_benefit::Benchmark {
        development_identity: identity(90),
        selection_identity: identity(91),
        final_identity: identity(92),
        partitions_disjoint: true,
        final_frozen_before_selection: true,
        final_opened_after_gates: true,
        matched_contract: true,
        artifact_gates_passed: true,
        arms,
    };
    debug_assert_eq!(benchmark.arms.len(), 3);
    debug_assert!(benchmark.partitions_disjoint);
    benchmark
}

pub(super) const fn metrics(
    arm: neural_stream_memory_ir_core::memory_benefit::Arm,
) -> neural_stream_memory_ir_core::memory_benefit::Metrics {
    neural_stream_memory_ir_core::memory_benefit::Metrics {
        arm,
        successes: 10,
        worst_family_successes: 3,
        tool_calls: 20,
        input_tokens: 1_000,
        duration_ms: 500,
        compiler_work: if matches!(
            arm,
            neural_stream_memory_ir_core::memory_benefit::Arm::CompiledMemory
        ) {
            1
        } else {
            0
        },
        stale_fact_uses: 0,
        unsupported_claim_uses: neural_stream_memory_ir_contracts_core::ItemCount::from_items(0),
        capability_denials: 0,
        within_budget: true,
    }
}

pub(super) fn arm_rows(
    benchmark: &neural_stream_memory_ir_core::memory_benefit::Benchmark,
) -> Vec<super::ArmRow> {
    benchmark
        .arms
        .iter()
        .map(|metrics| super::ArmRow {
            arm: crate::image::evidence::arm_label(metrics.arm),
            successes: metrics.successes,
            worst_family_successes: metrics.worst_family_successes,
            input_tokens: metrics.input_tokens,
            compiler_work: metrics.compiler_work,
            stale_fact_uses: metrics.stale_fact_uses,
            unsupported_claim_uses: super::ObservedCount::from_core(metrics.unsupported_claim_uses),
            within_budget: metrics.within_budget,
        })
        .collect()
}

pub(super) fn text(
    value: &str,
) -> Result<neural_stream_memory_ir_contracts_core::contracts::DomainText, super::Failure> {
    neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("fixture", value)
        .map_err(|_| super::Failure::Input)
}

pub(super) const fn identity(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

pub(super) fn identity_hex(
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> String {
    blake3::Hash::from_bytes(identity.digest_bytes())
        .to_hex()
        .to_string()
}

pub(super) fn count(value: usize) -> Result<u32, super::Failure> {
    u32::try_from(value).map_err(|_| super::Failure::Projection)
}
