use std::os::unix::fs::DirBuilderExt;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TEST_DIRECTORY: AtomicU64 = AtomicU64::new(0);

pub struct Lease {
    pub checkpoints: std::rc::Rc<std::cell::Cell<usize>>,
    pub fail_at: Option<usize>,
    pub now: i64,
}

impl neural_stream_memory_ir_shell::materialization::build::ContentLease for Lease {
    fn checkpoint(&mut self) -> Result<i64, super::native_fixture::PortFailure> {
        let index = self.checkpoints.get();
        self.checkpoints.set(
            index
                .checked_add(1)
                .ok_or(super::native_fixture::PortFailure::Unavailable)?,
        );
        if self.fail_at == Some(index) {
            return Err(super::native_fixture::PortFailure::AuthorityRevoked);
        }
        Ok(self.now)
    }
}

impl neural_stream_memory_ir_shell::materialization::build::ContentAccessPort for Lease {
    type Lease<'a> = &'a mut Self;
    fn enter(
        &mut self,
        _permit: &neural_stream_memory_ir_core::materialization::build::ReadPermit,
    ) -> Result<Self::Lease<'_>, super::native_fixture::PortFailure> {
        // Controlled authority only. Real file effects do not authenticate it.
        Ok(self)
    }
}

impl neural_stream_memory_ir_shell::materialization::build::ContentLease for &mut Lease {
    fn checkpoint(&mut self) -> Result<i64, super::native_fixture::PortFailure> {
        neural_stream_memory_ir_shell::materialization::build::ContentLease::checkpoint(*self)
    }
}

pub struct Files {
    pub path: std::path::PathBuf,
}

impl Files {
    pub fn new(label: &str) -> super::native_fixture::TestResult<Self> {
        cap_root_core::RootRelativePath::new_leaf(label).map_err(|error| error.to_string())?;
        let path = std::env::temp_dir().join(format!(
            "neural-product-test-{}-{label}-{}",
            std::process::id(),
            NEXT_TEST_DIRECTORY.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .map_err(|error| error.to_string())?;
        let value = Self { path };
        value.write("tensor", b"opaque tensor bytes")?;
        value.write("transcript", b"opaque transcript bytes")?;
        Ok(value)
    }

    pub fn write(&self, leaf: &str, bytes: &[u8]) -> super::native_fixture::TestResult {
        std::fs::write(self.path.join(leaf), bytes).map_err(|error| error.to_string())
    }

    pub fn root(&self) -> super::native_fixture::TestResult<std::fs::File> {
        std::fs::File::open(&self.path).map_err(|error| error.to_string())
    }

    pub fn reader(
        &self,
        case: &super::read_fixture::Case,
        access: Lease,
    ) -> super::native_fixture::TestResult<
        neural_stream_memory_ir_shell::materialization::build::LocalReader<Lease>,
    > {
        neural_stream_memory_ir_shell::materialization::build::LocalReader::new(
            self.root()?,
            entries(case)?,
            access,
        )
        .map_err(|error| format!("{error:?}"))
    }

    pub fn finish(&self) -> super::native_fixture::TestResult {
        std::fs::remove_dir_all(&self.path).map_err(|error| error.to_string())
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        if self.path.exists() {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}

pub fn entries(
    case: &super::read_fixture::Case,
) -> super::native_fixture::TestResult<
    [neural_stream_memory_ir_shell::materialization::build::ProductFile; 2],
> {
    let products = &case.checked.inspection().observation().products;
    let [tensor, transcript] = products.as_slice() else {
        return Err("two products".into());
    };
    Ok([
        neural_stream_memory_ir_shell::materialization::build::ProductFile::new(
            *tensor,
            std::path::Path::new("tensor"),
        )
        .map_err(|error| format!("{error:?}"))?,
        neural_stream_memory_ir_shell::materialization::build::ProductFile::new(
            *transcript,
            std::path::Path::new("transcript"),
        )
        .map_err(|error| format!("{error:?}"))?,
    ])
}

pub fn access() -> Lease {
    Lease {
        checkpoints: std::rc::Rc::new(std::cell::Cell::new(0)),
        fail_at: None,
        now: 104,
    }
}
