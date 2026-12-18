//! Write-once invocation reservations in one externally registered directory.
//! No authority, input custody, execution, root registration, or reclamation.

#[cfg(test)]
#[path = "reservation/tests.rs"]
mod tests;

/// Reservation failure, including actual owner observations after partial effects.
#[derive(Debug)]
pub enum Error {
    /// The supplied file is not a usable directory.
    Directory,
    /// The invocation is the all-zero absent identity. Nothing was published.
    AbsentInvocation,
    /// The fixed request could not be classified; no successful reservation inferred.
    Classification(durable_file_publication::core::ClassificationError),
    /// Includes existing entries, stage collisions, and uncertain durability.
    Publication(durable_file_publication::core::Classification),
}

/// Observed synchronized intent, not permission or proof of execution.
/// Dropping this value does not delete or release the durable reservation.
pub struct Reserved {
    report: durable_file_publication::core::Classification,
}

impl Reserved {
    const fn from_report(
        report: durable_file_publication::core::Classification,
    ) -> Result<Self, Error> {
        match &report.disposition {
            durable_file_publication::core::PublicationDisposition::CommittedAndParentSynchronized => Ok(Self { report }),
            _ => Err(Error::Publication(report)),
        }
    }

    /// Retained mechanical evidence. Opaque invocation names are not credentials.
    #[must_use]
    pub const fn report(&self) -> &durable_file_publication::core::Classification {
        &self.report
    }
}

/// Concrete local replay storage using the already admitted publication owner.
/// The composition root must exclusively control and durably register this exact
/// directory across all executors and restarts. Deletion, replacement, rollback,
/// other roots, remote filesystems, and privileged interference are not prevented.
/// Kernel I/O has no hard deadline. Use only the admitted local storage service.
pub struct Ledger {
    directory: durable_file_publication::shell::LinuxDirectory,
}

impl Ledger {
    /// Own an already opened directory; do not discover or create a default root.
    pub fn new(directory: std::fs::File) -> Result<Self, Error> {
        let directory =
            durable_file_publication::shell::LinuxDirectory::from_open_directory(directory)
                .map_err(|_error| Error::Directory)?;
        Ok(Self { directory })
    }

    /// Reserve before dispatch. Accept only payload sync, no-replace rename and
    /// parent sync. All failures deny dispatch; callers must not retry uncertainty.
    /// Never infer that an existing marker represents a completed or safe job.
    /// The all-zero absent invocation names no job and is refused first.
    // r[impl parametric_memory.replay_reservation]
    pub fn reserve(
        &mut self,
        invocation: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<Reserved, Error> {
        if invocation.digest_bytes() == [0; 32] {
            return Err(Error::AbsentInvocation);
        }
        let leaf = blake3::Hash::from_bytes(invocation.digest_bytes())
            .to_hex()
            .to_string();
        let mut names = Name {
            leaf: format!(".{leaf}.stage"),
        };
        let payload = b"neural-execution-reservation-v1\n";
        let request = durable_file_publication::core::PublicationRequest {
            destination_leaf: leaf,
            payload_bytes: payload.len(),
            maximum_payload_bytes: payload.len(),
            collision_attempt_limit: 1,
            final_mode: 0o600,
            replacement: durable_file_publication::core::ReplacementMode::NoReplace,
            durability: durable_file_publication::core::DurabilityMode::DurabilityRequired,
        };
        debug_assert_eq!(request.destination_leaf.len(), 64);
        debug_assert_ne!(request.destination_leaf, names.leaf);
        let report = durable_file_publication::shell::publish_one_file(
            &mut self.directory,
            &mut names,
            &request,
            payload,
        )
        .map_err(Error::Classification)?;
        Reserved::from_report(report)
    }
}

struct Name {
    leaf: String,
}

impl durable_file_publication::shell::StageNameSource for Name {
    fn next_stage_leaf(&mut self) -> String {
        self.leaf.clone()
    }
}
