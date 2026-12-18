//! Map explicit, frozen fixture facts into the core's proposal-only request.

pub(super) fn compile_input(
    context: &super::wire::Context,
    family: super::wire::ModelFamily,
) -> Result<crate::patch::CompileInput, &'static str> {
    let epoch = neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
        super::parse::identity(&context.parent_epoch)?,
    );
    let artifacts = artifact_facts(&context.artifacts)?;
    let evidence = evidence_facts(&context.evidence)?;
    let notes = buffered_notes(&context.input_notes, epoch, context.note_recorded_at)?;
    let authority = proposal_authority(&context.authority)?;
    let identities = collect_identities(&artifacts, &evidence, &notes);
    let compiled = crate::patch::CompileInput {
        model_request: neural_stream_memory_ir_core::patch::ModelRequest {
            family: family.domain(),
            parent_epoch: epoch,
            context: identities,
            available_families: authority.allowed_families.clone(),
            input_limit: context.input_limit,
            operation_limit: context.operation_limit,
        },
        closed_epoch: epoch,
        boundary_closed_at: context.boundary_closed_at,
        current_time: context.current_time,
        notes,
        validation: neural_stream_memory_ir_core::patch::ValidationContext {
            current_epoch: epoch,
            current_time: context.current_time,
            artifacts,
            evidence,
            authority,
        },
    };
    debug_assert_eq!(compiled.model_request.parent_epoch, compiled.closed_epoch);
    debug_assert_eq!(compiled.validation.current_epoch, compiled.closed_epoch);
    debug_assert!(
        compiled
            .notes
            .iter()
            .all(|note| note.epoch == compiled.closed_epoch)
    );
    Ok(compiled)
}

fn artifact_facts(
    rows: &[super::wire::Artifact],
) -> Result<Vec<neural_stream_memory_ir_core::patch::ArtifactFact>, &'static str> {
    rows.iter()
        .map(|row| {
            Ok(neural_stream_memory_ir_core::patch::ArtifactFact {
                identity: super::parse::identity(&row.id)?,
                family: row.family.domain(),
                active: row.active,
            })
        })
        .collect()
}

fn evidence_facts(
    rows: &[super::wire::EvidenceFact],
) -> Result<Vec<neural_stream_memory_ir_core::patch::EvidenceFact>, &'static str> {
    rows.iter()
        .map(|row| {
            Ok(neural_stream_memory_ir_core::patch::EvidenceFact {
                identity: super::parse::identity(&row.id)?,
                role: row.role.domain(),
                admitted: row.admitted,
                retracted: row.retracted,
                valid_until: row.valid_until,
            })
        })
        .collect()
}

fn buffered_notes(
    rows: &[String],
    epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    recorded_at: i64,
) -> Result<Vec<neural_stream_memory_ir_core::patch::BufferedNote>, &'static str> {
    rows.iter()
        .map(|note| {
            Ok(neural_stream_memory_ir_core::patch::BufferedNote {
                identity: super::parse::identity(note)?,
                epoch,
                recorded_at,
            })
        })
        .collect()
}

fn proposal_authority(
    row: &super::wire::Authority,
) -> Result<neural_stream_memory_ir_core::patch::ProposalAuthorityFacts, &'static str> {
    Ok(
        neural_stream_memory_ir_core::patch::ProposalAuthorityFacts {
            decision_identity: super::parse::identity(&row.decision_id)?,
            can_propose: row.can_propose,
            allowed_families: row
                .allowed_families
                .iter()
                .map(|item| item.domain())
                .collect(),
            observed_at: row.observed_at,
            valid_until: row.valid_until,
        },
    )
}

fn collect_identities(
    artifacts: &[neural_stream_memory_ir_core::patch::ArtifactFact],
    evidence: &[neural_stream_memory_ir_core::patch::EvidenceFact],
    notes: &[neural_stream_memory_ir_core::patch::BufferedNote],
) -> Vec<neural_stream_memory_ir_contracts_core::ContentIdentity> {
    let identity_count = artifacts
        .len()
        .saturating_add(evidence.len())
        .saturating_add(notes.len());
    let mut identities = Vec::with_capacity(identity_count);
    identities.extend(artifacts.iter().map(|row| row.identity));
    identities.extend(evidence.iter().map(|row| row.identity));
    identities.extend(notes.iter().map(|row| row.identity));
    debug_assert_eq!(identities.len(), identity_count);
    identities
}
