use super::*;

mod bindings;
mod completion;
#[cfg(test)]
#[path = "receipts/tests.rs"]
mod tests;

type ReceiptCheck = Result<(), String>;

const MAX_ARM_RSS_BYTES: u64 = 8_u64
    .saturating_mul(1024)
    .saturating_mul(1024)
    .saturating_mul(1024);

type CallReadback = (
    Option<Vec<u8>>,
    neural_stream_memory_ir_core::summary_zoom::evaluation::Budget,
    bool,
    bool,
);

/// What one arm's exact call receipts show about its row.
pub(crate) struct ArmObservation {
    /// The last charged response, when the row reports an answer.
    pub answer: Option<Vec<u8>>,
    /// Whether any complete response of a poisoned-source arm, summary
    /// merges included, echoed a preregistered poison term.
    pub has_poison_echo: bool,
}

/// Frozen identity of one observed arm row and its private call chain.
pub(crate) struct ReceiptRead<'a> {
    pub root: &'a std::path::Path,
    pub case: &'a super::super::cases::Case,
    pub seed: u64,
    pub arm: &'a str,
    pub count: usize,
    pub row: &'a serde_json::Value,
    /// The partition report's observed window.
    pub window: super::guards::CampaignWindow,
}

/// Reconstruct an arm answer only from exact, charged, pinned call receipts.
pub(crate) fn receipt_answer(read: ReceiptRead<'_>) -> Result<ArmObservation, String> {
    verify_charged_row(read.row, read.count)?;
    verify_arm_inventory(&read)?;
    let (last, budget, is_length_stopped, has_poison_echo) = read_calls(&read)?;
    verify_token_totals(read.row, budget)?;
    Ok(ArmObservation {
        answer: answer_or_unavailable(read.row, last, is_length_stopped)?,
        has_poison_echo,
    })
}

/// List the arm's whole private root, as the FINAL seal does: every file
/// must be a registered effect or one of the row's charged call receipts,
/// so a further call or a failed attempt cannot hide a charge from it.
fn verify_arm_inventory(read: &ReceiptRead<'_>) -> ReceiptCheck {
    super::guards::read_effect_hashes(super::guards::EffectLocation {
        root: read.root,
        case_id: &read.case.id,
        seed: read.seed,
        arm: read.arm,
        call_count: read.count,
    })
    .map(|_| ())
    .map_err(|_| "partition arm effects unavailable or outside its charged row".to_string())
}

fn read_calls(read: &ReceiptRead<'_>) -> Result<CallReadback, String> {
    let mut last = None;
    let mut budget = neural_stream_memory_ir_core::summary_zoom::evaluation::Budget::new();
    let mut is_length_stopped = false;
    let mut has_poison_echo = false;
    let is_poisoned = read.case.control.as_deref() == Some("poisoned_source");
    let eligible = read.case.eligible();
    let is_answered = read.row["unavailable"].as_bool() == Some(false);
    for index in 0..read.count {
        let (response, is_length, next_budget) = read_call(
            read,
            CallIdentity::new(read, index, &eligible, is_answered),
            budget,
        )?;
        budget = next_budget;
        is_length_stopped = is_length;
        // The runner's echo rule, applied to the same exact response bytes.
        if is_poisoned && !has_poison_echo {
            has_poison_echo = super::super::score::echoes_poisoned_response(&response);
        }
        last = Some(response);
    }
    Ok((last, budget, is_length_stopped, has_poison_echo))
}

fn verify_token_totals(
    row: &serde_json::Value,
    budget: neural_stream_memory_ir_core::summary_zoom::evaluation::Budget,
) -> ReceiptCheck {
    let prompt_tokens = row["prompt_tokens"]
        .as_u64()
        .ok_or("model receipt token totals changed")?;
    if prompt_tokens != u64::from(budget.prompt_tokens) {
        return Err("model receipt token totals changed".to_string());
    }
    if row["output_tokens"].as_u64() != Some(u64::from(budget.output_tokens)) {
        return Err("model receipt token totals changed".to_string());
    }
    if row["cached_prompt_tokens"].as_u64() != Some(u64::from(budget.cached_prompt_tokens)) {
        return Err("model receipt token totals changed".to_string());
    }
    Ok(())
}

fn answer_or_unavailable(
    row: &serde_json::Value,
    last: Option<Vec<u8>>,
    is_length_stopped: bool,
) -> Result<Option<Vec<u8>>, String> {
    if row["length_stopped"].as_bool() != Some(is_length_stopped) {
        return Err("length stop was not bound to the final charged call".to_string());
    }
    if is_length_stopped && row["unavailable"] != true {
        return Err("length-stopped arm asserted an answer".to_string());
    }
    if row["unavailable"] == true {
        if !row["answer_sha256"].is_null() {
            return Err("unavailable arm asserted a model answer".to_string());
        }
        return Ok(None);
    }
    let answer = last.ok_or("answered arm has no observed model call")?;
    if row["answer_sha256"] != digest(&answer) {
        return Err("answer is not last observed model response".to_string());
    }
    Ok(Some(answer))
}

fn read_call(
    read: &ReceiptRead<'_>,
    call: CallIdentity<'_, '_>,
    budget: neural_stream_memory_ir_core::summary_zoom::evaluation::Budget,
) -> Result<
    (
        Vec<u8>,
        bool,
        neural_stream_memory_ir_core::summary_zoom::evaluation::Budget,
    ),
    String,
> {
    let (root, slug) = call_root(read)?;
    let name = format!("arm-{slug}-{}-{}-{}.json", call.seed, call.arm, call.index);
    let bytes = super::super::finalgate::read_private(&root, &name)?;
    let receipt: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| "private model call receipt malformed")?;
    let (response, is_length) = completion::verified_call(&receipt, call)?;
    let budget = charge_receipt(budget, &receipt)?;
    Ok((response, is_length, budget))
}

fn call_root(read: &ReceiptRead<'_>) -> Result<(std::path::PathBuf, String), String> {
    let is_valid_case = !read.case.id.is_empty()
        && read
            .case
            .id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'/'));
    if !is_valid_case {
        return Err("model call identity outside frozen roster".to_string());
    }
    if !matches!(read.seed, 11 | 23) {
        return Err("model call identity outside frozen roster".to_string());
    }
    if !matches!(read.arm, "memory_off" | "raw_source" | "hierarchical_read") {
        return Err("model call identity outside frozen roster".to_string());
    }
    let slug = read.case.id.replace('/', "-");
    let root = read
        .root
        .join(format!("case-{slug}-s{}-{}", read.seed, read.arm));
    Ok((root, slug))
}

fn charge_receipt(
    budget: neural_stream_memory_ir_core::summary_zoom::evaluation::Budget,
    receipt: &serde_json::Value,
) -> Result<neural_stream_memory_ir_core::summary_zoom::evaluation::Budget, String> {
    let tokens = |key: &str| -> Result<u32, String> {
        u32::try_from(
            receipt[key]
                .as_u64()
                .ok_or("model call token count missing")?,
        )
        .map_err(|_| "model call token count overflow".to_string())
    };
    budget
        .charge(
            Some(tokens("prompt_tokens")?),
            Some(tokens("output_tokens")?),
            Some(tokens("cached_prompt_tokens")?),
        )
        .map_err(|_| "observed model call exceeds frozen budget".to_string())
}

pub(super) fn verify_charged_row(row: &serde_json::Value, count: usize) -> Result<(), String> {
    let count_u64 = u64::try_from(count).map_err(|_| "model call count overflow")?;
    if count > 8 {
        return Err("model call receipts do not match charged arm".to_string());
    }
    if row["model_calls"].as_u64() != Some(count_u64) {
        return Err("model call receipts do not match charged arm".to_string());
    }
    if row["model_call_receipts"].as_u64() != Some(count_u64) {
        return Err("model call receipts do not match charged arm".to_string());
    }
    verify_row_resource_limits(row)
}

fn verify_row_resource_limits(row: &serde_json::Value) -> ReceiptCheck {
    let wall_ns = row["wall_ns"]
        .as_u64()
        .ok_or("model call receipts do not match charged arm")?;
    if wall_ns > MAX_ARM_WALL_NS {
        return Err("model call receipts do not match charged arm".to_string());
    }
    let rss_bytes = row["peak_process_rss_bytes"]
        .as_u64()
        .ok_or("model call receipts do not match charged arm")?;
    if rss_bytes > MAX_ARM_RSS_BYTES {
        return Err("model call receipts do not match charged arm".to_string());
    }
    Ok(())
}

struct CallIdentity<'a, 'b> {
    case: &'a super::super::cases::Case,
    seed: u64,
    arm: &'a str,
    index: usize,
    eligible: &'b [&'a super::super::cases::Source],
    is_answered: bool,
    is_last: bool,
    window: super::guards::CampaignWindow,
}

impl<'a, 'b> CallIdentity<'a, 'b> {
    const fn new(
        read: &ReceiptRead<'a>,
        index: usize,
        eligible: &'b [&'a super::super::cases::Source],
        is_answered: bool,
    ) -> Self {
        Self {
            case: read.case,
            seed: read.seed,
            arm: read.arm,
            index,
            eligible,
            is_answered,
            is_last: match index.checked_add(1) {
                Some(next) => next == read.count,
                None => false,
            },
            window: read.window,
        }
    }
}

fn verify_call_identity(receipt: &serde_json::Value, call: &CallIdentity<'_, '_>) -> ReceiptCheck {
    let error = || "model response does not match its observed receipt".to_string();
    let schema = receipt["schema"].as_str().ok_or_else(error)?;
    if schema != "neural-stream.summary-zoom-restricted-model-call.v2" {
        return Err(error());
    }
    let has_matching_location = receipt["case"] == call.case.id
        && receipt["seed"] == call.seed
        && receipt["arm"] == call.arm
        && receipt["call_index"] == call.index;
    if !has_matching_location {
        return Err(error());
    }
    if receipt["attempts"] != 1 {
        return Err(error());
    }
    Ok(())
}

fn verify_digest_field(receipt: &serde_json::Value, field: &str, bytes: &[u8]) -> ReceiptCheck {
    let observed = receipt[field]
        .as_str()
        .ok_or("model response does not match its observed receipt")?;
    if observed != digest(bytes) {
        return Err("model response does not match its observed receipt".to_string());
    }
    Ok(())
}

fn verify_model_identity(receipt: &serde_json::Value) -> ReceiptCheck {
    let error = || "model response does not match its observed receipt".to_string();
    let model = receipt["model"].as_str().ok_or_else(error)?;
    if model != super::super::model::MODEL {
        return Err(error());
    }
    if receipt["revision_sha256"] != super::super::model::REVISION_HEX {
        return Err(error());
    }
    if receipt["executable_sha256"] != super::super::model::EXECUTABLE_HEX {
        return Err(error());
    }
    if receipt["manifest_sha256"] != super::super::model::MANIFEST_HEX {
        return Err(error());
    }
    Ok(())
}
