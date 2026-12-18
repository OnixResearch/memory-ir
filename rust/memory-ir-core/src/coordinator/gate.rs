/// Current task facts supplied by the shell.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TaskFacts {
    /// Task identity.
    pub task_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Current session state identity.
    pub state_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Whether the task still accepts actions.
    pub is_open: bool,
}

/// External authority facts; a model assertion is never authority.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthorityFacts {
    /// External authority decision identity.
    pub decision_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Action kinds the principal may propose.
    pub allowed: alloc::vec::Vec<super::ActionKind>,
    /// Earliest validity time.
    pub observed_at: i64,
    /// Exclusive expiry time.
    pub valid_until: i64,
}

/// Integer access cost charged per admitted action kind.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccessCosts {
    /// Cost of one belief inspection.
    pub inspect_belief_count: u32,
    /// Cost of one progress update.
    pub progress_update_count: u32,
    /// Cost of one experience recall.
    pub recall_experience_count: u32,
    /// Cost of one buffered note.
    pub memory_note_count: u32,
}

impl AccessCosts {
    /// Access cost of one action kind.
    #[must_use]
    pub const fn cost(&self, kind: super::ActionKind) -> u32 {
        if matches!(kind, super::ActionKind::InspectBelief) {
            self.inspect_belief_count
        } else if matches!(kind, super::ActionKind::ProposeProgressUpdate) {
            self.progress_update_count
        } else if matches!(kind, super::ActionKind::RecallExperience) {
            self.recall_experience_count
        } else {
            self.memory_note_count
        }
    }
}

/// Frozen coordinator admission policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AdmissionPolicy {
    /// Policy identity.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Maximum history entries before further actions are excessive.
    pub max_history_items: u16,
    /// Maximum repeats of one identical proposal.
    pub max_repeat_count: u16,
    /// Integer access costs.
    pub costs: AccessCosts,
}

/// One earlier proposal and its admission outcome.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HistoryEntry {
    /// Earlier proposal.
    pub proposal: super::Proposal,
    /// Whether admission succeeded.
    pub is_admitted: bool,
}

/// Every fact admission needs, supplied explicitly.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdmissionRequest {
    /// Current task facts.
    pub task: TaskFacts,
    /// Current bounded views.
    pub views: super::PolicyViews,
    /// Earlier proposals in this task.
    pub history: alloc::vec::Vec<HistoryEntry>,
    /// Frozen action protocol.
    pub protocol: super::Protocol,
    /// Current shell-observed time.
    pub current_time: i64,
    /// Frozen admission policy.
    pub policy: AdmissionPolicy,
    /// External authority facts.
    pub authority: AuthorityFacts,
    /// Remaining integer access budget.
    pub remaining_access_count: u32,
}

/// Deterministic admission denial. No effect follows a denial.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Denial {
    /// The principal lacks current authority for this action.
    Unauthorized,
    /// The proposal or its protocol context is malformed, a task, session
    /// state, or policy identity is absent, or the views lack the shape every
    /// projection has.
    Malformed,
    /// The views or task no longer describe current state.
    Stale,
    /// The history bound or repeat bound is exhausted.
    Excessive,
    /// No access budget remains, or what remains cannot pay for the action.
    OverBudget,
    /// The target is not present in the bounded view.
    Unavailable,
}

/// Admitted action plan. It never writes repository memory.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActionPlan {
    /// Admitted proposal.
    pub proposal: super::Proposal,
    /// Authority decision covering the action.
    pub authority_decision: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Access cost charged.
    pub charged_access_count: u32,
    /// Access budget left after the charge.
    pub remaining_access_count: u32,
    /// Always false: plans cannot write repository memory.
    pub is_repository_write: bool,
}

/// Admit one typed proposal or deny it before any effect.
///
/// The all-zero digest is the absent identity: a task, session state, policy,
/// protocol, or subject that names it is [`Denial::Malformed`], even when the
/// task and its views agree on the absent state.
///
/// The views must have the shape [`project_views`](super::project_views)
/// gives every projection: each view within
/// [`MAX_VIEW_ITEMS`](super::MAX_VIEW_ITEMS) entries, every entry named with
/// present, distinct, non-empty provenance, every exclusion named, only
/// Experience items under Experience, and each Progress identity once.
/// Hand-built views that break it are [`Denial::Malformed`].
///
/// An exhausted access budget denies every action as [`Denial::OverBudget`],
/// even one whose declared cost is zero.
pub fn admit_action(
    request: &AdmissionRequest,
    proposal: &super::Proposal,
) -> Result<ActionPlan, Denial> {
    check_form(request, proposal)?;
    check_authority(request, proposal.kind)?;
    let is_stale = request.views.state_identity != request.task.state_identity
        || !request.task.is_open
        || request.views.is_canonical
        || request.views.has_authority;
    if is_stale {
        return Err(Denial::Stale);
    }
    check_history(request, proposal)?;
    if request.remaining_access_count == 0 {
        return Err(Denial::OverBudget);
    }
    let charged = request.policy.costs.cost(proposal.kind);
    let remaining = request
        .remaining_access_count
        .checked_sub(charged)
        .ok_or(Denial::OverBudget)?;
    if !is_available(&request.views, proposal) {
        return Err(Denial::Unavailable);
    }
    debug_assert!(remaining <= request.remaining_access_count);
    debug_assert_eq!(proposal.protocol, request.protocol.identity);
    Ok(ActionPlan {
        proposal: *proposal,
        authority_decision: request.authority.decision_identity,
        charged_access_count: charged,
        remaining_access_count: remaining,
        is_repository_write: false,
    })
}

pub(super) fn check_form(
    request: &AdmissionRequest,
    proposal: &super::Proposal,
) -> Result<(), Denial> {
    let is_malformed = !super::is_protocol_valid(&request.protocol)
        || proposal.protocol != request.protocol.identity
        || proposal.subject.digest_bytes() == [0; 32]
        || request.policy.identity.digest_bytes() == [0; 32]
        || request.task.task_identity.digest_bytes() == [0; 32]
        || request.task.state_identity.digest_bytes() == [0; 32]
        || request.views.state_identity.digest_bytes() == [0; 32]
        || !super::projection::is_projection_shaped(&request.views);
    if is_malformed {
        return Err(Denial::Malformed);
    }
    Ok(())
}

pub(super) fn check_authority(
    request: &AdmissionRequest,
    kind: super::ActionKind,
) -> Result<(), Denial> {
    let authority = &request.authority;
    let is_authorized = authority.decision_identity.digest_bytes() != [0; 32]
        && authority.allowed.contains(&kind)
        && authority.observed_at <= request.current_time
        && request.current_time < authority.valid_until;
    if !is_authorized {
        return Err(Denial::Unauthorized);
    }
    Ok(())
}

pub(super) fn check_history(
    request: &AdmissionRequest,
    proposal: &super::Proposal,
) -> Result<(), Denial> {
    let repeats = request
        .history
        .iter()
        .filter(|entry| entry.proposal == *proposal)
        .count();
    let is_excessive = request.history.len() >= usize::from(request.policy.max_history_items)
        || repeats >= usize::from(request.policy.max_repeat_count);
    if is_excessive {
        return Err(Denial::Excessive);
    }
    Ok(())
}

/// Whether a proposal targets an entry present in its bounded view.
#[must_use]
pub fn is_available(views: &super::PolicyViews, proposal: &super::Proposal) -> bool {
    let subject = proposal.subject;
    let view = proposal.kind.view();
    let is_belief = view == Some(super::ViewKind::Belief)
        && views
            .belief
            .iter()
            .any(|entry| entry.content_identity == subject);
    let is_progress = view == Some(super::ViewKind::Progress)
        && views.progress.iter().any(|item| item.identity == subject);
    let is_experience = view == Some(super::ViewKind::Experience)
        && views
            .experience
            .iter()
            .any(|item| item.content_identity == subject);
    view.is_none() || is_belief || is_progress || is_experience
}
