//! Check a caller-selected private root outside the supplied checkout.
//! The caller must control a stable parent path; path components can change
//! between canonicalization and the final descriptor open.

use std::os::unix::fs::{DirBuilderExt, MetadataExt};

pub(in super::super) fn open_private(
    root: &std::path::Path,
    checkout: &std::path::Path,
) -> Result<std::fs::File, super::super::Error> {
    // `Path::parent` is lexical: for `vault/x/..` it names `vault/x`, while the
    // directory opened is `vault`, whose real parent would never be checked.
    if matches!(
        root.components().next_back(),
        Some(std::path::Component::ParentDir)
    ) {
        return Err(super::super::Error::Unavailable);
    }
    let git = checkout
        .canonicalize()
        .map_err(|_| super::super::Error::Unavailable)?;
    let parent = root
        .parent()
        .ok_or(super::super::Error::Unavailable)?
        .canonicalize()
        .map_err(|_| super::super::Error::Unavailable)?;
    if parent.starts_with(&git)
        || git.starts_with(&parent)
        || parent
            .ancestors()
            .any(|ancestor| ancestor.join(".git").exists())
    {
        return Err(super::super::Error::Unavailable);
    }
    if !root.exists() {
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(root)
            .map_err(|_| super::super::Error::Unavailable)?;
        std::fs::File::open(&parent)
            .map_err(|_| super::super::Error::Uncertain)?
            .sync_all()
            .map_err(|_| super::super::Error::Uncertain)?;
    }
    let canonical = root
        .canonicalize()
        .map_err(|_| super::super::Error::Unavailable)?;
    if canonical.starts_with(&git) || git.starts_with(&canonical) {
        return Err(super::super::Error::Unavailable);
    }
    if canonical
        .ancestors()
        .any(|parent| parent.join(".git").exists())
    {
        return Err(super::super::Error::Unavailable);
    }
    let opened = rustix::fs::open(
        root,
        rustix::fs::OFlags::RDONLY
            | rustix::fs::OFlags::DIRECTORY
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::empty(),
    )
    .map_err(|_| super::super::Error::Unavailable)?;
    let directory = std::fs::File::from(opened);
    let metadata = directory
        .metadata()
        .map_err(|_| super::super::Error::Unavailable)?;
    if !metadata.is_dir() || metadata.mode() & 0o777 != 0o700 {
        return Err(super::super::Error::Unavailable);
    }
    debug_assert!(metadata.is_dir());
    debug_assert_eq!(metadata.mode() & 0o777, 0o700);
    Ok(directory)
}

#[cfg(test)]
mod tests {
    use super::super::super::Error as CustodyError;
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

    struct TempDirectory(std::path::PathBuf);

    impl TempDirectory {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            for _ in 0..64 {
                let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let path = std::env::temp_dir().join(format!(
                    "ns-summary-custody-root-{}-{serial}",
                    std::process::id()
                ));
                let mut builder = std::fs::DirBuilder::new();
                builder.mode(0o700);
                match builder.create(&path) {
                    Ok(()) => return Self(path),
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(error) => panic!("create private fixture root: {error}"),
                }
            }
            panic!("private fixture root collisions")
        }
    }

    impl Drop for TempDirectory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn result_error<T>(result: Result<T, CustodyError>) -> Option<&'static str> {
        result.err().map(|error| match error {
            CustodyError::Unavailable => "unavailable",
            CustodyError::Uncertain => "uncertain",
        })
    }

    // Custody rule: a private root beneath checkout is rejected before creation.
    #[test]
    fn refuses_root_beneath_checkout_without_creating_it() {
        let fixture = TempDirectory::new();
        let checkout = fixture.0.join("checkout");
        std::fs::create_dir(&checkout).expect("create checkout");
        let parent = checkout.join("scope");
        std::fs::create_dir(&parent).expect("create checkout scope");
        let root = parent.join("vault");
        assert_eq!(
            result_error(super::open_private(&root, &checkout)),
            Some("unavailable")
        );
        assert!(!root.exists());
    }

    // Custody rule: a private root cannot share an ancestor with checkout.
    #[test]
    fn refuses_checkout_ancestor_without_creating_root() {
        let fixture = TempDirectory::new();
        let checkout = fixture.0.join("checkout");
        std::fs::create_dir(&checkout).expect("create checkout");
        let root = fixture.0.join("vault");
        assert_eq!(
            result_error(super::open_private(&root, &checkout)),
            Some("unavailable")
        );
        assert!(!root.exists());
    }

    // Custody rule: a final `..` cannot move the opened root above the parent
    // that was checked. The vault's child opens, the vault itself is refused
    // because its parent holds the checkout, and so is the child's `..`.
    #[test]
    fn refuses_root_ending_in_a_parent_component() {
        let fixture = TempDirectory::new();
        let checkout = fixture.0.join("checkout");
        std::fs::create_dir(&checkout).expect("create checkout");
        let vault = fixture.0.join("vault");
        let nested = vault.join("nested");
        for path in [&vault, &nested] {
            std::fs::create_dir(path).expect("create vault directory");
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
                .expect("set private root mode");
        }
        assert!(super::open_private(&nested, &checkout).is_ok());
        assert_eq!(
            result_error(super::open_private(&vault, &checkout)),
            Some("unavailable")
        );
        assert_eq!(
            result_error(super::open_private(&nested.join(".."), &checkout)),
            Some("unavailable")
        );
    }

    // Custody rule: a Git ancestor of the private root parent is not trusted.
    #[test]
    fn refuses_git_ancestor_without_creating_root() {
        let fixture = TempDirectory::new();
        let checkout = fixture.0.join("checkout");
        std::fs::create_dir(&checkout).expect("create checkout");
        let git = fixture.0.join(".git");
        std::fs::create_dir(&git).expect("create Git marker");
        let parent = fixture.0.join("scope");
        std::fs::create_dir(&parent).expect("create scope");
        let root = parent.join("vault");
        assert_eq!(
            result_error(super::open_private(&root, &checkout)),
            Some("unavailable")
        );
        assert!(!root.exists());
    }

    // Custody rule: nested Git metadata in an existing root is refused.
    #[test]
    fn refuses_existing_root_containing_git_metadata() {
        let fixture = TempDirectory::new();
        let checkout_fixture = TempDirectory::new();
        let checkout = checkout_fixture.0.join("checkout");
        std::fs::create_dir(&checkout).expect("create checkout");
        let root = fixture.0.join("vault");
        std::fs::create_dir(&root).expect("create vault root");
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700))
            .expect("set private root mode");
        std::fs::create_dir(root.join(".git")).expect("create nested Git marker");
        assert_eq!(
            result_error(super::open_private(&root, &checkout)),
            Some("unavailable")
        );
    }

    // Custody rule: a failed root creation is reported as Unavailable.
    #[test]
    fn propagates_private_root_creation_failure() {
        let fixture = TempDirectory::new();
        let checkout_fixture = TempDirectory::new();
        let checkout = checkout_fixture.0.join("checkout");
        std::fs::create_dir(&checkout).expect("create checkout");
        let parent = fixture.0.join("search-only");
        std::fs::create_dir(&parent).expect("create root parent");
        std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o111))
            .expect("restrict root parent");
        let root = parent.join("vault");
        let result = super::open_private(&root, &checkout);
        std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o700))
            .expect("restore root parent mode");
        assert_eq!(result_error(result), Some("unavailable"));
        assert!(!root.exists());
    }
}
