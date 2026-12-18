//! Learned latent memory stores: manifests, re-encode plans, and read routing.
//!
//! A learned latent memory store is a persistent derivative of admitted
//! sources. A trained encoder turned each source into reusable embeddings
//! once, and a trained retriever builds a fixed number of query-dependent rows
//! from them in the input-embedding space of a frozen reader model, which
//! answers from those rows instead of from text. The rows are opaque to the
//! IR. A store is not a parametric patch: the reader's weights never change.
//!
//! A store binds the exact content of each source it encoded. When a source
//! changes or is retracted or invalidated,
//! [`plan_store_remediation`](crate::latent::plan_store_remediation) blocks
//! new reads and plans a re-encoding of exactly the sources still admitted,
//! at their current content.
//! [`admit_reencoded`](crate::latent::admit_reencoded) admits a re-encoding
//! as a new store against the store it re-encodes, from the two manifests
//! alone, and [`ReencodePlan::accepts`](crate::latent::ReencodePlan::accepts)
//! checks once that it answers the plan; the new store must be evaluated
//! again. A changed reader, encoder, retriever, or policy, a source missing
//! from the snapshot, or the loss of every source retires the store instead.
//!
//! [`decide_store_route`](crate::latent::decide_store_route) lets a store's
//! rows be read only under the exact current reader, encoder, retriever, and
//! policy, with its admitted sources unchanged, a promoted status whose bound
//! evaluation passed, and current authority; loading rows proves none of
//! these. A denial issues no permit, and the explicit memory of the store's
//! admitted sources, admitted on its own, stays the answer path.
//!
//! This core never runs an encoder, retriever, or reader. It loads no weights
//! or rows and hashes nothing: the shell binds every identity to observed
//! immutable content, and admission proves neither that the encodings exist
//! nor that the evaluation report passed. Whether a store helps is not decided
//! here either: the frozen three-arm `memory_benefit` verdict is unchanged, and
//! a store is judged by the separate matched latent arm of `memory_benefit`.

mod admission;
mod model;
mod remediation;
mod routing;

pub use admission::{admit_reencoded, admit_store};
pub use model::{
    ComponentBinding, EncodedSource, Error, LatentStore, ReencodeError, RowShape, StoreDraft,
    StoreStatus,
};
pub use remediation::{
    plan_store_remediation, ReencodePlan, RetirePlan, StoreAction, StoreCause, StoreContext,
    StoreRemediation,
};
pub use routing::{
    decide_store_route, ReadPermit, RouteAuthority, RouteDecision, RouteDenial, RouteEvidence,
    RouteRequest,
};

/// Most sources one store may encode, inclusive.
pub const MAX_SOURCES: usize = 1024;

/// Most rows the retriever may build for one query, inclusive.
pub const MAX_ROWS: u32 = 1024;

/// Widest reader input embedding a row may have, inclusive.
pub const MAX_EMBEDDING_DIMENSION: u32 = 65_536;
