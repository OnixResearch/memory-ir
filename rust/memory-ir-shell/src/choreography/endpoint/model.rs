/// Direction of one typed local message step.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LocalDirection {
    /// Send an ordinary value.
    Send,
    /// Receive an ordinary value.
    Receive,
    /// Send an ownership-tracked value.
    SendOwned,
    /// Receive an ownership-tracked value.
    ReceiveOwned,
}

/// Typed metadata for one local send or receive word.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TypedMessageStep {
    pub(super) direction: LocalDirection,
    pub(super) peer: u32,
    pub(super) label: u32,
    pub(super) payload: neural_stream_concatenative_skill_core::ValueType,
    pub(super) owned_value: Option<u32>,
}

impl TypedMessageStep {
    /// Return the local message direction.
    #[must_use]
    pub const fn direction(&self) -> LocalDirection {
        self.direction
    }

    /// Return the peer role number.
    #[must_use]
    pub const fn peer(&self) -> u32 {
        self.peer
    }

    /// Return the message label number.
    #[must_use]
    pub const fn label(&self) -> u32 {
        self.label
    }

    /// Return the checked payload type.
    #[must_use]
    pub const fn payload(&self) -> &neural_stream_concatenative_skill_core::ValueType {
        &self.payload
    }

    /// Return the ownership-tracked value number, when present.
    #[must_use]
    pub const fn owned_value(&self) -> Option<u32> {
        self.owned_value
    }
}

/// One lossless structural mapping of a Choregraph local protocol.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TypedLocalQuotation {
    pub(super) role: u32,
    pub(super) quotation: neural_stream_concatenative_skill_core::Quotation,
    pub(super) steps: Vec<TypedMessageStep>,
    pub(super) branch_count: u32,
    pub(super) terminal_count: u32,
}

impl TypedLocalQuotation {
    /// Return the projected role number.
    #[must_use]
    pub const fn role(&self) -> u32 {
        self.role
    }

    /// Return the bounded concatenative quotation.
    #[must_use]
    pub const fn quotation(&self) -> &neural_stream_concatenative_skill_core::Quotation {
        &self.quotation
    }

    /// Return typed send and receive metadata in quotation order.
    #[must_use]
    pub fn steps(&self) -> &[TypedMessageStep] {
        self.steps.as_slice()
    }

    /// Return the number of branch alternatives.
    #[must_use]
    pub const fn branch_count(&self) -> u32 {
        self.branch_count
    }

    /// Return the number of terminal paths.
    #[must_use]
    pub const fn terminal_count(&self) -> u32 {
        self.terminal_count
    }

    /// Projected quotation data never grants effect authority.
    #[must_use]
    pub const fn effect_authority(&self) -> bool {
        false
    }
}
