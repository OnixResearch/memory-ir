#[path = "custody/audit.rs"]
mod audit_tests;
#[path = "custody/capture_proofs.rs"]
mod capture_proofs;
#[path = "custody/duplicate.rs"]
mod duplicate;
#[path = "custody/header.rs"]
mod header;
#[path = "custody/historical.rs"]
pub(crate) mod historical;
#[path = "custody/large.rs"]
mod large;
#[path = "custody/removal.rs"]
pub(crate) mod removal;
#[path = "custody/write.rs"]
mod write;

type TestResult<T> = super::super::fixture::TestResult<T>;

fn digest(bytes: &[u8]) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *blake3::hash(bytes).as_bytes(),
    )
}

pub(crate) const fn authority() -> neural_stream_memory_ir_core::summary_zoom::storage::Authority {
    neural_stream_memory_ir_core::summary_zoom::storage::Authority {
        decision_identity: super::super::super::support::id(88),
        policy_identity: super::super::super::support::id(40),
        observed_at: 100,
        valid_until: 200,
        current_time: 110,
        is_current: true,
        can_store: true,
        can_export: false,
        can_audit: true,
    }
}

fn item(
    content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    is_source: bool,
) -> neural_stream_memory_ir_core::summary_zoom::storage::Item {
    neural_stream_memory_ir_core::summary_zoom::storage::Item {
        content_identity,
        review_identity: super::super::super::support::id(75),
        rights: neural_stream_memory_ir_core::summary_zoom::storage::Rights::Cleared,
        status: if is_source {
            neural_stream_memory_ir_core::summary_zoom::storage::Status::SourceCurrent
        } else {
            neural_stream_memory_ir_core::summary_zoom::storage::Status::DerivedCurrent
        },
        sensitivity: neural_stream_memory_ir_core::summary_zoom::storage::Sensitivity::Restricted,
        is_purge_eligible: true,
        is_use_reviewed: true,
        recorded: neural_stream_memory_ir_core::summary_zoom::storage::Retention::Allowed,
        current: neural_stream_memory_ir_core::summary_zoom::storage::Retention::Allowed,
    }
}

fn items(
    host: &super::super::super::ingestion_support::TestHost,
) -> TestResult<(
    Vec<neural_stream_memory_ir_core::summary_zoom::storage::Item>,
    Vec<neural_stream_memory_ir_core::summary_zoom::storage::Item>,
)> {
    let source = host
        .source_records
        .iter()
        .map(|record| item(record.content_identity, true))
        .collect();
    let candidate = &host.canonical[0].1;
    let admission = serde_json::to_vec(host.admission_receipts.last().ok_or("admission receipt")?)
        .map_err(|_| "admission encode")?;
    let repository = serde_json::to_vec(
        host.repository_receipts
            .last()
            .ok_or("repository receipt")?,
    )
    .map_err(|_| "repository encode")?;
    let derived = vec![
        item(candidate.content_identity(), false),
        item(candidate.manifest_identity(), false),
        item(digest(&admission), false),
        item(digest(&repository), false),
        item(digest(b"cached projection"), false),
    ];
    debug_assert!(host.source_records.len() <= 64);
    debug_assert_ne!(candidate.content_identity(), candidate.manifest_identity());
    Ok((source, derived))
}

pub(crate) fn placement(
    host: &super::super::super::ingestion_support::TestHost,
) -> TestResult<neural_stream_memory_ir_shell::summary_zoom::custody::Placement> {
    let (sources, derived) = items(host)?;
    neural_stream_memory_ir_shell::summary_zoom::custody::Placement::new(
        sources,
        derived,
        authority(),
    )
    .map_err(|_| "reviewed placement")
}

/// Name every inventoried vault copy as a required copy, as a caller must
/// before it computes the identity of the retention request it submits.
pub(crate) fn name_vault_copies(
    facts: &mut neural_stream_memory_ir_core::retention::Request,
    inventory: &neural_stream_memory_ir_shell::summary_zoom::custody::Inventory,
) {
    for copy in &inventory.copies {
        if !facts.required_copies.contains(&copy.content) {
            facts.required_copies.push(copy.content);
        }
    }
}

fn grants(
    host: &super::super::super::ingestion_support::TestHost,
    current: neural_stream_memory_ir_core::summary_zoom::storage::Authority,
) -> TestResult<Vec<neural_stream_memory_ir_core::summary_zoom::storage::AuditGrant>> {
    let (sources, derived) = items(host)?;
    Ok(sources
        .into_iter()
        .chain(derived)
        .map(
            |item| neural_stream_memory_ir_core::summary_zoom::storage::AuditGrant {
                content_identity: item.content_identity,
                review_identity: item.review_identity,
                policy_identity: current.policy_identity,
                decision_identity: current.decision_identity,
            },
        )
        .collect())
}

/// A private store root, `.0`, one level below its own private fixture
/// directory, `.1`. The store's parent is then never an ancestor of the
/// checkout, wherever the checkout lives; a store root directly under `/tmp`
/// is refused for a checkout under `/tmp`.
pub(crate) struct Root(pub(crate) std::path::PathBuf, std::path::PathBuf);

impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.1);
    }
}

pub(crate) fn root() -> TestResult<Root> {
    use std::os::unix::fs::DirBuilderExt;

    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    for _ in 0..64 {
        let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let candidate = std::path::Path::new("/tmp").join(format!(
            "ns-summary-custody-{}-{unique}",
            std::process::id()
        ));
        let mut builder = std::fs::DirBuilder::new();
        builder.mode(0o700);
        match builder.create(&candidate) {
            Ok(()) => {
                let root = Root(candidate.join("store"), candidate);
                builder
                    .create(&root.0)
                    .map_err(|_| "private root creation")?;
                return Ok(root);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err("private root creation"),
        }
    }
    Err("private root collisions")
}

pub(crate) fn reopen(
    root: &std::path::Path,
) -> TestResult<neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore> {
    neural_stream_memory_ir_shell::summary_zoom::custody::GovernedStore::open(
        root,
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
    )
    .map_err(|_| "private store open")
}

struct Fresh {
    current: neural_stream_memory_ir_core::summary_zoom::storage::Authority,
    calls: u32,
}

fn reader(current: neural_stream_memory_ir_core::summary_zoom::storage::Authority) -> Fresh {
    Fresh { current, calls: 0 }
}

impl neural_stream_memory_ir_shell::summary_zoom::custody::CurrentReadAuthority for Fresh {
    fn observe_read(
        &mut self,
    ) -> Result<
        neural_stream_memory_ir_core::summary_zoom::storage::Authority,
        neural_stream_memory_ir_shell::summary_zoom::lineage::Error,
    > {
        self.calls = self
            .calls
            .checked_add(1)
            .ok_or(neural_stream_memory_ir_shell::summary_zoom::lineage::Error::Unavailable)?;
        Ok(self.current)
    }
}

pub(crate) struct FreshAudit {
    source: neural_stream_memory_ir_contracts_core::ContentIdentity,
    pub(crate) grants: Vec<neural_stream_memory_ir_core::summary_zoom::storage::AuditGrant>,
    pub(crate) current: neural_stream_memory_ir_core::summary_zoom::storage::Authority,
    pub(crate) calls: u32,
}

pub(crate) fn audit(
    host: &super::super::super::ingestion_support::TestHost,
    source: neural_stream_memory_ir_contracts_core::ContentIdentity,
    current: neural_stream_memory_ir_core::summary_zoom::storage::Authority,
) -> TestResult<FreshAudit> {
    Ok(FreshAudit {
        source,
        grants: grants(host, current)?,
        current,
        calls: 0,
    })
}

impl neural_stream_memory_ir_shell::summary_zoom::custody::CurrentAuditAuthority for FreshAudit {
    fn observe_audit(
        &mut self,
        _source: neural_stream_memory_ir_contracts_core::ContentIdentity,
    ) -> Result<
        neural_stream_memory_ir_shell::summary_zoom::custody::AuditObservation<'_>,
        neural_stream_memory_ir_shell::summary_zoom::custody::Error,
    > {
        self.calls = self
            .calls
            .checked_add(1)
            .ok_or(neural_stream_memory_ir_shell::summary_zoom::custody::Error::Unavailable)?;
        Ok(
            neural_stream_memory_ir_shell::summary_zoom::custody::AuditObservation {
                source: self.source,
                grants: &self.grants,
                current: self.current,
            },
        )
    }
}

struct FreshWrite {
    current: neural_stream_memory_ir_core::summary_zoom::storage::Authority,
    calls: usize,
    revoke_on: Option<usize>,
    expire_on: Option<usize>,
}

impl FreshWrite {
    const fn new() -> Self {
        Self {
            current: authority(),
            calls: 0,
            revoke_on: None,
            expire_on: None,
        }
    }
}

impl neural_stream_memory_ir_shell::summary_zoom::custody::CurrentWriteAuthority for FreshWrite {
    fn observe_write(
        &mut self,
        _target: neural_stream_memory_ir_shell::summary_zoom::custody::WriteTarget<'_>,
    ) -> Result<
        neural_stream_memory_ir_core::summary_zoom::storage::Authority,
        neural_stream_memory_ir_shell::summary_zoom::custody::Error,
    > {
        self.calls = self
            .calls
            .checked_add(1)
            .ok_or(neural_stream_memory_ir_shell::summary_zoom::custody::Error::Unavailable)?;
        self.current.current_time = self
            .current
            .current_time
            .checked_add(1)
            .ok_or(neural_stream_memory_ir_shell::summary_zoom::custody::Error::Unavailable)?;
        if self.revoke_on == Some(self.calls) {
            self.current.can_store = false;
        }
        if self.expire_on == Some(self.calls) {
            self.current.current_time = self.current.valid_until;
        }
        Ok(self.current)
    }
}

fn verify_child_reopen(root: &std::path::Path) -> TestResult<()> {
    assert!(root.is_absolute());
    let mut child = std::process::Command::new(std::env::current_exe().map_err(|_| "test binary")?)
        .arg("--exact")
        .arg("lineage_controls::zoom::custody::write::child_readback")
        .arg("--ignored")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|_| "child spawn")?;
    let mut input = child.stdin.take().ok_or("child stdin")?;
    std::io::Write::write_all(
        &mut input,
        root.to_str().ok_or("private root path")?.as_bytes(),
    )
    .map_err(|_| "child root input")?;
    std::io::Write::write_all(&mut input, b"\n").map_err(|_| "child root newline")?;
    drop(input);
    let status = child.wait().map_err(|_| "child wait")?;
    assert!(status.success());
    Ok(())
}
