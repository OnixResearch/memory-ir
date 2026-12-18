pub(super) fn wire_artifact<P: Clone>(
    artifact: &neural_stream_memory_ir_contracts_core::MemoryArtifact<P>,
) -> super::model::MemoryIrWireArtifact<P> {
    super::model::MemoryIrWireArtifact {
        schema_version: artifact.schema_version,
        artifact_id: artifact.id.as_str().to_string(),
        artifact_kind: artifact_kind(&artifact.kind),
        payload: artifact.payload.clone(),
        modality: modality(artifact.modality).to_string(),
        authority_owner: artifact.authority.owner.clone(),
        authority_scope: artifact.authority.scope.clone(),
        confidence_ppm: artifact.confidence.confidence_ppm(),
        salience_ppm: artifact.salience.salience_ppm(),
        valid_from: artifact.time.valid_time.from,
        valid_until: artifact.time.valid_time.until,
        recorded_at: artifact.time.recorded_at,
        derived_from: sorted_ids(&artifact.relationships.derived_from),
        supports: sorted_ids(&artifact.relationships.supports),
        contradicts: sorted_ids(&artifact.relationships.contradicts),
        supersedes: sorted_ids(&artifact.relationships.supersedes),
        status: status(artifact.status).to_string(),
        compiler_version: artifact.compiler_version.clone(),
        policy_version: artifact.policy_version.clone(),
        content_blake3: super::codec::digest_hex(artifact.content_identity.digest_bytes()),
    }
}

fn sorted_ids(values: &[neural_stream_memory_ir_contracts_core::ArtifactId]) -> Vec<String> {
    let mut result = values
        .iter()
        .map(|value| value.as_str().to_string())
        .collect::<Vec<_>>();
    result.sort();
    result
}

fn artifact_kind(value: &neural_stream_memory_ir_contracts_core::ArtifactKind) -> String {
    match value {
        neural_stream_memory_ir_contracts_core::ArtifactKind::Evidence => "evidence".to_string(),
        neural_stream_memory_ir_contracts_core::ArtifactKind::Episode => "episode".to_string(),
        neural_stream_memory_ir_contracts_core::ArtifactKind::Claim => "claim".to_string(),
        neural_stream_memory_ir_contracts_core::ArtifactKind::Hypothesis => {
            "hypothesis".to_string()
        }
        neural_stream_memory_ir_contracts_core::ArtifactKind::Rule => "rule".to_string(),
        neural_stream_memory_ir_contracts_core::ArtifactKind::Skill => "skill".to_string(),
        neural_stream_memory_ir_contracts_core::ArtifactKind::ParametricPatch => {
            "parametric-patch".to_string()
        }
        neural_stream_memory_ir_contracts_core::ArtifactKind::ActivationImage => {
            "activation-image".to_string()
        }
        neural_stream_memory_ir_contracts_core::ArtifactKind::Other(name) => {
            format!("other:{name}")
        }
    }
}

const fn modality(
    value: neural_stream_memory_ir_contracts_core::EpistemicModality,
) -> &'static str {
    match value {
        neural_stream_memory_ir_contracts_core::EpistemicModality::Observed => "observed",
        neural_stream_memory_ir_contracts_core::EpistemicModality::Asserted => "asserted",
        neural_stream_memory_ir_contracts_core::EpistemicModality::Inferred => "inferred",
        neural_stream_memory_ir_contracts_core::EpistemicModality::Hypothesized => "hypothesized",
        neural_stream_memory_ir_contracts_core::EpistemicModality::Predicted => "predicted",
        neural_stream_memory_ir_contracts_core::EpistemicModality::Commanded => "commanded",
        neural_stream_memory_ir_contracts_core::EpistemicModality::Verified => "verified",
    }
}

const fn status(value: neural_stream_memory_ir_contracts_core::ArtifactStatus) -> &'static str {
    match value {
        neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate => "candidate",
        neural_stream_memory_ir_contracts_core::ArtifactStatus::Active => "active",
        neural_stream_memory_ir_contracts_core::ArtifactStatus::Invalid => "invalid",
        neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted => "retracted",
        neural_stream_memory_ir_contracts_core::ArtifactStatus::Superseded => "superseded",
        neural_stream_memory_ir_contracts_core::ArtifactStatus::Tainted => "tainted",
        neural_stream_memory_ir_contracts_core::ArtifactStatus::Disabled => "disabled",
    }
}

pub(crate) const fn family_label(
    family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
) -> &'static str {
    match family {
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence => "evidence",
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode => "episode",
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim => {
            "candidate-claim"
        }
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::VerifiedClaim => {
            "verified-claim"
        }
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Conflict => "conflict",
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Hypothesis => {
            "hypothesis"
        }
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::SymbolicRule => {
            "symbolic-rule"
        }
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TypedSkill => {
            "typed-skill"
        }
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TrainingRequest => {
            "training-request"
        }
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TrainingSet => {
            "training-set"
        }
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::ParametricPatch => {
            "parametric-patch"
        }
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TaskImage => {
            "task-image"
        }
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Activation => {
            "activation"
        }
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::LatentEncoding => {
            "latent-encoding"
        }
    }
}

pub(super) const fn evidence_kind_label(
    kind: neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind,
) -> &'static str {
    match kind {
        neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Observation => {
            "observation"
        }
        neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Assertion => {
            "assertion"
        }
        neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Execution => {
            "execution"
        }
    }
}

pub(super) const fn reference_role_label(
    role: neural_stream_memory_ir_contracts_core::contracts::ReferenceRole,
) -> &'static str {
    match role {
        neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Compiler => "compiler",
        neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Policy => "policy",
        neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Evidence => "evidence",
        neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Predecessor => {
            "predecessor"
        }
        neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Test => "test",
    }
}
