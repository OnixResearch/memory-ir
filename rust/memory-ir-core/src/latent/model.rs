/// One source a store encodes, at the exact content its encoder read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EncodedSource {
    /// Repository artifact identity, independent of its content identity.
    pub artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
    /// Exact source content the encoder read.
    pub content: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Trained weights of one store component, with their complete recipe.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ComponentBinding {
    /// Exact trained weights.
    pub weights: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Complete identities of the training recipe that produced the weights,
    /// not proof that it ran.
    pub training: crate::materialization::TrainingBinding,
}

/// Rows the retriever builds for each query, and the width of each row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RowShape {
    /// Rows built for one query, from one to [`super::MAX_ROWS`].
    pub rows: u32,
    /// Width of the reader's input embedding, which each row fills, from one
    /// to [`super::MAX_EMBEDDING_DIMENSION`].
    pub embedding_dimension: u32,
}

/// Candidate store manifest supplied by an inbound adapter.
///
/// The identity binds canonical bytes outside this core. Structural admission
/// alone does not establish that the encodings exist, that these weights made
/// them, or that the evaluation report passed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoreDraft {
    /// Exact identity of this immutable store manifest.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact immutable repository epoch the sources were read at.
    pub repository_epoch: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Every encoded source at its exact content, not merely a count.
    pub sources: alloc::vec::Vec<EncodedSource>,
    /// Trained encoder that turned each source into reusable embeddings.
    pub encoder: ComponentBinding,
    /// Trained retriever that builds the query-dependent rows.
    pub retriever: ComponentBinding,
    /// Exact frozen reader model that answers from the rows.
    pub reader: crate::patch::ModelIdentity,
    /// Rows per query and their embedding width.
    pub shape: RowShape,
    /// Encoding and admission policy.
    pub policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exact evaluation report; its identity does not imply that it passed.
    pub evaluation_report: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// The store this draft re-encodes, present only for a re-encoding, which
    /// is admitted against that store through
    /// [`admit_reencoded`](super::admit_reencoded); that it answers a given
    /// re-encode plan is checked separately, with
    /// [`ReencodePlan::accepts`](super::ReencodePlan::accepts). `None`
    /// declares a new store.
    pub reencodes: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

/// Structurally admitted store manifest with immutable, complete bindings.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LatentStore(pub(super) StoreDraft);

impl LatentStore {
    /// Inspect the immutable bindings, with sources ordered by artifact. This
    /// grants no read authority.
    #[must_use]
    pub const fn bindings(&self) -> &StoreDraft {
        &self.0
    }
}

/// Distinct lifecycle labels for observed store receipts.
///
/// A manifest has no implicit lifecycle label. In particular, admission does
/// not produce `Encoded`, `Verified`, or `Promoted` evidence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoreStatus {
    /// Encoding was observed, but verification did not complete.
    Encoded,
    /// Verification was observed, with no promotion claim.
    Verified,
    /// External promotion was observed.
    Promoted,
    /// Store disablement was observed.
    Disabled,
    /// A source, component, or policy is no longer admissible.
    Tainted,
}

/// Deterministic store manifest or remediation input rejection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// A required caller-supplied identity is the all-zero absent sentinel.
    MissingIdentity(&'static str),
    /// The source collection is empty or exceeds [`super::MAX_SOURCES`].
    InvalidSourceCount,
    /// Two encoded sources name the same artifact.
    DuplicateSource,
    /// The row count or embedding dimension is zero or exceeds its bound.
    InvalidShape,
    /// Snapshot observations exceed [`super::MAX_SOURCES`] or repeat an
    /// artifact.
    InvalidObservationSet,
    /// A supplied observation names an artifact the store does not encode.
    UnexpectedObservation,
    /// A draft that re-encodes another store was submitted on its own; it is
    /// admitted only against the store it re-encodes, through
    /// [`admit_reencoded`](super::admit_reencoded).
    UnverifiedReencoding,
    /// A draft is not a re-encoding of the store it was admitted against.
    Reencode(ReencodeError),
}

/// Why a draft is not a re-encoding of a store, or why a re-encoded store does
/// not answer a re-encode plan.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReencodeError {
    /// The draft or store names another store as the one it re-encodes, or
    /// none: not the store it is admitted against, or not the store a plan
    /// re-encodes.
    PredecessorMismatch,
    /// The draft reuses the identity of the store it re-encodes.
    IdentityReused,
    /// The draft binds a source the store it re-encodes did not encode; a
    /// re-encoding keeps, updates, or drops sources, but never adds one.
    AddedSource,
    /// The draft binds a source at content the store it re-encodes did not
    /// encode, at that store's repository epoch, which cannot hold both
    /// contents.
    EpochReused,
    /// The draft changes the encoder, retriever, reader, row shape, or policy;
    /// that makes a new store, not a re-encoding.
    ComponentMismatch,
    /// The draft reuses the evaluation report of the store it re-encodes; a
    /// re-encoded store must be evaluated again.
    EvaluationReused,
    /// The store does not bind exactly the plan's sources at their current
    /// content, so it does not answer that plan.
    SourceMismatch,
}
