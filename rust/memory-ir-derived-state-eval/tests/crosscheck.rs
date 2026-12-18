//! Cross-check of the derived-state harness against an independent evaluator.
//!
//! The fragment, the evaluator, the comparison and the corpus are separate
//! modules: nothing here calls `rules::derive`, `gold` internals or any Memory
//! IR surface on the independent side. See `tests/crosscheck/fragment.rs` for
//! the fragment and its exclusions, and the crate README for the recorded
//! costs and the keep/revise/stop conclusion.

mod support;

#[path = "crosscheck/compare.rs"]
mod compare;
#[path = "crosscheck/corpus.rs"]
mod corpus;
#[path = "crosscheck/evaluator.rs"]
mod evaluator;
#[path = "crosscheck/fragment.rs"]
mod fragment;
#[path = "crosscheck/tests.rs"]
mod tests;
