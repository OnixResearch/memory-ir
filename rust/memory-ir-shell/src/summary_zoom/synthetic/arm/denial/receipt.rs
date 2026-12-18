use super::*;

pub(super) struct Before {
    pub(super) initial_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    repository_receipts: u32,
    admission_receipts: u32,
    audits: u64,
    queries: u64,
    receipt_wall_ns: u128,
    model_calls: usize,
}

struct ExpectedReceipts {
    queries: u64,
    audits: u64,
}

impl Before {
    pub(super) fn capture(host: &Repository) -> Result<Self, Failure> {
        let initial_epoch = host.active_epoch();
        let repository_receipts = host.repository_receipts_count();
        let admission_receipts = host.admission_receipts_count();
        let audits = host.restricted_audit_count();
        let queries = host.recorded_query_count();
        let receipt_wall_ns = host.admission_receipt_wall_ns();
        let model_calls = host
            .model()
            .ok_or(Failure::Invalid("forged control model ownership absent"))?
            .calls()
            .len();
        Ok(Self {
            initial_epoch,
            repository_receipts,
            admission_receipts,
            audits,
            queries,
            receipt_wall_ns,
            model_calls,
        })
    }

    pub(super) fn check(
        &self,
        host: &Repository,
        artifact: &ArtifactId,
        next: neural_stream_memory_ir_store_core::store::EpochIdentity,
        role: neural_stream_memory_ir_core::summary_zoom::ProposedRole,
    ) -> Result<(), Failure> {
        let expected_queries = self
            .queries
            .checked_add(u64::from(
                role == neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
            ))
            .ok_or(Failure::Invalid("forged query receipt count overflow"))?;
        let expected_audits = self
            .audits
            .checked_add(2)
            .ok_or(Failure::Invalid("forged control audit count overflow"))?;
        let expected = ExpectedReceipts {
            queries: expected_queries,
            audits: expected_audits,
        };
        if !self.is_unchanged(host, artifact, next, expected)? {
            return Err(Failure::Invalid(
                "forged admission published or lacked audit",
            ));
        }
        Ok(())
    }

    fn is_unchanged(
        &self,
        host: &Repository,
        artifact: &ArtifactId,
        next: neural_stream_memory_ir_store_core::store::EpochIdentity,
        expected: ExpectedReceipts,
    ) -> Result<bool, Failure> {
        let model_calls = host
            .model()
            .ok_or(Failure::Invalid("forged control model ownership lost"))?
            .calls()
            .len();
        Ok([
            host.active_epoch() == self.initial_epoch,
            host.repository_receipts_count() == self.repository_receipts,
            host.admission_receipts_count() == self.admission_receipts,
            host.recorded_query_count() == expected.queries,
            host.restricted_audit_count() == expected.audits,
            host.admission_receipt_wall_ns() == self.receipt_wall_ns,
            model_calls == self.model_calls,
            host.forged_artifact_absent(artifact, next),
        ]
        .into_iter()
        .all(|observed| observed))
    }
}
