/// Frozen pilot cohort member.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum CohortMember {
    /// Primary 1.4B Thinking candidate.
    ThinkingCandidate,
    /// 1.4B base architecture and SFT control.
    BaseControl,
    /// Conditional 2.6B Thinking upper bound.
    UpperBound,
}

/// Revision reference supplied by an adapter configuration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RevisionPin {
    /// One immutable 20-byte commit identity. The all-zero null commit names
    /// no commit, and admission refuses it as a mutable revision.
    Commit([u8; 20]),
    /// A branch, tag, or malformed reference.
    Mutable,
}

impl RevisionPin {
    /// Parse exactly forty lowercase hexadecimal digits; anything else is mutable.
    /// The null object id parses as the all-zero commit, which admission refuses.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let bytes = text.as_bytes();
        if bytes.len() != 40 {
            return Self::Mutable;
        }
        let mut commit = [0_u8; 20];
        for (slot, pair) in commit.iter_mut().zip(bytes.chunks_exact(2)) {
            let (Some(high), Some(low)) = (nibble(pair[0]), nibble(pair[1])) else {
                return Self::Mutable;
            };
            *slot = (high << 4) | low;
        }
        debug_assert_eq!(bytes.len(), 40);
        debug_assert_eq!(commit.len(), 20);
        Self::Commit(commit)
    }
}

/// Review state of custom inference code.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CodeReview {
    /// Reviewed exact code bytes.
    Reviewed(neural_stream_memory_ir_contracts_core::ContentIdentity),
    /// No completed review.
    Unreviewed,
}

/// Pin state of the inference runtime cohort.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuntimePin {
    /// Exact runtime, lock, backend, precision, hardware, and restore identity.
    Pinned(neural_stream_memory_ir_contracts_core::ContentIdentity),
    /// No admitted runtime cohort.
    Unpinned,
}

/// One frozen registry row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Registration {
    /// Cohort member.
    pub member: CohortMember,
    /// Canonical repository name identity.
    pub repository: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Approved immutable revision.
    pub revision: [u8; 20],
    /// Configuration, weight, tokenizer, and chat-template manifest identity.
    pub files: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// License, notice, and intended-use warning identity.
    pub notice: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Custom inference code review.
    pub code: CodeReview,
    /// Runtime cohort pin.
    pub runtime: RuntimePin,
}

/// Shell observation prepared before custom code or weights load.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Observation {
    /// Requested cohort member.
    pub member: CohortMember,
    /// Observed repository name identity.
    pub repository: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Configured revision reference.
    pub revision: RevisionPin,
    /// Observed file-manifest identity.
    pub files: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Observed license, notice, and warning identity.
    pub notice: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
    /// Observed custom inference code identity.
    pub code: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Observed runtime cohort identity.
    pub runtime: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Proof that one observation matched one complete frozen registry row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Admission {
    member: CohortMember,
    revision: [u8; 20],
    code: neural_stream_memory_ir_contracts_core::ContentIdentity,
    runtime: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

impl Admission {
    /// Admitted cohort member.
    #[must_use]
    pub const fn member(&self) -> CohortMember {
        self.member
    }

    /// Admitted immutable revision.
    #[must_use]
    pub const fn revision(&self) -> [u8; 20] {
        self.revision
    }

    /// Reviewed inference-code identity.
    #[must_use]
    pub const fn code(&self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.code
    }

    /// Pinned runtime identity.
    #[must_use]
    pub const fn runtime(&self) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.runtime
    }
}

/// Admit one observed source against the frozen registry before any load.
///
/// The all-zero digest is the absent identity: a row that binds it as the
/// repository, file manifest, notice, reviewed code, or runtime pin admits
/// nothing, even against an observation of the same absent identity. The
/// all-zero null commit names no commit and pins no revision. A source
/// registered by more than one row admits nothing, so registry order never
/// chooses the facts it is held to.
pub fn admit_source(
    registry: &[Registration],
    observed: &Observation,
) -> Result<Admission, super::Error> {
    let RevisionPin::Commit(revision) = observed.revision else {
        return Err(super::Error::MutableRevision);
    };
    if revision == [0; 20] {
        return Err(super::Error::MutableRevision);
    }
    let mut matching = registry.iter().filter(|row| {
        row.member == observed.member
            && row.repository == observed.repository
            && row.revision == revision
    });
    let row = matching.next().ok_or(super::Error::UnregisteredSource)?;
    if matching.next().is_some() || is_unbound(row.repository) {
        return Err(super::Error::UnregisteredSource);
    }
    if is_unbound(row.files) || row.files != observed.files {
        return Err(super::Error::FilesChanged);
    }
    if row.notice.is_none_or(is_unbound) || row.notice != observed.notice {
        return Err(super::Error::NoticeMissing);
    }
    let code = match row.code {
        CodeReview::Reviewed(code) if !is_unbound(code) => code,
        CodeReview::Reviewed(_) | CodeReview::Unreviewed => {
            return Err(super::Error::CodeUnreviewed);
        }
    };
    if code != observed.code {
        return Err(super::Error::CodeChanged);
    }
    let runtime = match row.runtime {
        RuntimePin::Pinned(runtime) if !is_unbound(runtime) => runtime,
        RuntimePin::Pinned(_) | RuntimePin::Unpinned => {
            return Err(super::Error::RuntimeUnpinned);
        }
    };
    if runtime != observed.runtime {
        return Err(super::Error::RuntimeDrift);
    }
    debug_assert_eq!(row.revision, revision);
    debug_assert_eq!(row.files, observed.files);
    Ok(Admission {
        member: row.member,
        revision,
        code,
        runtime,
    })
}

/// Return whether an identity is the all-zero absent sentinel.
fn is_unbound(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> bool {
    identity.digest_bytes() == [0; 32]
}

const fn nibble(byte: u8) -> Option<u8> {
    if byte.is_ascii_digit() {
        return byte.checked_sub(b'0');
    }
    if !matches!(byte, b'a'..=b'f') {
        return None;
    }
    match byte.checked_sub(b'a') {
        Some(offset) => offset.checked_add(10),
        None => None,
    }
}
