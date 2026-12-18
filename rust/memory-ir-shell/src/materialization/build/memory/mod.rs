//! Linux cgroup-v2 observations for this process, not execution authentication.
//!
//! A snapshot does not prove continuous membership, prevent later changes, or
//! identify a native child. Ancestors may impose stricter limits. No requested
//! ceiling is substituted for an observed kernel value.

mod codec;
mod reader;

/// Safe diagnostic without raw paths or kernel contents.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// A kernel object could not be opened, inspected, or read.
    Io,
    /// The descriptor is not on the required kernel filesystem.
    Filesystem,
    /// The complete record exceeds its finite read bound.
    RecordLimit,
    /// The kernel record has an unsupported or ambiguous representation.
    Record,
    /// Membership differs between the two observations.
    MembershipChanged,
    /// The opened group does not list this process exactly once.
    MembershipMismatch,
}

/// Actual values read from the current process's cgroup-v2 directory.
///
/// There is no public constructor, deserializer, or execution-evidence conversion.
///
/// ```compile_fail
/// let fabricated = neural_stream_memory_ir_shell::materialization::build::memory::Observation {
///     process_id: 1,
///     membership_identity: todo!(),
///     maximum_bytes: Some(134217728),
///     swap_maximum_bytes: Some(0),
/// };
/// ```
#[derive(Debug)]
pub struct Observation {
    process_id: u32,
    membership_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    maximum_bytes: Option<u64>,
    swap_maximum_bytes: Option<u64>,
}

impl Observation {
    /// Process whose membership was read. This is not a fresh execution ID.
    #[must_use]
    pub const fn process_id(&self) -> u32 {
        self.process_id
    }

    /// Opaque byte identity of the complete observed membership record.
    #[must_use]
    pub const fn membership_identity(
        &self,
    ) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
        self.membership_identity
    }

    /// This cgroup's memory.max; None represents the kernel's literal `max`.
    #[must_use]
    pub const fn maximum_bytes(&self) -> Option<u64> {
        self.maximum_bytes
    }

    /// This cgroup's memory.swap.max; zero and unlimited remain distinct.
    #[must_use]
    pub const fn swap_maximum_bytes(&self) -> Option<u64> {
        self.swap_maximum_bytes
    }
}

/// Read bounded kernel facts for this process, with descriptor-relative opens.
///
/// Checks procfs/cgroup-v2 filesystem types and rejects symlink traversal beneath
/// their roots. Checks this PID in the opened group's cgroup.procs before and
/// after reading limits, as well as both procfs membership samples. Matching samples
/// do not prove that migration or limit changes were impossible between reads.
/// No native process, authority decision, persistent service, or write occurs.
///
/// # Errors
/// Fails closed on I/O, unsupported records/filesystems, or changed membership.
// r[impl parametric_memory.kernel_memory]
pub fn observe_current() -> Result<Observation, Error> {
    reader::observe()
}
