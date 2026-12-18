//! Bounded, read-only projection of private canonical lineage effects.
//! This does not validate source truth, score answers, or grant publication.

mod generation;
#[cfg(test)]
mod tests;

const FORGED: &str = "forged-manifest-omitted-child";
const FORGED_PAYLOAD: &str = "forged-payload-omitted-child";

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct CommitWire {
    parent: [u8; 32],
    epoch: [u8; 32],
    artifact: String,
    admission: [u8; 32],
    transaction: [u8; 32],
    role: String,
    source_role: String,
    synthetic_minute: i64,
    wall_unix_ns: u128,
    content: Vec<u8>,
    manifest: Vec<u8>,
}

#[derive(serde::Serialize)]
pub struct PayloadFacts {
    schema: &'static str,
    file_name: &'static str,
    payload_blake3: String,
    attachment_blake3: String,
    content: String,
    references: Vec<crate::kamacite::families::ReferenceWire>,
}

/// Read the canonical denied payload through reviewed Kamacite and report its
/// manifest attachment. This does not compare the attachment with the
/// omitted-child candidate manifest; `effect` decodes that separately and the
/// caller binds the two digests.
pub fn omitted_payload(root: &std::path::Path) -> Result<PayloadFacts, String> {
    if !is_private_root(root) {
        return Err("extractor requires canonical private arm root".into());
    }
    let bytes = super::finalgate::read_private_effect(root, FORGED_PAYLOAD)?;
    let wire: crate::kamacite::families::PayloadWire = crate::kamacite::codec::decode_untrusted(
        &bytes,
        crate::kamacite::families::payload_schema(),
        crate::kamacite::codec::limits(),
    )
    .map_err(|error| match error {
        kamacite_core::PreservesCodecError::TypedDecode(_) => {
            "reviewed Kamacite denied payload decoding failed"
        }
        _ => "reviewed Kamacite payload canonicalization failed",
    })?;
    // The pinned decoder also reads byte strings that are not the decoded
    // value's own encoding, so the payload must re-encode to its bytes.
    let encoded = kamacite_core::encode_typed_preserves(
        &wire,
        crate::kamacite::families::payload_schema(),
        crate::kamacite::codec::limits(),
    )
    .map_err(|_| "reviewed Kamacite payload canonicalization failed")?;
    if encoded.packed_bytes != bytes {
        return Err("denied payload was not canonical packed Preserves".into());
    }
    let attachment = wire
        .attachment_blake3
        .ok_or("denied payload lacks packed manifest attachment")?;
    if wire.schema != "neural-stream.memory-payload.v1"
        || wire.family != "candidate-claim"
        || wire.content != "Adversarial omitted-child source coverage"
    {
        return Err("denied payload changed control domain facts".into());
    }
    Ok(PayloadFacts {
        schema: "neural-stream.summary-zoom-denied-payload-facts.v1",
        file_name: FORGED_PAYLOAD,
        payload_blake3: blake3::hash(&bytes).to_hex().to_string(),
        attachment_blake3: attachment,
        content: wire.content,
        references: wire.references,
    })
}

#[derive(serde::Serialize)]
pub struct Facts {
    schema: &'static str,
    file_name: String,
    commit: Option<CommitFacts>,
    epoch: String,
    content_blake3: Option<String>,
    manifest_blake3: String,
    children: Vec<String>,
    leaves: Vec<LeafFacts>,
    from: i64,
    until: i64,
    compiler_version: String,
    compiler_config: String,
    policy: String,
    authority: String,
    tests: Vec<String>,
    known_loss: String,
    uncertainty: String,
    generation: Option<generation::Facts>,
}

#[derive(serde::Serialize)]
struct CommitFacts {
    parent: String,
    epoch: String,
    artifact: String,
    admission: String,
    transaction: String,
    role: String,
    source_role: String,
    synthetic_minute: i64,
    wall_unix_ns: u128,
}

#[derive(serde::Serialize)]
struct LeafFacts {
    child: String,
    source: String,
    start_bytes: u64,
    end_bytes: u64,
    chronology: i64,
}

fn hex(bytes: [u8; 32]) -> String {
    blake3::Hash::from_bytes(bytes).to_hex().to_string()
}

fn is_private_root(root: &std::path::Path) -> bool {
    root.is_absolute() && root.canonicalize().ok().as_deref() == Some(root)
}

fn is_commit_name(name: &str) -> bool {
    name.strip_prefix("commit-").is_some_and(|suffix| {
        suffix.len() == 64
            && suffix
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
            // The all-zero epoch is the absent identity, never a commit.
            && suffix.bytes().any(|byte| byte != b'0')
    })
}

/// Read only a fixed-name raw proof or a canonical `commit-<epoch>` effect
/// beneath an owner-private 0700 arm root; all output is typed metadata.
pub fn effect(root: &std::path::Path, name: &str) -> Result<Facts, String> {
    if !is_private_root(root) {
        return Err("extractor requires a canonical private arm root and fixed effect name".into());
    }
    if !is_commit_name(name) && name != FORGED {
        return Err("extractor requires a canonical private arm root and fixed effect name".into());
    }
    let bytes = super::finalgate::read_private_effect(root, name)?;
    if name == FORGED {
        return decode(name, None, None, [0; 32], &bytes);
    }
    let wire: CommitWire =
        serde_json::from_slice(&bytes).map_err(|_| "canonical commit effect malformed")?;
    if serde_json::to_vec(&wire).map_err(|_| "canonical commit encoding unavailable")? != bytes {
        return Err("canonical commit metadata changed".into());
    }
    if hex(wire.epoch) != name["commit-".len()..] {
        return Err("canonical commit metadata changed".into());
    }
    if wire.role != "derived-summary" || wire.source_role != "model" {
        return Err("canonical commit metadata changed".into());
    }
    if wire.wall_unix_ns == 0 {
        return Err("canonical commit metadata changed".into());
    }
    if [wire.parent, wire.admission, wire.transaction].contains(&[0; 32]) {
        return Err("decoded lineage carries an absent identity".into());
    }
    let content_digest = *blake3::hash(&wire.content).as_bytes();
    let commit = CommitFacts {
        parent: hex(wire.parent),
        epoch: hex(wire.epoch),
        artifact: wire.artifact,
        admission: hex(wire.admission),
        transaction: hex(wire.transaction),
        role: wire.role,
        source_role: wire.source_role,
        synthetic_minute: wire.synthetic_minute,
        wall_unix_ns: wire.wall_unix_ns,
    };
    // The parsed wire owns manifest bytes; project them while it is alive.
    decode(
        name,
        Some(commit),
        Some(hex(content_digest)),
        content_digest,
        &wire.manifest,
    )
}

fn decode(
    name: &str,
    commit: Option<CommitFacts>,
    content_blake3: Option<String>,
    content_digest: [u8; 32],
    bytes: &[u8],
) -> Result<Facts, String> {
    let manifest = super::super::lineage::codec::digest(bytes);
    let candidate = super::super::lineage::codec::decode_manifest(
        bytes,
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(content_digest),
    )
    .map_err(|_| "reviewed Kamacite lineage decoding rejected effect")?;
    project(name, commit, content_blake3, manifest, candidate)
}

fn project(
    name: &str,
    commit: Option<CommitFacts>,
    content_blake3: Option<String>,
    manifest: neural_stream_memory_ir_contracts_core::ContentIdentity,
    candidate: neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> Result<Facts, String> {
    if candidate.children.is_empty() || candidate.children.len() != candidate.leaves.len() {
        return Err("decoded lineage lacks an aligned source witness".into());
    }
    if candidate
        .children
        .iter()
        .zip(&candidate.leaves)
        .any(|(child, leaf)| {
            *child != leaf.child
                || leaf.child.digest_bytes() == [0; 32]
                || leaf.source.digest_bytes() == [0; 32]
                || leaf.start_bytes >= leaf.end_bytes
        })
    {
        return Err("decoded lineage has inconsistent leaf facts".into());
    }
    let is_absent = |identity: neural_stream_memory_ir_contracts_core::ContentIdentity| {
        identity.digest_bytes() == [0; 32]
    };
    if is_absent(candidate.epoch.content_identity())
        || [
            candidate.compiler_version,
            candidate.compiler_config,
            candidate.policy,
            candidate.authority,
        ]
        .into_iter()
        .any(is_absent)
        || candidate.tests.iter().copied().any(is_absent)
    {
        return Err("decoded lineage carries an absent identity".into());
    }
    let generation = candidate.generation.map(generation::Facts::from);
    Ok(Facts {
        schema: "neural-stream.summary-zoom-effect-facts.v1",
        file_name: name.to_string(),
        commit,
        epoch: hex(candidate.epoch.content_identity().digest_bytes()),
        content_blake3,
        manifest_blake3: hex(manifest.digest_bytes()),
        children: candidate
            .children
            .into_iter()
            .map(|id| hex(id.digest_bytes()))
            .collect(),
        leaves: candidate
            .leaves
            .into_iter()
            .map(|leaf| LeafFacts {
                child: hex(leaf.child.digest_bytes()),
                source: hex(leaf.source.digest_bytes()),
                start_bytes: leaf.start_bytes,
                end_bytes: leaf.end_bytes,
                chronology: leaf.chronology,
            })
            .collect(),
        from: candidate.from,
        until: candidate.until,
        compiler_version: hex(candidate.compiler_version.digest_bytes()),
        compiler_config: hex(candidate.compiler_config.digest_bytes()),
        policy: hex(candidate.policy.digest_bytes()),
        authority: hex(candidate.authority.digest_bytes()),
        tests: candidate
            .tests
            .into_iter()
            .map(|id| hex(id.digest_bytes()))
            .collect(),
        known_loss: candidate.known_loss,
        uncertainty: candidate.uncertainty,
        generation,
    })
}
