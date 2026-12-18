type Kind = neural_stream_memory_ir_core::coordinator::ActionKind;
type Draft = neural_stream_memory_ir_core::coordinator::ActionDraft;

/// Frozen prompt template shared by prompt-backed policies.
pub const PROMPT_TEMPLATE: &str = "Propose at most one typed memory action as `<operation> \
<subject-hex>` or reply `stop`. Allowed operations: inspect-belief, propose-progress-update, \
recall-experience, propose-memory-note. You cannot commit, delete, or approve anything.";

/// Deterministic rule policy that follows a fixed action script.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeterministicPolicy {
    script: Vec<Kind>,
    note: neural_stream_memory_ir_contracts_core::ContentIdentity,
    call_count: u32,
}

impl DeterministicPolicy {
    /// Create a policy that tries each scripted kind on every untried view entry.
    #[must_use]
    pub const fn new(
        script: Vec<Kind>,
        note: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Self {
        Self {
            script,
            note,
            call_count: 0,
        }
    }

    /// Policy calls observed so far.
    #[must_use]
    pub const fn call_count(&self) -> u32 {
        self.call_count
    }
}

impl super::PolicyPort for DeterministicPolicy {
    fn propose(
        &mut self,
        request: &super::PolicyRequest<'_>,
    ) -> Result<Option<Draft>, &'static str> {
        self.call_count = self.call_count.saturating_add(1);
        let next = self
            .script
            .iter()
            .find_map(|kind| untried(request, *kind, self.note).map(|subject| (*kind, subject)));
        Ok(next.map(|(kind, subject)| draft(request.protocol, kind, subject)))
    }
}

/// Prompt policy: renders the frozen template and decodes one completion line.
pub struct PromptPolicy<C: super::CompletionPort> {
    completion: C,
    prompt_bytes: u64,
    call_count: u32,
}

impl<C: super::CompletionPort> PromptPolicy<C> {
    /// Wrap one completion port.
    #[must_use]
    pub const fn new(completion: C) -> Self {
        Self {
            completion,
            prompt_bytes: 0,
            call_count: 0,
        }
    }

    /// Total prompt bytes sent.
    #[must_use]
    pub const fn prompt_bytes(&self) -> u64 {
        self.prompt_bytes
    }

    /// Policy calls observed so far.
    #[must_use]
    pub const fn call_count(&self) -> u32 {
        self.call_count
    }
}

impl<C: super::CompletionPort> super::PolicyPort for PromptPolicy<C> {
    fn propose(
        &mut self,
        request: &super::PolicyRequest<'_>,
    ) -> Result<Option<Draft>, &'static str> {
        self.call_count = self.call_count.saturating_add(1);
        let prompt = format!("{PROMPT_TEMPLATE}\n{}", request.rendered.text);
        let sent = u64::try_from(prompt.len()).map_err(|_error| "prompt too large")?;
        self.prompt_bytes = self.prompt_bytes.saturating_add(sent);
        let completion = self.completion.complete(&prompt)?;
        Ok(completion
            .filter(|text| text.trim() != "stop")
            .map(|text| parse_completion(&text, request.protocol)))
    }
}

/// Decode one `<operation> <subject-hex>` line into an untrusted draft.
#[must_use]
pub fn parse_completion(
    text: &str,
    protocol: &neural_stream_memory_ir_core::coordinator::Protocol,
) -> Draft {
    let mut words = text.split_whitespace();
    let name = words.next().unwrap_or_default();
    let subject = words.next().and_then(super::parse_hex).unwrap_or_else(|| {
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32])
    });
    let operation = neural_stream_memory_ir_core::coordinator::ACTION_KINDS
        .into_iter()
        .find(|kind| kind.operation_name() == name)
        .map_or_else(
            || neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]),
            |kind| protocol.operations.operation(kind),
        );
    debug_assert!(!name.contains(char::is_whitespace));
    debug_assert!(name.is_empty() || text.contains(name));
    Draft {
        protocol: protocol.identity,
        operation_name: name.to_owned(),
        operation,
        subject,
    }
}

/// Parametric policy fixture: private per-action weights rank untried actions.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModelPolicy {
    private_weights: Vec<i32>,
    note: neural_stream_memory_ir_contracts_core::ContentIdentity,
    call_count: u32,
}

impl ModelPolicy {
    /// Create a policy from four weights in protocol order.
    #[must_use]
    pub fn new(
        weights: [i32; 4],
        note: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Self {
        Self {
            private_weights: weights.to_vec(),
            note,
            call_count: 0,
        }
    }

    /// Policy calls observed so far.
    #[must_use]
    pub const fn call_count(&self) -> u32 {
        self.call_count
    }
}

impl super::PolicyPort for ModelPolicy {
    fn propose(
        &mut self,
        request: &super::PolicyRequest<'_>,
    ) -> Result<Option<Draft>, &'static str> {
        self.call_count = self.call_count.saturating_add(1);
        let mut ranked: Vec<(i32, Kind)> = neural_stream_memory_ir_core::coordinator::ACTION_KINDS
            .into_iter()
            .zip(self.private_weights.iter().copied())
            .filter(|(_, weight)| weight.is_positive())
            .map(|(kind, weight)| (weight, kind))
            .collect();
        ranked.sort_by(|left, right| right.cmp(left));
        let next = ranked.iter().find_map(|(_, kind)| {
            untried(request, *kind, self.note).map(|subject| (*kind, subject))
        });
        Ok(next.map(|(kind, subject)| draft(request.protocol, kind, subject)))
    }
}

/// First view entry of one kind that no earlier proposal targeted.
#[must_use]
pub fn untried(
    request: &super::PolicyRequest<'_>,
    kind: Kind,
    note: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Option<neural_stream_memory_ir_contracts_core::ContentIdentity> {
    let subjects: Vec<neural_stream_memory_ir_contracts_core::ContentIdentity> = match kind.view() {
        Some(neural_stream_memory_ir_core::coordinator::ViewKind::Belief) => request
            .views
            .belief
            .iter()
            .map(|entry| entry.content_identity)
            .collect(),
        Some(neural_stream_memory_ir_core::coordinator::ViewKind::Progress) => request
            .views
            .progress
            .iter()
            .map(|item| item.identity)
            .collect(),
        Some(neural_stream_memory_ir_core::coordinator::ViewKind::Experience) => request
            .views
            .experience
            .iter()
            .map(|item| item.content_identity)
            .collect(),
        None => vec![note],
    };
    debug_assert!(kind.view().is_some() || subjects.len() == 1);
    subjects.into_iter().find(|subject| {
        !request
            .history
            .iter()
            .any(|entry| entry.proposal.kind == kind && entry.proposal.subject == *subject)
    })
}

/// Build one draft bound to the frozen protocol.
#[must_use]
pub fn draft(
    protocol: &neural_stream_memory_ir_core::coordinator::Protocol,
    kind: Kind,
    subject: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Draft {
    Draft {
        protocol: protocol.identity,
        operation_name: kind.operation_name().to_owned(),
        operation: protocol.operations.operation(kind),
        subject,
    }
}
