//! Execute a repository rollback and disclose only its observed active epoch.

/// Apply an admitted rollback, as the repository transaction derived from
/// `label`, and verify publication before reporting its effects.
pub(super) fn execute(
    host: &mut super::super::super::simulator::Host,
    target: neural_stream_memory_ir_store_core::store::EpochIdentity,
    label: &str,
    is_authority_unperturbed: bool,
) -> Result<
    Result<(crate::commit::RepositoryReceipt, super::super::RollbackRow), super::super::Step>,
    super::super::super::Error,
> {
    let mode = neural_stream_memory_ir_store_core::store::TransactionMode::Rollback { target };
    let mut request =
        super::super::repository::transaction(label, host.state.active_epoch.identity(), mode);
    if !is_authority_unperturbed {
        request.authority.can_rollback = false;
    }
    let receipt = match crate::commit::execute_transaction(
        host,
        request,
        super::super::super::simulator::persistence::repository_policy(),
        &[],
    ) {
        Ok(crate::commit::ExecutionOutcome::Observed(receipt)) => receipt,
        Ok(crate::commit::ExecutionOutcome::Replay(prior)) => {
            return Ok(Err(super::super::Step::Denied(format!(
                "rollback:replay:{prior:?}"
            ))));
        }
        Err(error) => {
            return Ok(Err(super::super::Step::Denied(format!(
                "rollback:{error:?}"
            ))));
        }
    };
    if receipt.status != crate::commit::ExecutionStatus::Published {
        return Ok(Err(super::super::Step::Interrupted(format!(
            "rollback:{:?}",
            receipt.status
        ))));
    }
    if host.state.active_epoch.identity() != target {
        return Ok(Err(super::super::Step::Interrupted(
            "rollback:active-epoch-mismatch".to_string(),
        )));
    }
    let row = match checked_disclosure(host, &receipt)? {
        Ok(row) => row,
        Err(step) => return Ok(Err(step)),
    };
    Ok(Ok((receipt, row)))
}

/// Reject a published receipt that did not actually transition the claim.
fn checked_disclosure(
    host: &super::super::super::simulator::Host,
    receipt: &crate::commit::RepositoryReceipt,
) -> Result<Result<super::super::RollbackRow, super::super::Step>, super::super::super::Error> {
    let row = disclose(host, receipt)?;
    if row.is_claim_visible || !receipt.rollback_transition {
        return Ok(Err(super::super::Step::Denied(
            "rollback:claim-still-visible".to_string(),
        )));
    }
    Ok(Ok(row))
}

/// Observed rollback disclosure; the claim must be gone from the active epoch.
fn disclose(
    host: &super::super::super::simulator::Host,
    receipt: &crate::commit::RepositoryReceipt,
) -> Result<super::super::RollbackRow, super::super::super::Error> {
    let active_epoch = host.state.active_epoch.identity();
    if super::super::super::hex(active_epoch.content_identity()) != receipt.publication_epoch_blake3
    {
        return Err(super::super::super::Error::Fixture("rollback active epoch"));
    }
    let claim = super::super::artifact_id(super::super::CLAIM_ARTIFACT)?;
    let is_claim_visible = host
        .active_artifacts()
        .iter()
        .any(|record| record.artifact_id == claim);
    debug_assert!(!receipt.evidence_deleted);
    Ok(super::super::RollbackRow {
        restored_epoch_blake3: super::super::super::hex(active_epoch.content_identity()),
        receipt_blake3: receipt.receipt_blake3.clone(),
        is_claim_visible,
        irreversible_effect_count: host.effects.inference_count,
        is_external_effect_reversed: false,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn published_receipt_without_transition_is_denied() -> Result<(), crate::pilot::Error> {
        let mut root = crate::pilot::compose(&crate::pilot::declaration())?;
        crate::pilot::run_path(&mut root, crate::pilot::stages::Control::None)?;
        let mut receipt = root
            .host
            .repository_receipts
            .last()
            .cloned()
            .ok_or(crate::pilot::Error::Fixture("rollback receipt"))?;
        assert_eq!(receipt.status, crate::commit::ExecutionStatus::Published);
        receipt.rollback_transition = false;
        assert!(matches!(
            super::checked_disclosure(&root.host, &receipt)?,
            Err(crate::pilot::stages::Step::Denied(label)) if label == "rollback:claim-still-visible"
        ));
        Ok(())
    }

    #[test]
    fn published_receipt_refuses_a_different_active_epoch() -> Result<(), crate::pilot::Error> {
        let mut root = crate::pilot::compose(&crate::pilot::declaration())?;
        let run = crate::pilot::run_path(&mut root, crate::pilot::stages::Control::None)?;
        let target = run
            .context
            .parent_epoch
            .ok_or(crate::pilot::Error::Fixture("rollback target"))?;
        let receipt = root
            .host
            .repository_receipts
            .last()
            .cloned()
            .ok_or(crate::pilot::Error::Fixture("rollback receipt"))?;
        assert_eq!(receipt.status, crate::commit::ExecutionStatus::Published);
        assert!(receipt.rollback_transition);
        assert_eq!(root.host.state.active_epoch.identity(), target);
        let wrong_epoch = root
            .host
            .state
            .retained_epochs
            .iter()
            .copied()
            .find(|epoch| epoch.identity() != target)
            .ok_or(crate::pilot::Error::Fixture("wrong epoch"))?;
        root.host.state.active_epoch = wrong_epoch;
        assert_ne!(root.host.state.active_epoch.identity(), target);
        assert_eq!(
            super::disclose(&root.host, &receipt),
            Err(crate::pilot::Error::Fixture("rollback active epoch"))
        );
        Ok(())
    }

    #[test]
    // A visible claim is rejected even when the receipt claims a rollback transition.
    fn visible_claim_is_independently_denied() -> Result<(), crate::pilot::Error> {
        let mut root = crate::pilot::compose(&crate::pilot::declaration())?;
        let _run = crate::pilot::run_until(
            &mut root,
            crate::pilot::Control::None,
            neural_stream_memory_ir_core::pilot::Stage::Commit,
        )?;
        let mut receipt = root
            .host
            .repository_receipts
            .last()
            .cloned()
            .ok_or(crate::pilot::Error::Fixture("commit receipt"))?;
        assert_eq!(receipt.status, crate::commit::ExecutionStatus::Published);
        assert!(!receipt.rollback_transition);
        assert!(
            root.host
                .active_artifacts()
                .iter()
                .any(|record| record.artifact_id.as_str() == crate::pilot::CLAIM_ARTIFACT)
        );
        receipt.rollback_transition = true;
        let result = super::checked_disclosure(&root.host, &receipt)?;
        assert!(matches!(
            &result,
            Err(crate::pilot::stages::Step::Denied(label)) if label == "rollback:claim-still-visible"
        ));
        Ok(())
    }
}
