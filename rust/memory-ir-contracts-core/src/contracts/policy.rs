/// One explicit operation requested from schema compatibility policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompatibilityOperation {
    /// Read an immutable historical payload.
    Read,
    /// Write a new payload at its declared version.
    Write,
    /// Plan a non-destructive migration, which reads the immutable source value
    /// and writes a new value at the target version.
    Migrate,
}

/// Rejection reason retained as a deterministic policy result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompatibilityRejection {
    /// The source version is absent from policy.
    UnknownSourceVersion,
    /// The target version is absent from policy.
    UnknownTargetVersion,
    /// The requested operation is disabled: a read of an unreadable version, a
    /// write of an unwritable one, or a migration into an unwritable target.
    OperationDisabled,
    /// The source does not admit the requested migration target.
    MigrationNotMapped,
}

/// Deterministic compatibility decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompatibilityDecision {
    /// Read is admitted.
    Read,
    /// Write is admitted.
    Write,
    /// Migration planning is admitted.
    Migrate,
    /// The operation is rejected with an explicit reason.
    Reject(CompatibilityRejection),
}

/// One reviewed family and version rule.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VersionRule {
    /// Payload family.
    pub family: super::model::ArtifactFamily,
    /// Exact schema generation.
    pub version: u16,
    /// Whether immutable values at this version may be read.
    pub readable: bool,
    /// Whether new values at this version may be written, including as the
    /// target of a migration.
    pub writable: bool,
    /// Explicit semantically compatible migration targets.
    pub migrate_to: alloc::vec::Vec<u16>,
}

/// Version request supplied to compatibility policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompatibilityRequest {
    /// Payload family.
    pub family: super::model::ArtifactFamily,
    /// Read, write, or migration operation.
    pub operation: CompatibilityOperation,
    /// Existing or requested source version.
    pub source_version: u16,
    /// Migration target when migration is requested.
    pub target_version: Option<u16>,
}

/// Validated closed compatibility table.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompatibilityPolicy {
    identity: crate::types::ContentIdentity,
    rules: alloc::vec::Vec<VersionRule>,
}

impl CompatibilityPolicy {
    /// Validate a bounded table with no duplicate family/version key and no
    /// version 0, as a rule or a migration target, bound to the content identity
    /// of the reviewed policy. Each rule's migration targets are sorted and must
    /// not repeat.
    pub fn admit_compatibility_policy(
        identity: crate::types::ContentIdentity,
        mut rules: alloc::vec::Vec<VersionRule>,
    ) -> Result<Self, super::error::PayloadError> {
        // The all-zero digest is the absent identity: it names no policy bytes.
        if super::invariants::is_zero(identity) {
            return Err(super::error::PayloadError::MissingIdentity);
        }
        if rules.is_empty() || rules.len() > 128 {
            return Err(super::error::PayloadError::InvalidCollection {
                field: "compatibility.rules",
            });
        }
        rules.sort_by_key(|rule| (rule.family, rule.version));
        if rules
            .windows(2)
            .any(|pair| pair[0].family == pair[1].family && pair[0].version == pair[1].version)
        {
            return Err(super::error::PayloadError::InvalidCollection {
                field: "compatibility.duplicate_rule",
            });
        }
        // Migration targets are a set: kept sorted, so equal tables compare
        // equal whatever order the caller listed them in, and never repeated.
        for rule in &mut rules {
            rule.migrate_to.sort_unstable();
        }
        let has_repeated_target = rules.iter().any(|rule| {
            rule.migrate_to
                .windows(2)
                .any(|pair| matches!(pair, [left, right] if left == right))
        });
        if has_repeated_target {
            return Err(super::error::PayloadError::InvalidCollection {
                field: "compatibility.duplicate_target",
            });
        }
        // Payload versions start at 1: version 0 names no schema generation,
        // as a rule or as a migration target. Rules are sorted, so the first
        // such rule in canonical order is reported whatever the input order.
        let unversioned = rules
            .iter()
            .find(|rule| rule.version == 0 || rule.migrate_to.contains(&0));
        if let Some(rule) = unversioned {
            return Err(super::error::PayloadError::UnknownVersion {
                family: rule.family,
                version: 0,
            });
        }
        Ok(Self { identity, rules })
    }

    /// Return the content identity of the reviewed policy.
    #[must_use]
    pub const fn identity(&self) -> crate::types::ContentIdentity {
        self.identity
    }

    /// Return deterministic rules, sorted by family and version, each with its
    /// migration targets sorted.
    #[must_use]
    pub fn rules(&self) -> &[VersionRule] {
        self.rules.as_slice()
    }

    /// Decide one read, write, migration, or rejection outcome.
    #[must_use]
    pub fn decide_compatibility(&self, request: CompatibilityRequest) -> CompatibilityDecision {
        let source = self
            .rules
            .iter()
            .find(|rule| rule.family == request.family && rule.version == request.source_version);
        let Some(source) = source else {
            return CompatibilityDecision::Reject(CompatibilityRejection::UnknownSourceVersion);
        };
        decide_known_source(self, source, request)
    }
}

pub(crate) fn decide_known_source(
    policy: &CompatibilityPolicy,
    source: &VersionRule,
    request: CompatibilityRequest,
) -> CompatibilityDecision {
    if request.operation == CompatibilityOperation::Read {
        return if source.readable {
            CompatibilityDecision::Read
        } else {
            CompatibilityDecision::Reject(CompatibilityRejection::OperationDisabled)
        };
    }
    if request.operation == CompatibilityOperation::Write {
        return if source.writable {
            CompatibilityDecision::Write
        } else {
            CompatibilityDecision::Reject(CompatibilityRejection::OperationDisabled)
        };
    }
    decide_migration(policy, source, request)
}

pub(crate) fn decide_migration(
    policy: &CompatibilityPolicy,
    source: &VersionRule,
    request: CompatibilityRequest,
) -> CompatibilityDecision {
    let Some(target_version) = request.target_version else {
        return CompatibilityDecision::Reject(CompatibilityRejection::UnknownTargetVersion);
    };
    let target = policy
        .rules
        .iter()
        .find(|rule| rule.family == request.family && rule.version == target_version);
    let Some(target) = target else {
        return CompatibilityDecision::Reject(CompatibilityRejection::UnknownTargetVersion);
    };
    if !source.migrate_to.contains(&target_version) {
        return CompatibilityDecision::Reject(CompatibilityRejection::MigrationNotMapped);
    }
    // A mapped migration writes a new value at the target version, so the target
    // must be writable. Reads and migrations are separate decisions: the
    // source's read flag does not decide a migration.
    if target.writable {
        CompatibilityDecision::Migrate
    } else {
        CompatibilityDecision::Reject(CompatibilityRejection::OperationDisabled)
    }
}
