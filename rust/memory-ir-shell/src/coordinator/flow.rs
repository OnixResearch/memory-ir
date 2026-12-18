/// Shell failure outside deterministic core decisions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// The policy adapter failed.
    Policy(&'static str),
    /// The memory adapter failed.
    Memory(&'static str),
    /// A deterministic core input was rejected.
    Core(neural_stream_memory_ir_core::coordinator::Error),
    /// A rollout fence or note buffer was rejected.
    Epoch(neural_stream_memory_ir_core::coordinator::EpochError),
    /// A published decision could not be consumed.
    Decision(&'static str),
}

impl core::fmt::Display for Error {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "runtime coordination shell failure: {self:?}")
    }
}

impl std::error::Error for Error {}

/// Typed result of one policy step. Only admitted plans reach a port.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// The policy stopped proposing.
    Stopped,
    /// The draft did not decode; nothing was admitted.
    Undecodable(neural_stream_memory_ir_core::coordinator::DecodeError),
    /// Admission denied the proposal before any effect.
    Denied(neural_stream_memory_ir_core::coordinator::Denial),
    /// An admitted read returned validated content.
    Read(super::ReadObservation),
    /// An admitted read returned content that failed validation.
    CorruptRead,
    /// The epoch fence denied the read.
    EpochDenied(neural_stream_memory_ir_core::coordinator::EpochError),
    /// A progress update was staged in ephemeral session state.
    ProgressStaged(neural_stream_memory_ir_contracts_core::ContentIdentity),
    /// A note entered the rollout buffer.
    NoteBuffered(neural_stream_memory_ir_contracts_core::ContentIdentity),
    /// The note buffer rejected the note.
    NoteRejected(neural_stream_memory_ir_core::coordinator::EpochError),
}

/// Per-task session state and observations.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Episode {
    /// Explicit admission facts, updated only from observed outcomes.
    pub admission: neural_stream_memory_ir_core::coordinator::AdmissionRequest,
    /// Rollout note buffer and frozen fence.
    pub buffer: neural_stream_memory_ir_core::coordinator::NoteBuffer,
    /// Bounded rendering shown to the policy.
    pub rendered: super::Rendered,
    /// Every step outcome.
    pub outcomes: Vec<Outcome>,
    /// Validated reads.
    pub reads: Vec<super::ReadObservation>,
    /// Staged ephemeral progress updates.
    pub staged: Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Policy calls.
    pub policy_call_count: u32,
    /// Access budget charged by admitted actions.
    pub charged_access_count: u32,
}

impl Episode {
    /// Start one episode and render its bounded views.
    pub fn new(
        admission: neural_stream_memory_ir_core::coordinator::AdmissionRequest,
        buffer: neural_stream_memory_ir_core::coordinator::NoteBuffer,
        limit_bytes: u64,
    ) -> Result<Self, Error> {
        let rendered = super::render(&admission.views, limit_bytes)?;
        Ok(Self {
            admission,
            buffer,
            rendered,
            outcomes: Vec::new(),
            reads: Vec::new(),
            staged: Vec::new(),
            policy_call_count: 0,
            charged_access_count: 0,
        })
    }
}

/// Convert a length to `u64` or report an item overflow.
pub(crate) fn count_u64(item_count: usize) -> Result<u64, Error> {
    u64::try_from(item_count).map_err(|_error| overflow())
}

/// Convert a length to `u32` or report an item overflow.
pub(crate) fn count_u32(item_count: usize) -> Result<u32, Error> {
    u32::try_from(item_count).map_err(|_error| overflow())
}

const fn overflow() -> Error {
    Error::Core(neural_stream_memory_ir_core::coordinator::Error::ItemOverflow)
}

/// Run bounded policy steps until the policy stops or the step bound is reached.
///
/// The episode may resume one that earlier steps or runs advanced; the step
/// bound counts only this run's steps.
pub fn run(
    policy: &mut impl super::PolicyPort,
    memory: &mut impl super::MemoryPort,
    mut episode: Episode,
    max_steps: u32,
) -> Result<Episode, Error> {
    // A resumed episode arrives with earlier calls, reads, and outcomes; the
    // bounds below count only this run's.
    let start_call_count = episode.policy_call_count;
    let start_read_count = episode.reads.len();
    let start_outcome_count = episode.outcomes.len();
    for _ in 0..max_steps {
        if step(policy, memory, &mut episode)? == Outcome::Stopped {
            break;
        }
    }
    debug_assert!(episode.policy_call_count.saturating_sub(start_call_count) <= max_steps);
    debug_assert!(
        episode.reads.len().saturating_sub(start_read_count)
            <= episode.outcomes.len().saturating_sub(start_outcome_count)
    );
    Ok(episode)
}

/// Propose, decode, admit, and execute one step.
pub fn step(
    policy: &mut impl super::PolicyPort,
    memory: &mut impl super::MemoryPort,
    episode: &mut Episode,
) -> Result<Outcome, Error> {
    let request = super::PolicyRequest {
        rendered: &episode.rendered,
        views: &episode.admission.views,
        history: &episode.admission.history,
        protocol: &episode.admission.protocol,
    };
    let proposed = policy.propose(&request).map_err(Error::Policy)?;
    episode.policy_call_count = episode.policy_call_count.saturating_add(1);
    let Some(draft) = proposed else {
        return Ok(Outcome::Stopped);
    };
    let outcome = match neural_stream_memory_ir_core::coordinator::decode_action(
        &draft,
        &episode.admission.protocol,
    ) {
        Ok(proposal) => admit_and_execute(memory, episode, proposal)?,
        Err(error) => Outcome::Undecodable(error),
    };
    debug_assert!(episode.policy_call_count > 0);
    debug_assert_ne!(outcome, Outcome::Stopped);
    episode.admission.current_time = episode.admission.current_time.saturating_add(1);
    episode.outcomes.push(outcome);
    Ok(outcome)
}

pub(super) fn admit_and_execute(
    memory: &mut impl super::MemoryPort,
    episode: &mut Episode,
    proposal: neural_stream_memory_ir_core::coordinator::Proposal,
) -> Result<Outcome, Error> {
    let decision =
        neural_stream_memory_ir_core::coordinator::admit_action(&episode.admission, &proposal);
    episode
        .admission
        .history
        .push(neural_stream_memory_ir_core::coordinator::HistoryEntry {
            proposal,
            is_admitted: decision.is_ok(),
        });
    let plan = match decision {
        Ok(plan) => plan,
        Err(denial) => return Ok(Outcome::Denied(denial)),
    };
    episode.admission.remaining_access_count = plan.remaining_access_count;
    episode.charged_access_count = episode
        .charged_access_count
        .saturating_add(plan.charged_access_count);
    debug_assert!(!plan.is_repository_write);
    debug_assert_eq!(plan.proposal, proposal);
    execute(memory, episode, &plan)
}

pub(super) fn execute(
    memory: &mut impl super::MemoryPort,
    episode: &mut Episode,
    plan: &neural_stream_memory_ir_core::coordinator::ActionPlan,
) -> Result<Outcome, Error> {
    let now = episode.admission.current_time;
    let subject = plan.proposal.subject;
    let kind = plan.proposal.kind;
    if kind == neural_stream_memory_ir_core::coordinator::ActionKind::ProposeMemoryNote {
        let buffered = neural_stream_memory_ir_core::coordinator::buffer_note(
            episode.buffer.clone(),
            plan,
            now,
        );
        return Ok(match buffered {
            Ok(buffer) => {
                episode.buffer = buffer;
                Outcome::NoteBuffered(subject)
            }
            Err(error) => Outcome::NoteRejected(error),
        });
    }
    if kind == neural_stream_memory_ir_core::coordinator::ActionKind::ProposeProgressUpdate {
        episode.staged.push(subject);
        return Ok(Outcome::ProgressStaged(subject));
    }
    let fence = episode.buffer.fence;
    let observed = memory.observe(now);
    // The fence is checked at the shell's own step time. An adapter that
    // reports another observation time did not observe this step, so its
    // observation is denied as outside the batch, wherever that time falls.
    if observed.observed_at != now {
        return Ok(Outcome::EpochDenied(
            neural_stream_memory_ir_core::coordinator::EpochError::OutsideBatch,
        ));
    }
    if let Err(error) = neural_stream_memory_ir_core::coordinator::check_read(&fence, &observed) {
        return Ok(Outcome::EpochDenied(error));
    }
    let read = memory
        .read(super::ReadRequest {
            kind,
            subject,
            epoch: fence.repository_epoch,
        })
        .map_err(Error::Memory)?;
    let is_valid =
        read.subject == subject && read.content == subject && read.epoch == fence.repository_epoch;
    if !is_valid {
        return Ok(Outcome::CorruptRead);
    }
    debug_assert_eq!(read.subject, subject);
    debug_assert!(!plan.is_repository_write);
    episode.reads.push(read);
    Ok(Outcome::Read(read))
}
