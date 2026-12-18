const POLICY_SCHEMA: &str = "neural-stream.memory-policy.v1";
const MANIFEST_SCHEMA: &str = "onix-nickel-export-manifest/v1";
const RECEIPT_SCHEMA: &str = "onix-nickel-export-receipt/v1";
const GENERATOR: &str = "nickel-export-core/v1";
const FAMILY: &str = "neural-stream.memory-policy.v1";
const SOURCE: &str = "policy/memory/default.ncl";
const CONTRACT: &str = "policy/memory/conflict.ncl";
const OUTPUT: &str = "config/generated/memory-policy.json";
const EVALUATOR_IDENTITY: &str = "devenv-nixpkgs:nickel";
const EVALUATOR_VERSION: &str = "nickel-lang-cli-1.17.0";
const EVALUATOR_OPTIONS: [&str; 3] = [
    "contract=policy/memory/conflict.ncl",
    "format=json",
    "import-path=policy/memory",
];
const NICKEL_EXPORT_REVISION: &str = "257fafc1c746f1faf156207043a4c826bfb16d49";

/// Validated policy and exact export identities retained by the shell.
///
/// Only [`load_reviewed_policy`] produces one: its fields are private, so a
/// caller can neither build one nor edit the identities the policy campaign
/// publishes from it.
///
/// ```compile_fail
/// let forged = neural_stream_memory_ir_shell::configuration::LoadedPolicy {
///     policy: todo!(),
///     source_identity: String::new(),
///     output_identity: String::new(),
///     manifest_identity: String::new(),
///     nickel_export_revision: "",
/// };
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LoadedPolicy {
    /// Revalidated domain policy.
    ///
    /// ```compile_fail
    /// fn edit(loaded: &mut neural_stream_memory_ir_shell::configuration::LoadedPolicy) {
    ///     loaded.policy = todo!();
    /// }
    /// ```
    pub(super) policy: neural_stream_memory_ir_policy_core::resolution::MemoryPolicy,
    /// Authored Nickel source identity from the fresh export manifest.
    ///
    /// ```compile_fail
    /// fn edit(loaded: &mut neural_stream_memory_ir_shell::configuration::LoadedPolicy) {
    ///     loaded.source_identity = String::new();
    /// }
    /// ```
    pub(super) source_identity: String,
    /// Exact generated JSON identity.
    ///
    /// ```compile_fail
    /// fn edit(loaded: &mut neural_stream_memory_ir_shell::configuration::LoadedPolicy) {
    ///     loaded.output_identity = String::new();
    /// }
    /// ```
    pub(super) output_identity: String,
    /// Nickel Export manifest identity, recomputed from the loaded manifest.
    ///
    /// ```compile_fail
    /// fn edit(loaded: &mut neural_stream_memory_ir_shell::configuration::LoadedPolicy) {
    ///     loaded.manifest_identity = String::new();
    /// }
    /// ```
    pub(super) manifest_identity: String,
    /// Immutable Nickel Export source revision used by the shell.
    ///
    /// ```compile_fail
    /// fn edit(loaded: &mut neural_stream_memory_ir_shell::configuration::LoadedPolicy) {
    ///     loaded.nickel_export_revision = "";
    /// }
    /// ```
    pub(super) nickel_export_revision: &'static str,
}

impl LoadedPolicy {
    /// Revalidated domain policy.
    #[must_use]
    pub const fn policy(&self) -> &neural_stream_memory_ir_policy_core::resolution::MemoryPolicy {
        &self.policy
    }

    /// Take the revalidated domain policy.
    #[must_use]
    pub fn into_policy(self) -> neural_stream_memory_ir_policy_core::resolution::MemoryPolicy {
        self.policy
    }

    /// Authored Nickel source identity from the fresh export manifest.
    #[must_use]
    pub const fn source_identity(&self) -> &str {
        self.source_identity.as_str()
    }

    /// Exact generated JSON identity.
    #[must_use]
    pub const fn output_identity(&self) -> &str {
        self.output_identity.as_str()
    }

    /// Nickel Export manifest identity, recomputed from the loaded manifest.
    #[must_use]
    pub const fn manifest_identity(&self) -> &str {
        self.manifest_identity.as_str()
    }

    /// Immutable Nickel Export source revision used by the shell.
    #[must_use]
    pub const fn nickel_export_revision(&self) -> &'static str {
        self.nickel_export_revision
    }
}

/// Validate the Nickel Export manifest, output identity, and Rust domain policy.
///
/// The manifest's `manifest_identity` must be BLAKE3 of the manifest's compact
/// JSON without that field, as the exporter derives it, so a manifest edited
/// after export is refused as [`super::PolicyLoadError::ExportContractMismatch`].
pub fn load_reviewed_policy(
    manifest_bytes: &[u8],
    policy_bytes: &[u8],
) -> Result<LoadedPolicy, super::issue::PolicyLoadError> {
    let manifest: super::schema::ExportManifestWire = serde_json::from_slice(manifest_bytes)
        .map_err(|_error| super::issue::PolicyLoadError::MalformedManifest)?;
    let export = validate_manifest(&manifest)?;
    validate_output(export, policy_bytes)?;
    let policy_identity = parse_identity(export.output.identity.as_str())?;
    let wire: super::schema::PolicyWire = serde_json::from_slice(policy_bytes)
        .map_err(|_error| super::issue::PolicyLoadError::MalformedPolicy)?;
    let policy = map_policy(wire, policy_identity)?;
    Ok(LoadedPolicy {
        policy,
        source_identity: export.source.identity.clone(),
        output_identity: export.output.identity.clone(),
        manifest_identity: manifest.manifest_identity,
        nickel_export_revision: NICKEL_EXPORT_REVISION,
    })
}

pub(crate) fn validate_manifest(
    manifest: &super::schema::ExportManifestWire,
) -> Result<&super::schema::ExportReceiptWire, super::issue::PolicyLoadError> {
    let [export] = manifest.exports.as_slice() else {
        return Err(super::issue::PolicyLoadError::ExportContractMismatch);
    };
    let [dependency] = export.dependencies.as_slice() else {
        return Err(super::issue::PolicyLoadError::ExportContractMismatch);
    };
    let is_header_exact = manifest.schema == MANIFEST_SCHEMA
        && manifest.generator == GENERATOR
        && export.schema == RECEIPT_SCHEMA
        && export.family_id == FAMILY;
    let is_path_exact = export.source.path == SOURCE
        && export.output.path == OUTPUT
        && dependency.path == CONTRACT
        && export.contract == CONTRACT;
    let is_format_exact = export.import_paths == ["policy/memory"]
        && export.selector.is_empty()
        && export.format == "json"
        && export.diagnostics.is_empty();
    let is_evaluator_exact = export.evaluator == manifest.evaluator
        && export.evaluator.identity == EVALUATOR_IDENTITY
        && export.evaluator.version == EVALUATOR_VERSION
        && export.evaluator.options == EVALUATOR_OPTIONS
        && export.evaluator.import_path_policy == "declared_only";
    let is_identity_valid = present_identity(export.source.identity.as_str())
        && present_identity(dependency.identity.as_str())
        && valid_identity(export.output.identity.as_str());
    let is_manifest_exact = is_header_exact
        && is_path_exact
        && is_format_exact
        && is_evaluator_exact
        && is_identity_valid
        && is_manifest_identity_bound(manifest)
        && !export.non_claim.is_empty();
    if !is_manifest_exact {
        return Err(super::issue::PolicyLoadError::ExportContractMismatch);
    }
    debug_assert_eq!(export.output.path, OUTPUT);
    debug_assert_eq!(export.evaluator.version, EVALUATOR_VERSION);
    Ok(export)
}

/// Whether `manifest_identity` is the identity the exporter derives for this
/// manifest: BLAKE3 of its compact JSON without that field. A matching value
/// is well formed, so it needs no separate shape check.
pub(crate) fn is_manifest_identity_bound(manifest: &super::schema::ExportManifestWire) -> bool {
    serde_json::to_vec(manifest).is_ok_and(|body| {
        manifest.manifest_identity == format!("b3:{}", blake3::hash(&body).to_hex())
    })
}

pub(crate) fn validate_output(
    export: &super::schema::ExportReceiptWire,
    policy_bytes: &[u8],
) -> Result<(), super::issue::PolicyLoadError> {
    let observed_identity = format!("b3:{}", blake3::hash(policy_bytes).to_hex());
    let observed_bytes = u64::try_from(policy_bytes.len())
        .map_err(|_error| super::issue::PolicyLoadError::OutputIdentityMismatch)?;
    if export.output.identity != observed_identity || export.output.bytes != observed_bytes {
        return Err(super::issue::PolicyLoadError::OutputIdentityMismatch);
    }
    Ok(())
}

pub(crate) fn map_policy(
    wire: super::schema::PolicyWire,
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<
    neural_stream_memory_ir_policy_core::resolution::MemoryPolicy,
    super::issue::PolicyLoadError,
> {
    let is_shape_supported = wire.schema == POLICY_SCHEMA
        && wire.conflict.grouping == "explicit-conflict-identity"
        && wire.conflict.equivalence == "exact-family-scope-and-content"
        && wire.stable_ordering == "claim-content-blake3-ascending";
    if !is_shape_supported {
        return Err(super::issue::PolicyLoadError::UnsupportedPolicyValue);
    }
    debug_assert_eq!(wire.schema, POLICY_SCHEMA);
    debug_assert_eq!(wire.stable_ordering, "claim-content-blake3-ascending");
    let source_scopes = wire
        .source_scopes
        .into_iter()
        .map(map_source_scope)
        .collect::<Result<Vec<_>, _>>()?;
    let resolver_capabilities = wire
        .resolver_capabilities
        .into_iter()
        .map(|value| map_capability(value.as_str()))
        .collect::<Result<Vec<_>, _>>()?;
    neural_stream_memory_ir_policy_core::resolution::MemoryPolicy::admit(
        neural_stream_memory_ir_policy_core::resolution::PolicyDraft {
            identity,
            source_scopes,
            max_age_seconds: wire.temporal.max_age_seconds,
            require_current_time: wire.temporal.require_current_time,
            grouping: neural_stream_memory_ir_policy_core::resolution::ConflictGrouping::ExplicitConflictIdentity,
            equivalence: neural_stream_memory_ir_policy_core::resolution::ClaimEquivalence::ExactFamilyScopeAndContent,
            minimum_support: neural_stream_memory_ir_policy_core::resolution::SupportCount::from_count(
                wire.conflict.minimum_support.count(),
            )?,
            counterexample_veto: wire.conflict.counterexample_veto,
            resolver_capabilities,
            abstain_on_equal_support: wire.abstention.on_equal_support,
            abstain_on_insufficient_support: wire.abstention.on_insufficient_support,
            reopen_on_evidence_retraction: wire.reopening.on_evidence_retraction,
            reopen_on_support_invalidation: wire.reopening.on_support_invalidation,
            reopen_on_temporal_expiry: wire.reopening.on_temporal_expiry,
            reopen_on_policy_drift: wire.reopening.on_policy_drift,
            stable_ordering:
                neural_stream_memory_ir_policy_core::resolution::StableOrdering::ClaimContentBlake3Ascending,
        },
    )
    .map_err(super::issue::PolicyLoadError::Domain)
}

pub(crate) fn map_source_scope(
    wire: super::schema::SourceScopeWire,
) -> Result<
    neural_stream_memory_ir_policy_core::resolution::SourceScope,
    super::issue::PolicyLoadError,
> {
    Ok(
        neural_stream_memory_ir_policy_core::resolution::SourceScope {
            authority: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
                "source_scope.authority",
                wire.authority,
            )
            .map_err(|_error| super::issue::PolicyLoadError::InvalidDomainText)?,
            scope: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
                "source_scope.scope",
                wire.scope,
            )
            .map_err(|_error| super::issue::PolicyLoadError::InvalidDomainText)?,
        },
    )
}

pub(crate) fn map_capability(
    value: &str,
) -> Result<
    neural_stream_memory_ir_policy_core::resolution::ResolverCapability,
    super::issue::PolicyLoadError,
> {
    if value == "memory.conflict.resolve" {
        return Ok(neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Resolve);
    }
    if value == "memory.conflict.reopen" {
        return Ok(neural_stream_memory_ir_policy_core::resolution::ResolverCapability::Reopen);
    }
    Err(super::issue::PolicyLoadError::UnsupportedPolicyValue)
}

pub(crate) fn valid_identity(value: &str) -> bool {
    value.len() == 67
        && value.starts_with("b3:")
        && value[3..]
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

/// Whether `value` is a well-formed identity other than the all-zero digest,
/// which means absent.
pub(crate) fn present_identity(value: &str) -> bool {
    valid_identity(value) && value.bytes().skip(3).any(|byte| byte != b'0')
}

pub(crate) fn parse_identity(
    value: &str,
) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, super::issue::PolicyLoadError>
{
    if !valid_identity(value) {
        return Err(super::issue::PolicyLoadError::OutputIdentityMismatch);
    }
    let mut bytes = [0_u8; 32];
    for (index, chunk) in value.as_bytes()[3..].chunks_exact(2).enumerate() {
        let text = core::str::from_utf8(chunk)
            .map_err(|_error| super::issue::PolicyLoadError::OutputIdentityMismatch)?;
        bytes[index] = u8::from_str_radix(text, 16)
            .map_err(|_error| super::issue::PolicyLoadError::OutputIdentityMismatch)?;
    }
    Ok(neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(bytes))
}
