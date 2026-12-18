//! Frozen data-only compiler and bounded successor evaluation policy.
//! Candidate programs cannot encode host calls, task keys, or evaluator code.
mod compiler;
mod corpus;
pub use corpus::{admit_split, task, Task};
mod evaluation;
mod model;
mod portfolio;
mod selection;
mod traces;
pub use selection::{
    close_portfolios, evaluate_gate, prefer, prescreen_prunes, preserves_quality, select_tasks,
};

pub use compiler::{admit_program, compile};
pub use evaluation::{assess, compare, complete, replay, score};
pub use model::{Contract, Gains, Input, Observation, Output, Program, Record, Score, Work};
pub use portfolio::{merge, productivity, propose, propose_with_view, Branch, Family, MergePlan};
pub use traces::{surface_risk, trace_view, Disclosure, Risk, Span, TraceView};

/// Largest complete replay admitted by the preregistered cohort.
pub const MAX_TASKS: usize = 32;
/// Largest input evidence list.
pub const MAX_RECORDS: usize = 8;
