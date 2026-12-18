//! Translate externally supplied proposal data into the existing core types.

pub(super) fn identity(
    value: &str,
) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, &'static str> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    {
        return Err("invalid-content-identity");
    }
    let digest = blake3::Hash::from_hex(value).map_err(|_| "invalid-content-identity")?;
    Ok(neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(*digest.as_bytes()))
}

fn references(
    rows: Vec<super::wire::Reference>,
) -> Result<Vec<neural_stream_memory_ir_core::patch::EvidenceReference>, &'static str> {
    rows.into_iter()
        .map(|row| {
            Ok(neural_stream_memory_ir_core::patch::EvidenceReference {
                identity: identity(&row.identity)?,
                role: row.role.domain(),
            })
        })
        .collect()
}

fn target(
    row: Option<super::wire::Target>,
) -> Result<neural_stream_memory_ir_core::patch::TargetSelector, &'static str> {
    let Some(row) = row else {
        return Ok(neural_stream_memory_ir_core::patch::TargetSelector::None);
    };
    let family = row.family.domain();
    let identity = identity(&row.identity)?;
    let surface = row.surface.domain();
    let expected = row.expected.domain();
    let selected = match row.selector {
        super::wire::Selector::Exact => {
            neural_stream_memory_ir_core::patch::TargetSelector::Exact {
                family,
                identity,
                surface,
                expected,
            }
        }
        super::wire::Selector::DeclaredNew => {
            neural_stream_memory_ir_core::patch::TargetSelector::DeclaredNew {
                family,
                identity,
                surface,
                expected,
            }
        }
        _ => return Err("invalid-target-selector"),
    };
    debug_assert!(matches!(
        selected,
        neural_stream_memory_ir_core::patch::TargetSelector::Exact {
            identity: target_identity,
            ..
        } | neural_stream_memory_ir_core::patch::TargetSelector::DeclaredNew {
            identity: target_identity,
            ..
        } if target_identity == identity
    ));
    debug_assert!(matches!(
        selected,
        neural_stream_memory_ir_core::patch::TargetSelector::Exact {
            family: target_family,
            ..
        } | neural_stream_memory_ir_core::patch::TargetSelector::DeclaredNew {
            family: target_family,
            ..
        } if target_family == family
    ));
    Ok(selected)
}

fn operation(
    row: super::wire::Operation,
) -> Result<neural_stream_memory_ir_core::patch::OperationDraft, &'static str> {
    let evidence = neural_stream_memory_ir_core::patch::SemanticEvidence {
        support: references(row.evidence.support)?,
        counterexamples: references(row.evidence.counterexamples)?,
        contradictions: references(row.evidence.contradictions)?,
        uncertainty_ppm: row.evidence.uncertainty_ppm,
    };
    Ok(neural_stream_memory_ir_core::patch::OperationDraft {
        kind: row.kind.domain(),
        target: target(row.target)?,
        evidence,
        dependencies: row
            .dependencies
            .iter()
            .map(|item| identity(item))
            .collect::<Result<_, _>>()?,
        abstention: row.abstention.map(super::wire::Reason::domain),
    })
}

pub(super) fn proposal(
    row: super::wire::Proposal,
    context: &super::wire::Context,
    model_id: &str,
) -> Result<neural_stream_memory_ir_core::patch::ProposalDraft, &'static str> {
    if row.schema != "neural-stream.looped-proposal.v1" {
        return Err("proposal-schema-drift");
    }
    if row.model != model_id || row.compiler != context.compiler || row.policy != context.policy {
        return Err("proposal-binding-drift");
    }
    if row.parent_epoch != context.parent_epoch || row.input_notes != context.input_notes {
        return Err("proposal-parent-or-notes-drift");
    }
    let draft = neural_stream_memory_ir_core::patch::ProposalDraft {
        identity: neural_stream_memory_ir_core::patch::ProposalIdentity::from_content(identity(
            &row.identity,
        )?),
        model: neural_stream_memory_ir_core::patch::ModelIdentity::from_content(identity(
            &row.model,
        )?),
        family: row.family.domain(),
        compiler: neural_stream_memory_ir_core::patch::CompilerIdentity::from_content(identity(
            &row.compiler,
        )?),
        policy: identity(&row.policy)?,
        parent_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
            identity(&row.parent_epoch)?,
        ),
        input_notes: row
            .input_notes
            .iter()
            .map(|item| identity(item))
            .collect::<Result<_, _>>()?,
        operations: row
            .operations
            .into_iter()
            .map(operation)
            .collect::<Result<_, _>>()?,
    };
    debug_assert_eq!(draft.input_notes.len(), context.input_notes.len());
    debug_assert!(draft.operations.iter().all(|operation| !matches!(
        operation.target,
        neural_stream_memory_ir_core::patch::TargetSelector::AllRelated { .. }
    )));
    Ok(draft)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity_text(byte: u8) -> String {
        format!("{byte:02x}").repeat(32)
    }

    fn proposal_fixture() -> super::super::wire::Proposal {
        serde_json::from_value(serde_json::json!({
            "schema": "neural-stream.looped-proposal.v1",
            "identity": identity_text(0x11),
            "model": identity_text(0x12),
            "family": "language-model",
            "compiler": identity_text(0x13),
            "policy": identity_text(0x14),
            "parent_epoch": identity_text(0x15),
            "input_notes": [identity_text(0x16)],
            "operations": []
        }))
        .expect("valid wire proposal fixture")
    }

    fn context_fixture() -> super::super::wire::Context {
        serde_json::from_value(serde_json::json!({
            "artifacts": [],
            "evidence": [],
            "parent_epoch": identity_text(0x15),
            "compiler": identity_text(0x13),
            "policy": identity_text(0x14),
            "input_notes": [identity_text(0x16)],
            "current_time": 10,
            "authority": {
                "decision_id": identity_text(0x17),
                "can_propose": true,
                "allowed_families": [],
                "observed_at": 1,
                "valid_until": 20
            },
            "boundary_closed_at": 1,
            "note_recorded_at": 1,
            "input_limit": 32,
            "operation_limit": 16
        }))
        .expect("valid wire context fixture")
    }

    // This pins the lowercase hexadecimal wire identity policy and canonical decoded bytes.
    #[test]
    fn identity_accepts_lowercase_and_rejects_uppercase_hex() {
        assert_eq!(
            identity(&identity_text(1)),
            Ok(neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([1; 32]))
        );

        let mut uppercase = identity_text(0xab);
        uppercase.replace_range(0..1, "A");
        assert_eq!(identity(&uppercase), Err("invalid-content-identity"));

        let mut short = identity_text(1);
        short.pop();
        assert_eq!(identity(&short), Err("invalid-content-identity"));

        let mut non_hex = identity_text(1);
        non_hex.replace_range(0..1, "g");
        assert_eq!(identity(&non_hex), Err("invalid-content-identity"));
    }

    // This pins the fixed-size digest parser that independently rejects bad lengths and digits.
    #[test]
    fn digest_decoder_rejects_wrong_length_and_non_hex_input() {
        let short = identity_text(1);
        assert!(blake3::Hash::from_hex(&short[..62]).is_err());
        assert!(blake3::Hash::from_hex("gg".repeat(32)).is_err());
    }

    // This pins the semantically distinct absence of a target from an unknown selector.
    #[test]
    fn target_none_maps_to_the_none_selector() {
        assert_eq!(
            target(None),
            Ok(neural_stream_memory_ir_core::patch::TargetSelector::None)
        );
    }

    // This pins the declared-new target arm and its exact typed fields.
    #[test]
    fn target_declared_new_preserves_identity_and_selector_fields() {
        let wire_target = super::super::wire::Target {
            selector: super::super::wire::Selector::DeclaredNew,
            family: super::super::wire::Family::Episode,
            identity: identity_text(0x21),
            surface: super::super::wire::Surface::Content,
            expected: super::super::wire::Effect::ReplaceVersion,
        };
        assert_eq!(
            target(Some(wire_target)),
            Ok(
                neural_stream_memory_ir_core::patch::TargetSelector::DeclaredNew {
                    family:
                        neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
                    identity: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
                        [0x21; 32]
                    ),
                    surface: neural_stream_memory_ir_core::patch::ChangedSurface::Content,
                    expected: neural_stream_memory_ir_core::patch::ExpectedEffect::ReplaceVersion,
                }
            )
        );
    }

    // This pins all three proposal-to-request identity bindings independently.
    #[test]
    fn proposal_model_compiler_and_policy_must_match_context() {
        let mut wire_proposal = proposal_fixture();
        wire_proposal.model = identity_text(0x31);
        assert_eq!(
            proposal(wire_proposal, &context_fixture(), &identity_text(0x12)),
            Err("proposal-binding-drift")
        );

        let mut wire_proposal = proposal_fixture();
        wire_proposal.compiler = identity_text(0x32);
        assert_eq!(
            proposal(wire_proposal, &context_fixture(), &identity_text(0x12)),
            Err("proposal-binding-drift")
        );

        let mut wire_proposal = proposal_fixture();
        wire_proposal.policy = identity_text(0x33);
        assert_eq!(
            proposal(wire_proposal, &context_fixture(), &identity_text(0x12)),
            Err("proposal-binding-drift")
        );
    }

    // This pins both the proposal parent epoch and the complete input-note binding.
    #[test]
    fn proposal_parent_epoch_and_input_notes_must_match_context() {
        let mut wire_proposal = proposal_fixture();
        wire_proposal.parent_epoch = identity_text(0x41);
        assert_eq!(
            proposal(wire_proposal, &context_fixture(), &identity_text(0x12)),
            Err("proposal-parent-or-notes-drift")
        );

        let mut wire_proposal = proposal_fixture();
        wire_proposal.input_notes = vec![identity_text(0x42)];
        assert_eq!(
            proposal(wire_proposal, &context_fixture(), &identity_text(0x12)),
            Err("proposal-parent-or-notes-drift")
        );
    }
}
