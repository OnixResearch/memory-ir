//! Actual admitted two-child merges; odd children are promoted unchanged.

#[path = "tree/leaves.rs"]
mod leaves;
pub(super) use leaves::*;
#[path = "tree/metadata.rs"]
mod metadata;
#[path = "tree/raw.rs"]
mod raw;
pub(super) use raw::*;
#[path = "tree/merge.rs"]
mod merge;
pub(super) use merge::*;
#[path = "tree/stale.rs"]
mod stale;
pub use stale::*;
#[path = "tree/build.rs"]
mod build;
pub use build::*;

pub struct Built {
    pub root: Node,
    pub original: super::super::SourceSelection,
    pub plan: neural_stream_memory_ir_core::summary_zoom::evaluation::Plan,
}

pub struct Node {
    pub first: usize,
    pub last: usize,
    pub kind: Kind,
}

#[derive(Clone, Copy)]
pub(crate) struct NodeSpan {
    first: usize,
    last: usize,
}

impl NodeSpan {
    /// Frozen E0 predecessor sources, the pair superseded by the E1 cohort.
    pub(crate) const fn predecessor_pair() -> Self {
        Self { first: 2, last: 3 }
    }

    pub(crate) fn full(eligible_len: usize) -> Result<Self, &'static str> {
        let last = eligible_len.checked_sub(1).ok_or("empty source interval")?;
        Ok(Self { first: 0, last })
    }
}

pub enum Kind {
    Raw(usize),
    Summary {
        artifact: neural_stream_memory_ir_contracts_core::ArtifactId,
        epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
        candidate: Box<neural_stream_memory_ir_core::summary_zoom::Candidate>,
    },
}
