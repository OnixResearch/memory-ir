/// Complete wiring offered to the composition root.
pub struct Wiring<F, G> {
    /// Frozen source registry.
    pub registry: Vec<neural_stream_memory_ir_core::looped::Registration>,
    /// Shell source observation prepared before any load.
    pub observed: neural_stream_memory_ir_core::looped::Observation,
    /// Injected generation runtime.
    pub port: G,
    /// Bound invocation settings.
    pub settings: super::Settings,
    /// Proposer used while Ouro stays inactive.
    pub fallback: F,
}

/// Proposer chosen by the one visible composition root.
pub struct Selected<F, G> {
    fallback: F,
    ouro: Option<super::Proposer<G>>,
}

impl<F, G> Selected<F, G> {
    /// Whether the Ouro adapter was selected.
    #[must_use]
    pub const fn is_ouro(&self) -> bool {
        self.ouro.is_some()
    }

    /// The selected Ouro adapter, when active.
    #[must_use]
    pub const fn ouro(&self) -> Option<&super::Proposer<G>> {
        self.ouro.as_ref()
    }
}

impl<F: crate::patch::ProposalPort, G: super::GenerationPort> crate::patch::ProposalPort
    for Selected<F, G>
{
    fn propose(
        &mut self,
        request: &neural_stream_memory_ir_core::patch::ModelRequest,
    ) -> Result<neural_stream_memory_ir_core::patch::ProposalDraft, &'static str> {
        if let Some(proposer) = self.ouro.as_mut() {
            return proposer.propose(request);
        }
        self.fallback.propose(request)
    }
}

/// Select Ouro only for an admitted decision whose exact source and bound
/// settings also admit.
pub fn select<F: crate::patch::ProposalPort, G: super::GenerationPort>(
    decision: neural_stream_memory_ir_core::looped::Decision,
    wiring: Wiring<F, G>,
) -> Selected<F, G> {
    let Wiring {
        registry,
        observed,
        port,
        settings,
        fallback,
    } = wiring;
    let is_admitted = matches!(
        decision,
        neural_stream_memory_ir_core::looped::Decision::Admitted
    );
    let ouro = if is_admitted {
        super::Proposer::admit(&registry, &observed, port, settings).ok()
    } else {
        None
    };
    debug_assert!(is_admitted || ouro.is_none());
    debug_assert!(!registry.is_empty() || ouro.is_none());
    Selected { fallback, ouro }
}
