//! Imperative adapters for learned memory-patch proposals and external promotion.

pub mod fixture;
mod flow;
mod issue;
mod ports;

pub use flow::{CompileInput, ExecutionReceipt, compile, execute_promotion};
pub use issue::Error;
pub use ports::{PromotionObservation, PromotionPort, ProposalPort};
