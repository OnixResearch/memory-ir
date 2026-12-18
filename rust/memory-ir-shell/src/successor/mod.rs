//! Bounded data-only successor study. Concrete adapters are selected by `run`.
mod application;
mod artifacts;
mod controls;
mod execution;
mod lineage;
mod model;
mod trial;

pub use application::run;
pub use artifacts::{canonical, check_canonical};
pub use model::{Campaign, Error};

/// Strict two-byte data grammar. Extra bytes cannot encode benchmark keys or code.
pub fn decode_program(
    bytes: &[u8],
) -> Result<neural_stream_memory_ir_core::successor::study::Program, Error> {
    if bytes.len() != 2 {
        return Err(Error::Binding);
    }
    Ok(
        neural_stream_memory_ir_core::successor::study::admit_program(
            neural_stream_memory_ir_core::successor::study::Program {
                retrieval: bytes[0],
                proposal: bytes[1],
            },
        )?,
    )
}

/// External evaluator port. Candidates receive no task, oracle, or key accessor.
pub trait ReplayPort {
    /// Execute one compiler against the selected externally owned split.
    fn replay(
        &mut self,
        program: neural_stream_memory_ir_core::successor::study::Program,
        split: u8,
    ) -> Result<neural_stream_memory_ir_core::successor::study::Observation, Error>;
}
