/// Deterministic fake runtime that replays one scripted typed observation.
pub struct Runtime {
    scripted: crate::looped::GenerationObservation,
    requests: Vec<crate::looped::GenerationRequest>,
    calls: u32,
}

impl Runtime {
    /// Create a fake runtime that has not loaded anything.
    #[must_use]
    pub const fn new(scripted: crate::looped::GenerationObservation) -> Self {
        Self {
            scripted,
            requests: Vec::new(),
            calls: 0,
        }
    }

    /// Generation calls observed by the fake.
    #[must_use]
    pub const fn calls(&self) -> u32 {
        self.calls
    }

    /// Requests observed by the fake.
    #[must_use]
    pub fn requests(&self) -> &[crate::looped::GenerationRequest] {
        &self.requests
    }
}

impl crate::looped::GenerationPort for Runtime {
    fn generate(
        &mut self,
        request: &crate::looped::GenerationRequest,
    ) -> Result<crate::looped::GenerationObservation, &'static str> {
        self.calls = self.calls.saturating_add(1);
        self.requests.push(*request);
        Ok(self.scripted.clone())
    }
}
