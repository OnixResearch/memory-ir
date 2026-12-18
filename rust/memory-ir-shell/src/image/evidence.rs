/// BLAKE3-bound task-image and matched-benefit receipt.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Receipt {
    /// Receipt schema.
    pub schema: &'static str,
    /// Task identity.
    pub task_blake3: String,
    /// Session state identity.
    pub state_blake3: String,
    /// Principal identity.
    pub principal_blake3: String,
    /// Linker policy identity.
    pub policy_blake3: String,
    /// Authority decision identity.
    pub authority_decision_blake3: String,
    /// Stable ordering identity.
    pub ordering_blake3: String,
    /// Selected-artifact identity: the count, then each artifact in plan
    /// order with its identities, use class, context tokens and counted
    /// provenance. The use classes fix Belief and Experience membership.
    pub selected_blake3: String,
    /// Ordered exclusion identity.
    pub exclusions_blake3: String,
    /// Progress view identity: the count, then each item in view order with
    /// its identity, state, completion and counted provenance, then the
    /// number of session Progress items the view budget excluded.
    pub progress_blake3: String,
    /// Integer context tokens charged.
    pub context_tokens: u32,
    /// Selected artifact count.
    pub selected_items: u32,
    /// Exclusion count.
    pub exclusion_items: u32,
    /// Belief entry count.
    pub belief_items: u32,
    /// Progress entry count.
    pub progress_items: u32,
    /// Experience entry count.
    pub experience_items: u32,
    /// Benchmark identity: family identities, protocol facts, and each arm's
    /// label and metrics in arm order.
    pub benchmark_blake3: String,
    /// Allowed bounded benchmark verdict.
    pub verdict: &'static str,
    /// Always true for this read-time image.
    pub ephemeral: bool,
    /// Always false: image planning grants no effect authority.
    pub effect_authority: bool,
    /// Explicit receipt limits.
    pub non_claims: Vec<&'static str>,
    /// BLAKE3 of this receipt with this field empty.
    pub receipt_blake3: String,
}

/// Build one receipt from pure plan and benchmark results.
///
/// The plan's fields are public, so before it projects anything `build`
/// refuses a plan the linker never produces in what the receipt states or
/// binds: one that is not ephemeral, grants effect authority, or marks its
/// views canonical or an authority source; one whose task, session state,
/// principal, policy, authority-decision or ordering identity is the
/// all-zero digest, which means absent; one with a selected artifact whose
/// content identity is absent; one with a Progress view item whose identity
/// is absent; one with a selected artifact or Progress item that retains no
/// provenance or an absent provenance identity; and one whose Belief and
/// Experience views are not its selected artifacts split by use class, in
/// plan order, unless all three views are empty, as when views are not
/// requested. The plan's other facts, such as its order, are bound as
/// planned.
///
/// It also refuses, as the linker does, a plan that selects one artifact
/// twice.
///
/// # Errors
///
/// [`super::fixture::Failure::Input`] for such a plan, and
/// [`super::fixture::Failure::Projection`] when a count does not fit the
/// receipt or the receipt does not serialize.
pub fn build(
    plan: &neural_stream_memory_ir_image_core::image::Plan,
    benchmark: &neural_stream_memory_ir_core::memory_benefit::Benchmark,
) -> Result<Receipt, super::fixture::Failure> {
    validate(plan)?;
    let selected_items = count(plan.selected.len())?;
    let exclusion_items = count(plan.exclusions.len())?;
    let belief_items = count(plan.views.belief.len())?;
    let progress_items = count(plan.views.progress.len())?;
    let experience_items = count(plan.views.experience.len())?;
    let mut receipt = Receipt {
        schema: "neural-stream.task-memory-image-receipt.v1",
        task_blake3: identity_hex(plan.task_identity),
        state_blake3: identity_hex(plan.state_identity),
        principal_blake3: identity_hex(plan.principal_identity),
        policy_blake3: identity_hex(plan.policy_identity),
        authority_decision_blake3: identity_hex(plan.authority_decision_identity),
        ordering_blake3: identity_hex(plan.ordering_identity),
        selected_blake3: selected_identity(plan)?,
        exclusions_blake3: exclusion_identity(plan)?,
        progress_blake3: progress_identity(plan)?,
        context_tokens: plan.context_tokens,
        selected_items,
        exclusion_items,
        belief_items,
        progress_items,
        experience_items,
        benchmark_blake3: benchmark_identity(benchmark)?,
        verdict: verdict_label(neural_stream_memory_ir_core::memory_benefit::decide(
            benchmark,
        )),
        ephemeral: plan.ephemeral,
        effect_authority: plan.effect_authority,
        non_claims: vec![
            "the image plan does not retrieve load or execute an artifact",
            "the benchmark does not prove general memory benefit",
            "policy-facing views are not canonical stores or authority sources",
            "the receipt grants no signing publication or promotion authority",
        ],
        receipt_blake3: String::new(),
    };
    let bytes = serde_json::to_vec(&receipt).map_err(|_| super::fixture::Failure::Projection)?;
    receipt.receipt_blake3 = blake3::hash(&bytes).to_hex().to_string();
    debug_assert!(receipt.ephemeral);
    debug_assert!(!receipt.effect_authority);
    Ok(receipt)
}

fn validate(
    plan: &neural_stream_memory_ir_image_core::image::Plan,
) -> Result<(), super::fixture::Failure> {
    let is_read_only = plan.ephemeral
        && !plan.effect_authority
        && !plan.views.canonical
        && !plan.views.authority_source;
    let mut artifacts = std::collections::BTreeSet::new();
    let is_selection_unique = plan
        .selected
        .iter()
        .all(|item| artifacts.insert(item.artifact_id.as_str()));
    if !is_selection_unique {
        return Err(super::fixture::Failure::Input);
    }
    let is_plan_identified = [
        plan.task_identity,
        plan.state_identity,
        plan.principal_identity,
        plan.policy_identity,
        plan.authority_decision_identity,
        plan.ordering_identity,
    ]
    .into_iter()
    .all(is_present);
    let is_selection_identified = plan
        .selected
        .iter()
        .all(|item| is_present(item.content_identity) && is_provenance_present(&item.provenance));
    let is_progress_identified = plan
        .views
        .progress
        .iter()
        .all(|item| is_present(item.identity) && is_provenance_present(&item.provenance));
    if !is_read_only
        || !is_plan_identified
        || !is_selection_identified
        || !is_progress_identified
        || !is_view_projected(plan)
    {
        return Err(super::fixture::Failure::Input);
    }
    Ok(())
}

/// Whether the Belief and Experience views are exactly the selected artifacts
/// split by use class, in plan order, or all three views are empty, as the
/// linker leaves them when views are not requested.
fn is_view_projected(plan: &neural_stream_memory_ir_image_core::image::Plan) -> bool {
    let views = &plan.views;
    let is_unrequested =
        views.belief.is_empty() && views.experience.is_empty() && views.progress.is_empty();
    let experience = neural_stream_memory_ir_image_core::image::Use::Experience;
    let is_split = views.belief.iter().eq(plan
        .selected
        .iter()
        .filter(|item| item.use_class != experience))
        && views.experience.iter().eq(plan
            .selected
            .iter()
            .filter(|item| item.use_class == experience));
    is_unrequested || is_split
}

fn is_present(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> bool {
    identity.digest_bytes() != [0; 32]
}

fn is_provenance_present(
    provenance: &[neural_stream_memory_ir_contracts_core::ContentIdentity],
) -> bool {
    !provenance.is_empty() && provenance.iter().copied().all(is_present)
}

fn selected_identity(
    plan: &neural_stream_memory_ir_image_core::image::Plan,
) -> Result<String, super::fixture::Failure> {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"neural-stream.image-selected.v1");
    hash_count(&mut hasher, plan.selected.len())?;
    for item in &plan.selected {
        hash_part(&mut hasher, item.artifact_id.as_str().as_bytes())?;
        hasher.update(&item.content_identity.digest_bytes());
        hash_part(&mut hasher, use_label(item.use_class).as_bytes())?;
        hasher.update(&item.context_tokens.to_le_bytes());
        hash_count(&mut hasher, item.provenance.len())?;
        for provenance in &item.provenance {
            hasher.update(&provenance.digest_bytes());
        }
    }
    Ok(hasher.finalize().to_hex().to_string())
}

fn progress_identity(
    plan: &neural_stream_memory_ir_image_core::image::Plan,
) -> Result<String, super::fixture::Failure> {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"neural-stream.image-progress.v1");
    hash_count(&mut hasher, plan.views.progress.len())?;
    for item in &plan.views.progress {
        hasher.update(&item.identity.digest_bytes());
        hash_part(&mut hasher, item.state.as_str().as_bytes())?;
        hasher.update(&[u8::from(item.complete)]);
        hash_count(&mut hasher, item.provenance.len())?;
        for provenance in &item.provenance {
            hasher.update(&provenance.digest_bytes());
        }
    }
    hasher.update(&plan.views.progress_excluded_items.to_le_bytes());
    Ok(hasher.finalize().to_hex().to_string())
}

const fn use_label(use_class: neural_stream_memory_ir_image_core::image::Use) -> &'static str {
    match use_class {
        neural_stream_memory_ir_image_core::image::Use::Belief => "belief",
        neural_stream_memory_ir_image_core::image::Use::Experience => "experience",
        neural_stream_memory_ir_image_core::image::Use::Constraint => "constraint",
        neural_stream_memory_ir_image_core::image::Use::Parametric => "parametric",
    }
}

fn exclusion_identity(
    plan: &neural_stream_memory_ir_image_core::image::Plan,
) -> Result<String, super::fixture::Failure> {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"neural-stream.image-exclusions.v1");
    for item in &plan.exclusions {
        hash_part(&mut hasher, item.artifact_id.as_str().as_bytes())?;
        hash_part(&mut hasher, exclusion_label(item.reason).as_bytes())?;
    }
    Ok(hasher.finalize().to_hex().to_string())
}

fn benchmark_identity(
    benchmark: &neural_stream_memory_ir_core::memory_benefit::Benchmark,
) -> Result<String, super::fixture::Failure> {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"neural-stream.image-benchmark.v1");
    hasher.update(&benchmark.development_identity.digest_bytes());
    hasher.update(&benchmark.selection_identity.digest_bytes());
    hasher.update(&benchmark.final_identity.digest_bytes());
    hasher.update(&[
        u8::from(benchmark.partitions_disjoint),
        u8::from(benchmark.final_frozen_before_selection),
        u8::from(benchmark.final_opened_after_gates),
        u8::from(benchmark.matched_contract),
        u8::from(benchmark.artifact_gates_passed),
    ]);
    // Arm order, then metrics, so the identity never depends on the order the
    // caller listed the arms in, even when an arm is repeated.
    let mut arms: Vec<_> = benchmark
        .arms
        .iter()
        .map(|metrics| (metrics.arm, metrics_bytes(metrics)))
        .collect();
    arms.sort_unstable();
    hash_count(&mut hasher, arms.len())?;
    for (arm, metrics) in &arms {
        hash_part(&mut hasher, arm_label(*arm).as_bytes())?;
        hasher.update(metrics);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

/// Encoded width of one arm's metrics in the benchmark identity.
const METRICS_BYTES: usize = 49;

/// One arm's metrics, each field in declaration order and little-endian, with
/// `within_budget` as one byte.
fn metrics_bytes(
    metrics: &neural_stream_memory_ir_core::memory_benefit::Metrics,
) -> [u8; METRICS_BYTES] {
    let fields: [&[u8]; 10] = [
        &metrics.successes.to_le_bytes(),
        &metrics.worst_family_successes.to_le_bytes(),
        &metrics.tool_calls.to_le_bytes(),
        &metrics.input_tokens.to_le_bytes(),
        &metrics.duration_ms.to_le_bytes(),
        &metrics.compiler_work.to_le_bytes(),
        &metrics.stale_fact_uses.to_le_bytes(),
        &metrics.unsupported_claim_uses.items().to_le_bytes(),
        &metrics.capability_denials.to_le_bytes(),
        &[u8::from(metrics.within_budget)],
    ];
    let mut bytes = [0; METRICS_BYTES];
    let mut offset = 0;
    for field in fields {
        let end = offset + field.len();
        bytes[offset..end].copy_from_slice(field);
        offset = end;
    }
    debug_assert_eq!(offset, METRICS_BYTES);
    bytes
}

pub(super) const fn arm_label(
    arm: neural_stream_memory_ir_core::memory_benefit::Arm,
) -> &'static str {
    match arm {
        neural_stream_memory_ir_core::memory_benefit::Arm::MemoryOff => "memory_off",
        neural_stream_memory_ir_core::memory_benefit::Arm::RawEpisodeBaseline => {
            "raw_episode_baseline"
        }
        neural_stream_memory_ir_core::memory_benefit::Arm::CompiledMemory => "compiled_memory",
    }
}

pub(super) const fn verdict_label(
    verdict: neural_stream_memory_ir_core::memory_benefit::Verdict,
) -> &'static str {
    match verdict {
        neural_stream_memory_ir_core::memory_benefit::Verdict::CompiledMemoryBenefit => {
            "COMPILED_MEMORY_BENEFIT"
        }
        neural_stream_memory_ir_core::memory_benefit::Verdict::RawEpisodesSufficient => {
            "RAW_EPISODES_SUFFICIENT"
        }
        neural_stream_memory_ir_core::memory_benefit::Verdict::NoMemoryBenefit => {
            "NO_MEMORY_BENEFIT"
        }
        neural_stream_memory_ir_core::memory_benefit::Verdict::MemoryCompilationRegression => {
            "MEMORY_COMPILATION_REGRESSION"
        }
        neural_stream_memory_ir_core::memory_benefit::Verdict::EvidenceInvalid => {
            "MEMORY_BENEFIT_EVIDENCE_INVALID"
        }
    }
}

pub(super) const fn exclusion_label(
    reason: neural_stream_memory_ir_image_core::image::ExclusionReason,
) -> &'static str {
    match reason {
        neural_stream_memory_ir_image_core::image::ExclusionReason::Status => "status",
        neural_stream_memory_ir_image_core::image::ExclusionReason::Time => "time",
        neural_stream_memory_ir_image_core::image::ExclusionReason::Scope => "scope",
        neural_stream_memory_ir_image_core::image::ExclusionReason::Conflict => "conflict",
        neural_stream_memory_ir_image_core::image::ExclusionReason::Authority => "authority",
        neural_stream_memory_ir_image_core::image::ExclusionReason::Sensitivity => "sensitivity",
        neural_stream_memory_ir_image_core::image::ExclusionReason::Relevance => "relevance",
        neural_stream_memory_ir_image_core::image::ExclusionReason::ExactOverride => {
            "exact-override"
        }
        neural_stream_memory_ir_image_core::image::ExclusionReason::UnmetDependency => {
            "unmet-dependency"
        }
        neural_stream_memory_ir_image_core::image::ExclusionReason::Budget => "budget",
    }
}

fn identity_hex(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> String {
    blake3::Hash::from_bytes(identity.digest_bytes())
        .to_hex()
        .to_string()
}

fn count(value: usize) -> Result<u32, super::fixture::Failure> {
    u32::try_from(value).map_err(|_| super::fixture::Failure::Projection)
}

fn hash_part(hasher: &mut blake3::Hasher, value: &[u8]) -> Result<(), super::fixture::Failure> {
    hash_count(hasher, value.len())?;
    hasher.update(value);
    Ok(())
}

fn hash_count(hasher: &mut blake3::Hasher, count: usize) -> Result<(), super::fixture::Failure> {
    let count_bytes = u64::try_from(count).map_err(|_| super::fixture::Failure::Projection)?;
    hasher.update(&count_bytes.to_le_bytes());
    Ok(())
}
