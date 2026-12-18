/// Ordered record sensitivity shared by repository query and task-image admission.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Sensitivity {
    /// Public record.
    Public,
    /// Internal record available to an authenticated principal.
    Internal,
    /// Restricted record requiring an explicit higher ceiling.
    Restricted,
}

/// One validated non-empty artifact identity.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ArtifactId(alloc::string::String);

impl ArtifactId {
    /// Validate and create an artifact identity.
    pub fn parse(
        value: impl Into<alloc::string::String>,
    ) -> Result<Self, crate::rejection::DomainError> {
        let value = value.into();
        if value.is_empty() {
            return Err(crate::rejection::DomainError::EmptyField("artifact_id"));
        }
        Ok(Self(value))
    }

    /// Return the identity text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A caller-supplied BLAKE3 content identity.
///
/// The core does not hash bytes. A shell must bind these bytes to observed
/// content before it requests a domain decision.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ContentIdentity([u8; 32]);

impl ContentIdentity {
    /// Construct an identity from an already verified 32-byte digest.
    #[must_use]
    pub const fn from_digest(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Return the digest bytes.
    #[must_use]
    pub const fn digest_bytes(self) -> [u8; 32] {
        self.0
    }
}

/// Bounded count of graph or planning items.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ItemCount(u64);

impl ItemCount {
    /// Construct an already bounded item count.
    #[must_use]
    pub const fn from_items(value: u64) -> Self {
        Self(value)
    }

    /// Return the item count.
    #[must_use]
    pub const fn items(self) -> u64 {
        self.0
    }
}

/// Fixed-point score constrained to `[0, SCORE_SCALE]`.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ScorePpm(u32);

impl ScorePpm {
    /// Validate and create a fixed-point score.
    pub const fn from_score_ppm(value: u32) -> Result<Self, crate::rejection::DomainError> {
        if value > crate::SCORE_SCALE {
            return Err(crate::rejection::DomainError::ScoreOutOfRange { value });
        }
        Ok(Self(value))
    }

    /// Return the fixed-point value.
    #[must_use]
    pub const fn score_ppm(self) -> u32 {
        self.0
    }
}

/// Confidence is the estimated likelihood that an artifact is correct.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Confidence(ScorePpm);

impl Confidence {
    /// Validate and create confidence.
    pub fn from_confidence_ppm(value: u32) -> Result<Self, crate::rejection::DomainError> {
        ScorePpm::from_score_ppm(value).map(Self)
    }

    /// Return confidence in parts per million.
    #[must_use]
    pub const fn confidence_ppm(self) -> u32 {
        self.0.score_ppm()
    }
}

/// Salience is the artifact's current usefulness priority.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Salience(ScorePpm);

impl Salience {
    /// Validate and create salience.
    pub fn from_salience_ppm(value: u32) -> Result<Self, crate::rejection::DomainError> {
        ScorePpm::from_score_ppm(value).map(Self)
    }

    /// Return salience in parts per million.
    #[must_use]
    pub const fn salience_ppm(self) -> u32 {
        self.0.score_ppm()
    }
}
