type Admit = fn(
    neural_stream_memory_ir_contracts_core::contracts::PayloadDraft,
) -> Result<
    neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
>;

pub(crate) const fn identity(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

pub(crate) fn reference(
    role: neural_stream_memory_ir_contracts_core::contracts::ReferenceRole,
    family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily,
    byte: u8,
) -> neural_stream_memory_ir_contracts_core::contracts::ArtifactReference {
    neural_stream_memory_ir_contracts_core::contracts::ArtifactReference::bind(
        role,
        family,
        identity(byte),
    )
}

fn observed(byte: u8) -> neural_stream_memory_ir_contracts_core::contracts::ArtifactReference {
    reference(
        neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Evidence,
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
        byte,
    )
}

fn policy(byte: u8) -> neural_stream_memory_ir_contracts_core::contracts::ArtifactReference {
    reference(
        neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Policy,
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::SymbolicRule,
        byte,
    )
}

fn draft(
    references: Vec<neural_stream_memory_ir_contracts_core::contracts::ArtifactReference>,
    inputs: Vec<neural_stream_memory_ir_contracts_core::contracts::DomainText>,
    evidence_kind: Option<neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind>,
    attachment_identity: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
) -> Result<
    neural_stream_memory_ir_contracts_core::contracts::PayloadDraft,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
> {
    Ok(
        neural_stream_memory_ir_contracts_core::contracts::PayloadDraft {
            schema_version: 1,
            content: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
                "content",
                "fixture-value",
            )?,
            inputs,
            references,
            evidence_kind,
            attachment_identity,
        },
    )
}

fn admit(
    operation: Admit,
    references: Vec<neural_stream_memory_ir_contracts_core::contracts::ArtifactReference>,
) -> Result<
    neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
> {
    operation(draft(references, Vec::new(), None, None)?)
}

pub(crate) fn foundational() -> Result<
    Vec<neural_stream_memory_ir_contracts_core::contracts::MemoryPayload>,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
> {
    let payloads = vec![
        neural_stream_memory_ir_contracts_core::contracts::admit_evidence(draft(
            Vec::new(),
            Vec::new(),
            Some(neural_stream_memory_ir_contracts_core::contracts::EvidenceRecordKind::Execution),
            None,
        )?)?,
        admit(
            neural_stream_memory_ir_contracts_core::contracts::admit_episode,
            vec![observed(1)],
        )?,
        admit(
            neural_stream_memory_ir_contracts_core::contracts::admit_candidate_claim,
            vec![observed(2)],
        )?,
        admit(
            neural_stream_memory_ir_contracts_core::contracts::admit_verified_claim,
            vec![observed(3), policy(4)],
        )?,
        conflict()?,
        admit(
            neural_stream_memory_ir_contracts_core::contracts::admit_hypothesis,
            vec![observed(7)],
        )?,
    ];
    debug_assert_eq!(payloads.len(), 6);
    debug_assert_eq!(
        payloads[0].family(),
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence
    );
    Ok(payloads)
}

fn conflict() -> Result<
    neural_stream_memory_ir_contracts_core::contracts::MemoryPayload,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
> {
    neural_stream_memory_ir_contracts_core::contracts::admit_conflict(draft(
        vec![
            reference(
                neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Evidence,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::CandidateClaim,
                5,
            ),
            reference(
                neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Evidence,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::VerifiedClaim,
                6,
            ),
        ],
        Vec::new(),
        None,
        None,
    )?)
}

pub(crate) fn executable() -> Result<
    Vec<neural_stream_memory_ir_contracts_core::contracts::MemoryPayload>,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
> {
    let payloads = vec![
        neural_stream_memory_ir_contracts_core::contracts::admit_symbolic_rule(draft(
            vec![policy(8)],
            vec![
                neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("input", "x")?,
            ],
            None,
            None,
        )?)?,
        admit(
            neural_stream_memory_ir_contracts_core::contracts::admit_typed_skill,
            vec![reference(
                neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Test,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence,
                9,
            )],
        )?,
        admit(
            neural_stream_memory_ir_contracts_core::contracts::admit_training_request,
            vec![observed(11), policy(12)],
        )?,
        admit(
            neural_stream_memory_ir_contracts_core::contracts::admit_training_set,
            vec![reference(
                neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Evidence,
                neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
                13,
            )],
        )?,
    ];
    debug_assert_eq!(payloads.len(), 4);
    debug_assert_eq!(
        payloads[0].family(),
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::SymbolicRule
    );
    Ok(payloads)
}

pub(crate) fn materialized() -> Result<
    Vec<neural_stream_memory_ir_contracts_core::contracts::MemoryPayload>,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
> {
    let compiler = reference(
        neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Compiler,
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TypedSkill,
        10,
    );
    let payloads = vec![
        neural_stream_memory_ir_contracts_core::contracts::admit_parametric_patch(draft(
            vec![compiler.clone()],
            Vec::new(),
            None,
            Some(identity(14)),
        )?)?,
        admit(
            neural_stream_memory_ir_contracts_core::contracts::admit_task_image,
            vec![compiler, policy(15), observed(16)],
        )?,
        admit(
            neural_stream_memory_ir_contracts_core::contracts::admit_activation,
            vec![
                reference(
                    neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Evidence,
                    neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::TaskImage,
                    17,
                ),
                reference(
                    neural_stream_memory_ir_contracts_core::contracts::ReferenceRole::Compiler,
                    neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::ParametricPatch,
                    18,
                ),
            ],
        )?,
        neural_stream_memory_ir_contracts_core::contracts::admit_latent_encoding(draft(
            vec![observed(19)],
            Vec::new(),
            None,
            Some(identity(20)),
        )?)?,
    ];
    debug_assert_eq!(payloads.len(), 4);
    debug_assert_eq!(
        payloads[0].family(),
        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::ParametricPatch
    );
    Ok(payloads)
}

pub(crate) fn all_payloads() -> Result<
    Vec<neural_stream_memory_ir_contracts_core::contracts::MemoryPayload>,
    neural_stream_memory_ir_contracts_core::contracts::PayloadError,
> {
    let mut payloads = foundational()?;
    payloads.extend(executable()?);
    payloads.extend(materialized()?);
    Ok(payloads)
}
