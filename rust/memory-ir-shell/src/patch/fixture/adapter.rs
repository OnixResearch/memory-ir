/// Deterministic proposer with private mutable state behind the port.
pub struct Proposer {
    draft: neural_stream_memory_ir_core::patch::ProposalDraft,
    private_hidden_state: Vec<i32>,
    calls: u32,
}

impl Proposer {
    /// Create the fixture proposer.
    #[must_use]
    pub fn new(draft: neural_stream_memory_ir_core::patch::ProposalDraft) -> Self {
        let proposer = Self {
            draft,
            private_hidden_state: vec![3, 1, 4],
            calls: 0,
        };
        debug_assert_eq!(proposer.private_hidden_state.len(), 3);
        debug_assert_eq!(proposer.calls, 0);
        proposer
    }

    /// Return adapter call count.
    #[must_use]
    pub const fn calls(&self) -> u32 {
        self.calls
    }

    /// Return private hidden-state width without exporting its values.
    #[must_use]
    pub fn private_width(&self) -> u64 {
        u64::try_from(self.private_hidden_state.len()).map_or(u64::MAX, core::convert::identity)
    }
}

impl crate::patch::ProposalPort for Proposer {
    fn propose(
        &mut self,
        _request: &neural_stream_memory_ir_core::patch::ModelRequest,
    ) -> Result<neural_stream_memory_ir_core::patch::ProposalDraft, &'static str> {
        self.calls = self.calls.saturating_add(1);
        Ok(self.draft.clone())
    }
}
