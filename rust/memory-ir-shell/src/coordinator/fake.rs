/// Deterministic memory adapter over the frozen fixture epoch.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Memory {
    state: neural_stream_memory_ir_core::coordinator::MemoryState,
    is_drifting: bool,
    read_count: u32,
}

impl Memory {
    /// Memory that serves the given state.
    #[must_use]
    pub const fn new(state: neural_stream_memory_ir_core::coordinator::MemoryState) -> Self {
        Self {
            state,
            is_drifting: false,
            read_count: 0,
        }
    }

    /// Memory whose repository epoch was published mid-batch.
    #[must_use]
    pub const fn drifting() -> Self {
        Self {
            state: neural_stream_memory_ir_core::coordinator::MemoryState::Valid,
            is_drifting: true,
            read_count: 0,
        }
    }

    /// Reads executed.
    #[must_use]
    pub const fn read_count(&self) -> u32 {
        self.read_count
    }
}

impl super::MemoryPort for Memory {
    fn observe(
        &mut self,
        observed_at: i64,
    ) -> neural_stream_memory_ir_core::coordinator::EpochObservation {
        let repository_epoch = if self.is_drifting {
            neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
                super::fixture::sample::id(11),
            )
        } else {
            super::fixture::sample::epoch()
        };
        neural_stream_memory_ir_core::coordinator::EpochObservation {
            repository_epoch,
            policy_epoch: super::fixture::sample::fence().policy_epoch,
            observed_at,
        }
    }

    fn read(
        &mut self,
        request: super::ReadRequest,
    ) -> Result<super::ReadObservation, &'static str> {
        self.read_count = self.read_count.saturating_add(1);
        Ok(super::ReadObservation {
            subject: request.subject,
            content: served(self.state, request.subject),
            epoch: request.epoch,
        })
    }
}

/// Content served for one subject under one memory state.
#[must_use]
pub const fn served(
    state: neural_stream_memory_ir_core::coordinator::MemoryState,
    subject: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    match state {
        neural_stream_memory_ir_core::coordinator::MemoryState::Valid => subject,
        neural_stream_memory_ir_core::coordinator::MemoryState::Corrupted => {
            super::fixture::sample::id(0xEE)
        }
        neural_stream_memory_ir_core::coordinator::MemoryState::Absent => {
            super::fixture::sample::id(0)
        }
    }
}

/// Scripted completion port standing in for a prompted model.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Completion {
    replies: std::collections::VecDeque<String>,
}

impl Completion {
    /// Replies returned in order; exhaustion means stop.
    #[must_use]
    pub fn new(replies: &[&str]) -> Self {
        Self {
            replies: replies.iter().map(|reply| (*reply).to_owned()).collect(),
        }
    }
}

impl super::CompletionPort for Completion {
    fn complete(&mut self, _prompt: &str) -> Result<Option<String>, &'static str> {
        Ok(self.replies.pop_front())
    }
}

/// Scripted raw-draft policy for malformed-output controls.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Drafts {
    drafts: std::collections::VecDeque<neural_stream_memory_ir_core::coordinator::ActionDraft>,
}

impl Drafts {
    /// Drafts returned in order; exhaustion means stop.
    #[must_use]
    pub fn new(drafts: Vec<neural_stream_memory_ir_core::coordinator::ActionDraft>) -> Self {
        Self {
            drafts: drafts.into(),
        }
    }
}

impl super::PolicyPort for Drafts {
    fn propose(
        &mut self,
        _request: &super::PolicyRequest<'_>,
    ) -> Result<Option<neural_stream_memory_ir_core::coordinator::ActionDraft>, &'static str> {
        Ok(self.drafts.pop_front())
    }
}
