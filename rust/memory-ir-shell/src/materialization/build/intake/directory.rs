/// Stable filesystem diagnostics, never a claim that an errored read had no effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FileFailure {
    /// A leaf was not admitted by the pinned path owner.
    Path,
    /// Registration did not identify one directory and two distinct leaves.
    Registration,
    /// The requested product was absent from the registered mapping.
    Mapping,
    /// The opened object was not a regular single-link file.
    Kind,
    /// The operating system rejected an operation.
    Io,
    /// The bounded allocation could not be represented or reserved.
    Allocation,
}

/// One registered object in a trusted directory capability. Not an authority grant.
#[derive(Debug)]
pub struct ProductFile {
    pub(super) reference: neural_stream_memory_ir_core::materialization::build::Product,
    pub(super) leaf: cap_root_core::RootRelativePath,
}

impl ProductFile {
    /// Admit a leaf with the selected owner. Registration authenticity belongs
    /// to the composition root; neither a path nor a digest proves that binding.
    pub fn new(
        reference: neural_stream_memory_ir_core::materialization::build::Product,
        leaf: &std::path::Path,
    ) -> Result<Self, FileFailure> {
        let leaf =
            cap_root_core::RootRelativePath::new_leaf(leaf).map_err(|_error| FileFailure::Path)?;
        Ok(Self { reference, leaf })
    }
}

/// Reads only registered leaves beneath an already open Unix directory.
/// No path discovery, ambient root, symlink traversal, write, or trainer execution.
/// The source registrar and access service are trusted composition-root inputs.
pub struct LocalReader<A> {
    root: std::fs::File,
    entries: [ProductFile; 2],
    access: A,
    failure: Option<FileFailure>,
}

impl<A> LocalReader<A> {
    /// Observe the supplied directory capability; do not open any product.
    pub fn new(
        root: std::fs::File,
        entries: [ProductFile; 2],
        access: A,
    ) -> Result<Self, FileFailure> {
        if !root.metadata().map_err(|_error| FileFailure::Io)?.is_dir()
            || entries[0].leaf == entries[1].leaf
        {
            return Err(FileFailure::Registration);
        }
        Ok(Self {
            root,
            entries,
            access,
            failure: None,
        })
    }

    /// Last filesystem diagnostic. Authority and cancellation failures remain
    /// their original port failures; no raw paths or contents are exposed here.
    #[must_use]
    pub const fn file_failure(&self) -> Option<FileFailure> {
        self.failure
    }
}

impl<A: super::ContentAccessPort> super::ProductReadPort for LocalReader<A> {
    fn read(
        &mut self,
        permit: &neural_stream_memory_ir_core::materialization::build::ReadPermit,
    ) -> Result<super::Returned, crate::materialization::PortFailure> {
        self.failure = None;
        let expected = &permit.inspection().observation().products;
        if !self
            .entries
            .iter()
            .map(|entry| &entry.reference)
            .eq(expected.iter())
        {
            self.failure = Some(FileFailure::Mapping);
            return Err(crate::materialization::PortFailure::Unavailable);
        }
        let mut lease = self.access.enter(permit)?;
        let mut batch = super::regular::Batch {
            permit,
            lease: &mut lease,
            failure: &mut self.failure,
        };
        let admitted_at = batch.checkpoint()?;
        let [tensor, transcript] = &self.entries;
        let first = batch.read(&self.root, tensor, 0)?;
        let second = if first.complete {
            batch.read(&self.root, transcript, 1)?
        } else {
            super::ProductBytes {
                role: transcript.reference.role,
                store: transcript.reference.store,
                complete: false,
                bytes: Vec::new(),
            }
        };
        let products = [first, second];
        batch.checkpoint()?;
        Ok(super::Returned {
            scope: permit.inspection().scope(),
            authority_decision: permit.inspection().authority().decision,
            admitted_at,
            products,
        })
    }
}
