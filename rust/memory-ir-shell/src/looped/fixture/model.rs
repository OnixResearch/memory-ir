/// One deterministic campaign control.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Control {
    /// Stable control name.
    pub name: &'static str,
    /// Whether the control passed.
    pub is_passed: bool,
}

/// Fail-closed admission of one design-pinned pilot member.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct PilotRow {
    /// Cohort member label.
    pub member: &'static str,
    /// Canonical repository name.
    pub repository: &'static str,
    /// Pinned immutable revision.
    pub revision: &'static str,
    /// Admission outcome label.
    pub admission: &'static str,
    /// Every fail-closed reason in admission order.
    pub blockers: Vec<&'static str>,
}

/// One typed generation observation and its truthful work account.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct AccountingRow {
    /// Fixture case.
    pub case: &'static str,
    /// Requested maximum steps.
    pub requested_steps: u8,
    /// Executed steps.
    pub executed_steps: u8,
    /// Selected step.
    pub selected_step: u8,
    /// Per-step decode status.
    pub decode: Vec<&'static str>,
    /// Per-step gate observations.
    pub gates_ppm: Vec<u32>,
    /// Exit policy label.
    pub exit_policy: &'static str,
    /// Exit evidence label.
    pub exit_evidence: &'static str,
    /// Cache policy label.
    pub cache_policy: &'static str,
    /// Termination label.
    pub termination: &'static str,
    /// Prompt tokens.
    pub prompt_tokens: u32,
    /// Output tokens.
    pub output_tokens: u32,
    /// Elapsed microseconds.
    pub elapsed_micros: u64,
    /// Peak memory bytes.
    pub peak_memory_bytes: u64,
    /// Runtime fault labels.
    pub faults: Vec<&'static str>,
    /// Transformer-block applications per token.
    pub block_applications_per_token: u32,
    /// Proven early termination.
    pub is_early_termination: bool,
    /// Proven unexecuted steps.
    pub saved_steps: u8,
}

/// Candidate-only integration observations.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct IntegrationRow {
    /// Candidate family label.
    pub family: &'static str,
    /// Validated operations.
    pub operation_count: usize,
    /// Deterministic checks passed.
    pub check_count: usize,
    /// A repository transaction began.
    pub transaction_begun: bool,
    /// The candidate gained promotion authority.
    pub has_promotion_authority: bool,
    /// Protected promotion port calls for model self-approval.
    pub self_approval_call_count: u32,
}

/// Complete deterministic looped-adapter campaign.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Campaign {
    /// Output schema.
    pub schema: &'static str,
    /// Pilot admission rows.
    pub pilot: Vec<PilotRow>,
    /// Core decision label for the pilot.
    pub decision: &'static str,
    /// Accounting rows.
    pub accounting: Vec<AccountingRow>,
    /// Integration row.
    pub integration: IntegrationRow,
    /// Direct controls.
    pub controls: Vec<Control>,
    /// Whether every control passed.
    pub is_all_passed: bool,
    /// Explicit non-claims.
    pub non_claims: Vec<&'static str>,
}

type Error = neural_stream_memory_ir_core::looped::Error;

/// Stable cohort member label.
#[must_use]
pub const fn member_label(
    member: neural_stream_memory_ir_core::looped::CohortMember,
) -> &'static str {
    match member {
        neural_stream_memory_ir_core::looped::CohortMember::ThinkingCandidate => {
            "ouro-1.4b-thinking"
        }
        neural_stream_memory_ir_core::looped::CohortMember::BaseControl => "ouro-1.4b",
        neural_stream_memory_ir_core::looped::CohortMember::UpperBound => "ouro-2.6b-thinking",
    }
}

/// Stable admission denial label.
#[must_use]
pub const fn denial_label(error: Error) -> &'static str {
    match error {
        Error::MutableRevision => "denied:mutable-revision",
        Error::UnregisteredSource => "denied:unregistered-source",
        Error::FilesChanged => "denied:files-changed",
        Error::NoticeMissing => "denied:notice-missing",
        Error::CodeUnreviewed => "denied:code-unreviewed",
        Error::CodeChanged => "denied:code-changed",
        Error::RuntimeUnpinned => "denied:runtime-unpinned",
        Error::RuntimeDrift => "denied:runtime-drift",
        Error::DepthOutOfRange
        | Error::StepCountInvalid
        | Error::StepObservationMismatch
        | Error::TraceInconsistent
        | Error::WorkOverflow => "denied:accounting",
    }
}

/// Stable adapter decision label.
#[must_use]
pub const fn decision_label(
    decision: neural_stream_memory_ir_core::looped::Decision,
) -> &'static str {
    type Reason = neural_stream_memory_ir_core::looped::BlockReason;
    match decision {
        neural_stream_memory_ir_core::looped::Decision::Admitted => "admitted",
        neural_stream_memory_ir_core::looped::Decision::NotAdopted => "not-adopted",
        neural_stream_memory_ir_core::looped::Decision::Blocked(Reason::SourceNotAdmitted) => {
            "blocked:source-not-admitted"
        }
        neural_stream_memory_ir_core::looped::Decision::Blocked(Reason::RuntimeUnavailable) => {
            "blocked:runtime-unavailable"
        }
        neural_stream_memory_ir_core::looped::Decision::Blocked(Reason::EvaluationIncomplete) => {
            "blocked:evaluation-incomplete"
        }
    }
}

/// Stable decode status label.
#[must_use]
pub const fn decode_label(
    status: neural_stream_memory_ir_core::looped::DecodeStatus,
) -> &'static str {
    match status {
        neural_stream_memory_ir_core::looped::DecodeStatus::Typed => "typed",
        neural_stream_memory_ir_core::looped::DecodeStatus::Malformed => "malformed",
        neural_stream_memory_ir_core::looped::DecodeStatus::Unavailable => "unavailable",
    }
}

/// Stable exit policy label.
#[must_use]
pub const fn exit_label(exit: neural_stream_memory_ir_core::looped::ExitPolicy) -> &'static str {
    match exit {
        neural_stream_memory_ir_core::looped::ExitPolicy::FixedDepth => "fixed-depth",
        neural_stream_memory_ir_core::looped::ExitPolicy::LearnedThreshold(_) => {
            "learned-threshold"
        }
    }
}

/// Stable exit evidence label.
#[must_use]
pub const fn evidence_label(
    evidence: neural_stream_memory_ir_core::looped::ExitEvidence,
) -> &'static str {
    match evidence {
        neural_stream_memory_ir_core::looped::ExitEvidence::PostHocSelection => {
            "post-hoc-selection"
        }
        neural_stream_memory_ir_core::looped::ExitEvidence::RuntimeStopped => "runtime-stopped",
    }
}

/// Stable cache policy label.
#[must_use]
pub const fn cache_label(cache: neural_stream_memory_ir_core::looped::CachePolicy) -> &'static str {
    match cache {
        neural_stream_memory_ir_core::looped::CachePolicy::FullPerStep => "full-per-step",
        neural_stream_memory_ir_core::looped::CachePolicy::FirstStep => "first-step",
        neural_stream_memory_ir_core::looped::CachePolicy::LastStep => "last-step",
        neural_stream_memory_ir_core::looped::CachePolicy::Averaged => "averaged",
    }
}

/// Stable termination label.
#[must_use]
pub const fn termination_label(
    termination: neural_stream_memory_ir_core::looped::Termination,
) -> &'static str {
    match termination {
        neural_stream_memory_ir_core::looped::Termination::Completed => "completed",
        neural_stream_memory_ir_core::looped::Termination::TokenLimit => "token-limit",
        neural_stream_memory_ir_core::looped::Termination::Timeout => "timeout",
        neural_stream_memory_ir_core::looped::Termination::Cancelled => "cancelled",
        neural_stream_memory_ir_core::looped::Termination::RuntimeError => "runtime-error",
    }
}

/// Stable runtime fault label.
#[must_use]
pub const fn fault_label(fault: crate::looped::RuntimeFault) -> &'static str {
    if matches!(fault, crate::looped::RuntimeFault::OutOfMemory) {
        return "out-of-memory";
    }
    if matches!(fault, crate::looped::RuntimeFault::Backend) {
        return "backend";
    }
    "deadline"
}
