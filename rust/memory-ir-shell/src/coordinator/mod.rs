//! Runtime memory-coordination shell: bounded rendering, policy adapters, and ports.
//!
//! The shell renders bounded views, calls one replaceable policy adapter,
//! decodes and admits its draft through the pure core, and executes only
//! admitted reads or ephemeral session updates. Notes enter a rollout buffer;
//! consolidation happens only after the batch boundary through the learned
//! memory-patch operation. No adapter here writes repository memory.

mod adapters;
mod display;
/// Deterministic fake ports for fixture campaigns and tests.
pub mod fake;
/// Deterministic fixture campaign, controls, and evidence rows.
pub mod fixture;
mod flow;
mod intake;
mod ports;

pub use adapters::{
    DeterministicPolicy, ModelPolicy, PROMPT_TEMPLATE, PromptPolicy, draft, parse_completion,
    untried,
};
pub use display::{hex, parse_hex, render, view_lines};
pub use flow::{Episode, Error, Outcome, run, step};
pub use intake::{
    MAX_REPORT_BYTES, PublishedDecision, decode_report, parse_decision, read_published,
};
pub use ports::{
    CompletionPort, MemoryPort, PolicyPort, PolicyRequest, ReadObservation, ReadRequest, Rendered,
};
