//! Scenario runner for the bounded disaster-recovery campaign.

mod reporting;

/// Expected result of one bounded drill.
pub(super) struct Expect {
    /// Expected `status:decision` pair, or an explicit failure label.
    pub outcome: &'static str,
    /// Expected refusal or stop label, when the drill expects one.
    pub refusal: Option<&'static str>,
    /// Expected total adapter calls.
    pub adapter_calls: u32,
    /// Expected active-pointer publication calls.
    pub publication_calls: u32,
    /// Expected role-transition calls.
    pub transition_calls: u32,
    /// Expected durable-copy claim.
    pub durable_copy_claimed: bool,
    /// Expected replica write-authority claim.
    pub write_authority_claimed: bool,
    /// Expected durable observation.
    pub is_observed: bool,
    /// Expected replay of an existing receipt.
    pub is_replayed: bool,
    /// Expected number of named pending copies.
    pub pending_count: usize,
    /// Whether a recovery-point measurement must exist.
    pub has_point: bool,
    /// Whether a recovery-time measurement must exist.
    pub has_time: bool,
    /// Whether a receipt must be recorded or replayed.
    pub has_receipt: bool,
}

/// Build one expectation with no refusal and no effect claims.
pub(super) const fn expect(outcome: &'static str, adapter_calls: u32) -> Expect {
    Expect {
        outcome,
        refusal: None,
        adapter_calls,
        publication_calls: 0,
        transition_calls: 0,
        durable_copy_claimed: false,
        write_authority_claimed: false,
        is_observed: false,
        is_replayed: false,
        pending_count: 0,
        has_point: false,
        has_time: false,
        has_receipt: true,
    }
}

impl Expect {
    /// Compare the outcome, the refusal or stop label, actual adapter
    /// effects, and receipt measurements independently.
    fn matches(
        &self,
        outcome: &str,
        receipt: Option<&crate::recovery::evidence::Receipt>,
        is_replayed: bool,
        harness: &super::adapter::Harness,
    ) -> bool {
        outcome == self.outcome
            && receipt.and_then(|value| value.refusal) == self.refusal
            && harness.calls() == self.adapter_calls
            && harness.publication_calls() == self.publication_calls
            && harness.transition_calls() == self.transition_calls
            && is_replayed == self.is_replayed
            && self.effects_match(receipt)
            && self.measurements_match(receipt)
    }

    /// Negative controls must not claim an effect the adapter did not perform.
    fn effects_match(&self, receipt: Option<&crate::recovery::evidence::Receipt>) -> bool {
        receipt.is_some_and(|value| value.durable_copy_claimed) == self.durable_copy_claimed
            && receipt.is_some_and(|value| value.write_authority_claimed)
                == self.write_authority_claimed
            && receipt.is_some_and(|value| value.is_observed) == self.is_observed
    }

    /// Compare the measured recovery point/time and named pending copies.
    fn measurements_match(&self, receipt: Option<&crate::recovery::evidence::Receipt>) -> bool {
        reporting::pending_count(receipt) == self.pending_count
            && receipt.is_some_and(|value| value.recovery_point_transactions.is_some())
                == self.has_point
            && receipt.is_some_and(|value| value.recovery_time_seconds.is_some()) == self.has_time
            && receipt.is_some() == self.has_receipt
    }

    /// Expect this refusal or stop label.
    pub(super) const fn refused(mut self, label: &'static str) -> Self {
        self.refusal = Some(label);
        self
    }

    /// Expect one active-pointer publication call.
    pub(super) const fn published(mut self) -> Self {
        self.publication_calls = 1;
        self
    }

    /// Expect one observed role transition.
    pub(super) const fn transitioned(mut self) -> Self {
        self.transition_calls = 1;
        self
    }

    /// Expect a durable-copy claim.
    pub(super) const fn durable(mut self) -> Self {
        self.durable_copy_claimed = true;
        self
    }

    /// Expect a durable observation.
    pub(super) const fn observed(mut self) -> Self {
        self.is_observed = true;
        self
    }

    /// Expect a replayed receipt.
    pub(super) const fn replayed(mut self) -> Self {
        self.is_replayed = true;
        self
    }

    /// Expect this many named pending copies.
    pub(super) const fn pending(mut self, count: usize) -> Self {
        self.pending_count = count;
        self
    }

    /// Expect a recovery-point measurement.
    pub(super) const fn measured(mut self) -> Self {
        self.has_point = true;
        self
    }

    /// Expect a recovery-point and recovery-time measurement.
    pub(super) const fn timed(mut self) -> Self {
        self.has_point = true;
        self.has_time = true;
        self
    }

    /// Expect no receipt at all.
    pub(super) const fn unreceipted(mut self) -> Self {
        self.has_receipt = false;
        self
    }
}

/// One configured drive of the bounded drill.
pub(super) enum Drive {
    /// One backup application request.
    Backup(crate::recovery::BackupRequest),
    /// One restore application request.
    Restore(crate::recovery::RestoreRequest),
    /// One replica application request.
    Replica(crate::recovery::ReplicaRequest),
    /// One failover application request.
    Failover(crate::recovery::FailoverRequest),
    /// One failover application request sent twice.
    RepeatedFailover(crate::recovery::FailoverRequest),
    /// One retention-propagation application request.
    Propagation(crate::recovery::PropagationRequest),
}

impl Drive {
    /// Return this drive with `fault` injected into its request, so the
    /// receipt records the fault its drill names.
    fn with_fault(self, fault: Option<&'static str>) -> Self {
        match self {
            Self::Backup(request) => {
                Self::Backup(crate::recovery::BackupRequest { fault, ..request })
            }
            Self::Restore(request) => {
                Self::Restore(crate::recovery::RestoreRequest { fault, ..request })
            }
            Self::Replica(request) => {
                Self::Replica(crate::recovery::ReplicaRequest { fault, ..request })
            }
            Self::Failover(request) => {
                Self::Failover(crate::recovery::FailoverRequest { fault, ..request })
            }
            Self::RepeatedFailover(request) => {
                Self::RepeatedFailover(crate::recovery::FailoverRequest { fault, ..request })
            }
            Self::Propagation(request) => {
                Self::Propagation(crate::recovery::PropagationRequest { fault, ..request })
            }
        }
    }
}

/// Return the fault one drill injects, or none for a drill whose fault label
/// is "none".
fn injected_fault(fault: &'static str) -> Option<&'static str> {
    (fault != "none").then_some(fault)
}

/// One bounded drill input.
pub(super) struct CaseInput {
    /// Stable drill identity.
    pub id: &'static str,
    /// Injected fault label.
    pub fault: &'static str,
    /// Configured adapter behaviour.
    pub config: super::adapter::Config,
    /// Configured drive.
    pub drive: Drive,
    /// Expected result.
    pub expected: Expect,
}

/// Run one bounded drill through the application flows.
pub(super) fn evaluate_case(
    input: CaseInput,
) -> Result<super::model::CaseRow, crate::recovery::Failure> {
    Ok(run_case(input).0)
}

/// Run one bounded drill, with its fault injected into the request, and
/// return its row with the receipt it recorded or replayed.
fn run_case(
    input: CaseInput,
) -> (
    super::model::CaseRow,
    Option<crate::recovery::evidence::Receipt>,
) {
    let mut harness = super::adapter::Harness::new(input.config);
    let drive = input.drive.with_fault(injected_fault(input.fault));
    let result = reporting::drive_request(&mut harness, &drive);
    let (outcome, receipt, is_replayed) = reporting::describe(&result);
    let is_expected = input
        .expected
        .matches(&outcome, receipt.as_ref(), is_replayed, &harness);
    debug_assert!(!is_replayed || harness.calls() > 0);
    let row = reporting::row(reporting::RowInput {
        id: input.id,
        fault: input.fault,
        harness: &harness,
        outcome,
        receipt: receipt.as_ref(),
        is_replayed,
        is_passed: is_expected,
    });
    (row, receipt)
}

/// Run the bounded deterministic disaster-recovery campaign.
pub fn evaluate_campaign() -> Result<super::model::CampaignOutput, crate::recovery::Failure> {
    let cases = super::controls::cases()?
        .into_iter()
        .chain(super::outcomes::cases()?)
        .map(evaluate_case)
        .collect::<Result<Vec<super::model::CaseRow>, crate::recovery::Failure>>()?;
    let is_all_passed = cases.iter().all(|row| row.passed);
    let case_count =
        u32::try_from(cases.len()).map_err(|_error| crate::recovery::Failure::Fixture)?;
    debug_assert_eq!(case_count, 39);
    debug_assert!(!cases.is_empty());
    Ok(super::model::CampaignOutput {
        schema: "neural-stream.memory-recovery-campaign.v1",
        verdict: if is_all_passed {
            "MEMORY_RECOVERY_CONFORMANT"
        } else {
            "MEMORY_RECOVERY_INCOMPLETE"
        },
        case_count,
        all_passed: is_all_passed,
        cases,
        has_effect_authority: false,
        non_claims: vec![
            "the campaign is a simulation and proves no production disaster recovery",
            "backup presence and replica freshness authorize no failover",
            "one bounded campaign is not an availability, durability, or service guarantee",
            "the contract covers one fenced writer and no multi-writer consensus",
            "recovery metrics are drill measurements, not service level objectives",
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::super::adapter::{Config, Harness};
    use crate::recovery::{Outcome, Receipt, Status};

    fn receipt(outcome: Outcome) -> Receipt {
        match outcome {
            Outcome::Observed(receipt) | Outcome::Replay(receipt) => *receipt,
        }
    }

    fn identity_hex(byte: u8) -> String {
        blake3::Hash::from_bytes([byte; 32]).to_hex().to_string()
    }

    enum TransitionObservation {
        NotTransitioned,
        MismatchedWriter,
        MismatchedEpoch,
    }

    struct TransitionHarness {
        inner: Harness,
        observation: TransitionObservation,
    }

    impl TransitionHarness {
        fn new(observation: TransitionObservation) -> Self {
            Self {
                inner: Harness::new(Config::passed()),
                observation,
            }
        }
    }

    impl crate::recovery::ReplicaPort for TransitionHarness {
        fn observe_replica(
            &mut self,
            replica: neural_stream_memory_ir_core::recovery::ReplicaIdentity,
        ) -> Result<
            neural_stream_memory_ir_core::recovery::ReplicaFacts,
            crate::materialization::PortFailure,
        > {
            crate::recovery::ReplicaPort::observe_replica(&mut self.inner, replica)
        }
    }

    impl crate::recovery::FencingPort for TransitionHarness {
        fn fence_writer(
            &mut self,
            writer: neural_stream_memory_ir_core::recovery::WriterIdentity,
        ) -> Result<crate::recovery::FencingObservation, crate::materialization::PortFailure>
        {
            crate::recovery::FencingPort::fence_writer(&mut self.inner, writer)
        }
    }

    impl crate::recovery::FailoverPort for TransitionHarness {
        fn transition_role(
            &mut self,
            plan: &neural_stream_memory_ir_core::recovery::FailoverPlan,
        ) -> Result<crate::recovery::RoleObservation, crate::materialization::PortFailure> {
            let mut observed =
                crate::recovery::FailoverPort::transition_role(&mut self.inner, plan)?;
            match self.observation {
                TransitionObservation::NotTransitioned => observed.is_transitioned = false,
                TransitionObservation::MismatchedWriter => {
                    observed.active_writer =
                        neural_stream_memory_ir_core::recovery::ReplicaIdentity::from_content(
                            super::super::sample::identity(0x65),
                        );
                }
                TransitionObservation::MismatchedEpoch => {
                    observed.epoch =
                        neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
                            super::super::sample::identity(0x84),
                        );
                }
            }
            Ok(observed)
        }
    }

    impl crate::recovery::ReceiptPort for TransitionHarness {
        fn prior_receipt(
            &mut self,
            idempotency: neural_stream_memory_ir_contracts_core::ContentIdentity,
        ) -> Result<Option<Receipt>, crate::materialization::PortFailure> {
            crate::recovery::ReceiptPort::prior_receipt(&mut self.inner, idempotency)
        }

        fn record_receipt(
            &mut self,
            receipt: &Receipt,
        ) -> Result<(), crate::materialization::PortFailure> {
            crate::recovery::ReceiptPort::record_receipt(&mut self.inner, receipt)
        }
    }

    /// Return the replica, failover, or propagation drill with this identity.
    fn outcome_case(id: &str) -> super::CaseInput {
        super::super::outcomes::cases()
            .unwrap()
            .into_iter()
            .find(|input| input.id == id)
            .expect("the campaign has this drill")
    }

    // A drill passes only on the refusal or stop it expects: its expected outcome reached through
    // another refusal is not that drill's result.
    #[test]
    fn a_drill_reaching_another_refusal_does_not_pass() {
        let mut keyed = super::super::controls::backup_missing_key();
        let super::Drive::Backup(request) = &mut keyed.drive else {
            panic!("backup-missing-key must drive a backup");
        };
        request.manifest.key_identity = Some(super::super::sample::key());
        request.manifest.retention =
            neural_stream_memory_ir_core::recovery::RetentionClass::Indefinite;
        request.policy.permits_indefinite_retention = false;
        let mut unfenced = outcome_case("failover-replica-stale");
        unfenced.config.fencing = super::super::sample::Fencing::Unobserved;
        for (input, refusal) in [
            (keyed, "retention-not-permitted"),
            (unfenced, "fencing-unknown"),
        ] {
            let (id, outcome) = (input.id, input.expected.outcome);

            let row = super::evaluate_case(input).unwrap();

            assert_eq!(
                (row.outcome.as_str(), row.refusal),
                (outcome, Some(refusal)),
                "{id}"
            );
            assert!(!row.passed, "{id}");
        }
        for input in [
            super::super::controls::backup_missing_key(),
            outcome_case("failover-replica-stale"),
        ] {
            let id = input.id;
            assert!(super::evaluate_case(input).unwrap().passed, "{id}");
        }
    }

    // Each stale-replica drill reaches the one gate it names. The stale-lag replica is at the
    // active epoch, so it is refused for its lag alone: under a bound that admits that lag it
    // serves. The behind-epoch replica is within the lag bound, so a read from it is refused and
    // a failover to it stopped for its epoch alone: once that epoch is the active one the read is
    // served and the failover transitions.
    #[test]
    fn stale_replica_drills_reach_the_gate_they_name() {
        let row = super::evaluate_case(outcome_case("replica-stale-lag")).unwrap();
        assert_eq!(row.refusal, Some("lag-exceeds-policy"));
        assert!(row.passed);
        let mut admitted = outcome_case("replica-stale-lag");
        let super::Drive::Replica(request) = &mut admitted.drive else {
            panic!("replica-stale-lag must drive a replica read");
        };
        request.policy.max_lag_epochs = 10;
        let row = super::evaluate_case(admitted).unwrap();
        assert_eq!(
            (row.outcome.as_str(), row.refusal),
            ("replica-served:serve", None)
        );

        let row = super::evaluate_case(outcome_case("replica-behind-epoch")).unwrap();
        assert_eq!(row.refusal, Some("not-at-active-epoch"));
        assert!(row.passed);
        let mut current = outcome_case("replica-behind-epoch");
        let super::Drive::Replica(request) = &mut current.drive else {
            panic!("replica-behind-epoch must drive a replica read");
        };
        request.active_epoch =
            neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
                super::super::sample::identity(0x33),
            );
        let row = super::evaluate_case(current).unwrap();
        assert_eq!(
            (row.outcome.as_str(), row.refusal),
            ("replica-served:serve", None)
        );

        let row = super::evaluate_case(outcome_case("failover-replica-stale")).unwrap();
        assert_eq!(row.refusal, Some("replica-not-admitted"));
        assert!(row.passed);
        let mut current = outcome_case("failover-replica-stale");
        let super::Drive::Failover(request) = &mut current.drive else {
            panic!("failover-replica-stale must drive a failover");
        };
        request.active_epoch =
            neural_stream_memory_ir_store_core::store::EpochIdentity::from_content(
                super::super::sample::identity(0x33),
            );
        let row = super::evaluate_case(current).unwrap();
        assert_eq!(
            (row.outcome.as_str(), row.refusal),
            ("failed-over:transition", None)
        );
    }

    // Every campaign drill passes, and every receipt one records names the fault its drill
    // injects, so the receipt hash its row publishes binds that fault; a drill whose fault is
    // "none" records none.
    #[test]
    fn campaign_receipts_record_their_drill_fault() {
        let inputs = super::super::controls::cases()
            .unwrap()
            .into_iter()
            .chain(super::super::outcomes::cases().unwrap());
        let mut receipted = 0;
        for input in inputs {
            let (id, fault) = (input.id, input.fault);

            let (row, receipt) = super::run_case(input);

            assert!(row.passed, "{id}");
            let Some(receipt) = receipt else {
                continue;
            };
            receipted += 1;
            let expected = if fault == "none" { None } else { Some(fault) };
            assert_eq!(receipt.fault, expected, "{id}");
        }
        assert_eq!(receipted, 36);
    }

    // A replay receipt retains its status, decision, selected writer, and fault label.
    #[test]
    fn failover_replay_receipt_preserves_decision_bindings() {
        let mut request = super::super::sample::requests::failover_request(
            Some(super::super::sample::authority_transition()),
            0xe1,
        );
        let replay_writer = neural_stream_memory_ir_core::recovery::WriterIdentity::from_content(
            super::super::sample::identity(0x83),
        );
        request.prior = Some(neural_stream_memory_ir_core::recovery::PriorTransition {
            idempotency_identity:
                neural_stream_memory_ir_store_core::store::IdempotencyIdentity::from_content(
                    request.retry.idempotency_identity,
                ),
            request_identity: request.retry.request_identity,
            active_writer: replay_writer,
        });
        request.fault = Some("failover-replay-probe");
        let mut host = Harness::new(Config::passed());

        let receipt = receipt(
            crate::recovery::execute_failover(&mut host, request)
                .expect("an identical prior transition must replay"),
        );

        assert_eq!(receipt.status, Status::FailedOver);
        assert_eq!(receipt.decision, "replay");
        assert_eq!(
            receipt.active_writer_blake3.as_deref(),
            Some(identity_hex(0x83).as_str())
        );
        assert_eq!(receipt.fault, Some("failover-replay-probe"));
    }

    // An observed unfenced writer records the exact stop decision and refusal.
    #[test]
    fn failover_unfenced_writer_records_stop_receipt() {
        let request = super::super::sample::requests::failover_request(
            Some(super::super::sample::authority_transition()),
            0xe2,
        );
        let mut host = Harness::new(Config {
            fencing: super::super::sample::Fencing::StillWriting,
            ..Config::passed()
        });

        let receipt = receipt(
            crate::recovery::execute_failover(&mut host, request)
                .expect("a still-writing prior writer must stop failover"),
        );

        assert_eq!(receipt.status, Status::FailoverStopped);
        assert_eq!(receipt.decision, "stop");
        assert_eq!(receipt.refusal, Some("fencing-failed"));
    }

    // A missing fencing observation remains an unknown-fencing stop, not an adapter mismatch.
    #[test]
    fn failover_unobserved_fencing_records_unknown_stop() {
        let request = super::super::sample::requests::failover_request(
            Some(super::super::sample::authority_transition()),
            0xe3,
        );
        let mut host = Harness::new(Config {
            fencing: super::super::sample::Fencing::Unobserved,
            ..Config::passed()
        });

        let receipt = receipt(
            crate::recovery::execute_failover(&mut host, request)
                .expect("an unobserved fence must stop failover"),
        );

        assert_eq!(receipt.status, Status::FailoverStopped);
        assert_eq!(receipt.decision, "stop");
        assert_eq!(receipt.refusal, Some("fencing-unknown"));
    }

    // A confirmed transition records its exact status, decision, observation, writer, and epoch.
    #[test]
    fn failover_confirmed_transition_records_observed_receipt() {
        let request = super::super::sample::requests::failover_request(
            Some(super::super::sample::authority_transition()),
            0xe4,
        );
        let mut host = Harness::new(Config::passed());

        let receipt = receipt(
            crate::recovery::execute_failover(&mut host, request)
                .expect("a fully confirmed transition must be recorded"),
        );

        assert_eq!(receipt.status, Status::FailedOver);
        assert_eq!(receipt.decision, "transition");
        assert!(receipt.is_observed);
        assert_eq!(
            receipt.active_writer_blake3.as_deref(),
            Some(identity_hex(0x61).as_str())
        );
        assert_eq!(
            receipt.epoch_blake3.as_deref(),
            Some(identity_hex(0x31).as_str())
        );
    }

    // A transition flag that is false must stop even when writer and epoch match.
    #[test]
    fn failover_unconfirmed_transition_flag_stops() {
        let request = super::super::sample::requests::failover_request(
            Some(super::super::sample::authority_transition()),
            0xe5,
        );
        let mut host = TransitionHarness::new(TransitionObservation::NotTransitioned);

        let receipt = receipt(
            crate::recovery::execute_failover(&mut host, request)
                .expect("a false transition observation must stop failover"),
        );

        assert_eq!(receipt.status, Status::FailoverStopped);
        assert_eq!(receipt.decision, "stop");
        assert_eq!(receipt.refusal, Some("transition-unobserved"));
        assert_eq!(receipt.active_writer_blake3, None);
        assert_eq!(receipt.epoch_blake3, None);
    }

    // A transition observed for another writer must stop even when its epoch matches.
    #[test]
    fn failover_mismatched_transition_writer_stops() {
        let request = super::super::sample::requests::failover_request(
            Some(super::super::sample::authority_transition()),
            0xe6,
        );
        let mut host = TransitionHarness::new(TransitionObservation::MismatchedWriter);

        let receipt = receipt(
            crate::recovery::execute_failover(&mut host, request)
                .expect("a different active writer must stop failover"),
        );

        assert_eq!(receipt.status, Status::FailoverStopped);
        assert_eq!(receipt.decision, "stop");
        assert_eq!(receipt.refusal, Some("transition-unobserved"));
        assert_eq!(receipt.active_writer_blake3, None);
        assert_eq!(receipt.epoch_blake3, None);
    }

    // A transition observed at another epoch must stop even when writer and transition flag match.
    #[test]
    fn failover_mismatched_transition_epoch_stops() {
        let request = super::super::sample::requests::failover_request(
            Some(super::super::sample::authority_transition()),
            0xe7,
        );
        let mut host = TransitionHarness::new(TransitionObservation::MismatchedEpoch);

        let receipt = receipt(
            crate::recovery::execute_failover(&mut host, request)
                .expect("a different transition epoch must stop failover"),
        );

        assert_eq!(receipt.status, Status::FailoverStopped);
        assert_eq!(receipt.decision, "stop");
        assert_eq!(receipt.refusal, Some("transition-unobserved"));
        assert_eq!(receipt.active_writer_blake3, None);
        assert_eq!(receipt.epoch_blake3, None);
    }

    // A failed transition adapter records a stopped outcome instead of claiming promotion.
    #[test]
    fn failover_transition_adapter_failure_records_stop() {
        let request = super::super::sample::requests::failover_request(
            Some(super::super::sample::authority_transition()),
            0xe8,
        );
        let mut host = Harness::new(Config {
            transition: super::super::sample::Transition::Failed,
            ..Config::passed()
        });

        let receipt = receipt(
            crate::recovery::execute_failover(&mut host, request)
                .expect("an unobserved transition must be recorded as stopped"),
        );

        assert_eq!(host.transition_calls(), 1);
        assert_eq!(
            receipt.failover_blake3.as_deref(),
            Some(identity_hex(0xe8).as_str())
        );
        assert_eq!(
            receipt.fenced_writer_blake3.as_deref(),
            Some(identity_hex(0x63).as_str())
        );
        assert_eq!(receipt.status, Status::FailoverStopped);
        assert_eq!(receipt.decision, "stop");
        assert_eq!(receipt.refusal, Some("transition-unobserved"));
        assert_eq!(receipt.active_writer_blake3, None);
        assert_eq!(receipt.epoch_blake3, None);
    }

    /// The authority decision byte and window a receipt must bind, or none.
    type BoundAuthority = Option<(u8, i64, i64)>;

    /// Return the authority identity and window one receipt binds.
    fn bound_authority(receipt: &Receipt) -> (Option<String>, Option<i64>, Option<i64>) {
        (
            receipt.authority_blake3.clone(),
            receipt.authority_observed_at,
            receipt.authority_valid_until,
        )
    }

    /// Return the authority identity and window a receipt must bind.
    fn expected_authority(authority: BoundAuthority) -> (Option<String>, Option<i64>, Option<i64>) {
        authority.map_or((None, None, None), |(byte, observed_at, valid_until)| {
            (
                Some(identity_hex(byte)),
                Some(observed_at),
                Some(valid_until),
            )
        })
    }

    // A failover receipt names the authority the request supplied and its window when the
    // failover transitions or stops on that authority. The core replays a prior transition
    // before any authority gate, so a replay names no authority, whether the request's is
    // current or expired, and a failover without authority names none either.
    #[test]
    fn failover_receipts_bind_the_supplied_authority_and_window() {
        let transition = super::super::sample::requests::failover_request(
            Some(super::super::sample::authority_transition()),
            0xe9,
        );
        let stale = super::super::sample::requests::failover_request(
            Some(super::super::sample::expired_authority()),
            0xea,
        );
        let replay = |authority, retry_byte| {
            let mut request =
                super::super::sample::requests::failover_request(Some(authority), retry_byte);
            request.prior = Some(neural_stream_memory_ir_core::recovery::PriorTransition {
                idempotency_identity:
                    neural_stream_memory_ir_store_core::store::IdempotencyIdentity::from_content(
                        request.retry.idempotency_identity,
                    ),
                request_identity: request.retry.request_identity,
                active_writer: neural_stream_memory_ir_core::recovery::WriterIdentity::from_content(
                    super::super::sample::identity(0x61),
                ),
            });
            request
        };
        let unauthorized = super::super::sample::requests::failover_request(None, 0xec);
        let cases: [(_, _, BoundAuthority); 5] = [
            (transition, "transition", Some((0x51, 2_000, 9_000))),
            (stale, "stop", Some((0x52, 100, 200))),
            (
                replay(super::super::sample::authority_transition(), 0xeb),
                "replay",
                None,
            ),
            (
                replay(super::super::sample::expired_authority(), 0xed),
                "replay",
                None,
            ),
            (unauthorized, "stop", None),
        ];
        for (request, decision, authority) in cases {
            let mut host = Harness::new(Config::passed());

            let receipt = receipt(
                crate::recovery::execute_failover(&mut host, request)
                    .expect("each failover must record a receipt"),
            );

            assert_eq!(receipt.decision, decision);
            assert_eq!(
                bound_authority(&receipt),
                expected_authority(authority),
                "{decision} {authority:?}"
            );
        }
    }

    // Every restore receipt names the authority the request supplied and its window, whether
    // the restore is published, refused on that authority, or refused after an interrupted
    // staging; a restore without authority names none.
    #[test]
    fn restore_receipts_bind_the_supplied_authority_and_window() {
        let current = || {
            super::super::sample::requests::restore_request(
                Some(super::super::sample::authority_publish()),
                Some(super::super::sample::now()),
                Some(super::super::sample::window()),
            )
        };
        let expired = super::super::sample::requests::restore_request(
            Some(super::super::sample::expired_authority()),
            Some(super::super::sample::now()),
            Some(super::super::sample::window()),
        );
        let interrupted = Config {
            staging: super::super::sample::Staging::Interrupted,
            ..Config::passed()
        };
        let unauthorized = super::super::sample::requests::restore_request(None, None, None);
        let cases: [(_, _, _, BoundAuthority); 4] = [
            (
                current(),
                Config::passed(),
                Status::RestorePublished,
                Some((0x51, 2_000, 9_000)),
            ),
            (
                expired,
                Config::passed(),
                Status::Refused,
                Some((0x52, 100, 200)),
            ),
            (
                current(),
                interrupted,
                Status::Refused,
                Some((0x51, 2_000, 9_000)),
            ),
            (unauthorized, Config::passed(), Status::Staged, None),
        ];
        for (request, config, status, authority) in cases {
            let mut host = Harness::new(config);

            let receipt = receipt(
                crate::recovery::execute_restore(&mut host, request)
                    .expect("each restore must record a receipt"),
            );

            assert_eq!(receipt.status, status);
            assert_eq!(
                bound_authority(&receipt),
                expected_authority(authority),
                "{status:?} {authority:?}"
            );
        }
    }

    // An interrupted stage records the request bindings and its refusal in the receipt.
    #[test]
    fn restore_interruption_records_receipt_bindings() {
        let mut request = super::super::sample::requests::restore_request(
            Some(super::super::sample::authority_publish()),
            Some(super::super::sample::now()),
            Some(super::super::sample::window()),
        );
        request.fault = Some("restore-interruption-probe");
        let mut host = Harness::new(Config {
            staging: super::super::sample::Staging::Interrupted,
            ..Config::passed()
        });

        let receipt = receipt(
            crate::recovery::execute_restore(&mut host, request)
                .expect("interrupted staging must produce a refusal receipt"),
        );

        assert_eq!(receipt.decision, "refuse");
        assert_eq!(receipt.refusal, Some("staging-interrupted"));
        assert_eq!(
            receipt.restore_blake3.as_deref(),
            Some(identity_hex(0x81).as_str())
        );
        assert_eq!(
            receipt.epoch_blake3.as_deref(),
            Some(identity_hex(0x31).as_str())
        );
        assert_eq!(receipt.fault, Some("restore-interruption-probe"));
    }

    // An invalid measurement in an interrupted-stage receipt must propagate its exact domain error.
    #[test]
    fn restore_interruption_propagates_binding_measurement_error() {
        let mut request = super::super::sample::requests::restore_request(
            Some(super::super::sample::authority_publish()),
            Some(super::super::sample::now()),
            Some(super::super::sample::window()),
        );
        request.observation.point.restored_to.sequence =
            request.observation.point.lost_from.sequence + 1;
        let mut host = Harness::new(Config {
            staging: super::super::sample::Staging::Interrupted,
            ..Config::passed()
        });

        let result = crate::recovery::execute_restore(&mut host, request);

        assert!(matches!(
            result,
            Err(crate::recovery::Failure::Domain(
                neural_stream_memory_ir_core::recovery::Error::InvalidPointObservation
            ))
        ));
    }

    // A core refusal retains its exact decision label and refusal reason.
    #[test]
    fn restore_expired_authority_records_refusal() {
        let request = super::super::sample::requests::restore_request(
            Some(super::super::sample::expired_authority()),
            Some(super::super::sample::now()),
            Some(super::super::sample::window()),
        );
        let mut host = Harness::new(Config::passed());

        let receipt = receipt(
            crate::recovery::execute_restore(&mut host, request)
                .expect("expired authority must yield a refusal receipt"),
        );

        assert_eq!(receipt.decision, "refuse");
        assert_eq!(receipt.refusal, Some("authority-expired"));
    }

    // A refused request still propagates an error while binding its measured receipt facts.
    #[test]
    fn restore_refusal_propagates_binding_measurement_error() {
        let mut request = super::super::sample::requests::restore_request(
            Some(super::super::sample::expired_authority()),
            Some(super::super::sample::now()),
            Some(super::super::sample::window()),
        );
        request.observation.point.restored_to.sequence =
            request.observation.point.lost_from.sequence + 1;
        let mut host = Harness::new(Config::passed());

        let result = crate::recovery::execute_restore(&mut host, request);

        assert!(matches!(
            result,
            Err(crate::recovery::Failure::Domain(
                neural_stream_memory_ir_core::recovery::Error::InvalidPointObservation
            ))
        ));
    }

    // A valid restore without publication authority is recorded as isolated staging with one
    // observed effect, named by the restore adapter that staged it.
    #[test]
    fn restore_without_authority_records_staged_effect() {
        let request = super::super::sample::requests::restore_request(None, None, None);
        let mut host = Harness::new(Config::passed());

        let receipt = receipt(
            crate::recovery::execute_restore(&mut host, request)
                .expect("a valid isolated restore may be staged without publication"),
        );

        assert_eq!(receipt.status, Status::Staged);
        assert_eq!(receipt.decision, "stage");
        assert_eq!(
            receipt.effects,
            vec![crate::recovery::Effect {
                class: "restore",
                subject: format!("restore:{}", identity_hex(0x81)),
                action: "stage",
                adapter_identity: Some("fixture.restore".to_string()),
                outcome: "staged",
                is_observed: true,
            }]
        );
    }

    // A published restore binds its observed epoch and phase and claims publication only when durable.
    #[test]
    fn restore_publication_records_observed_epoch_and_phase() {
        let request = super::super::sample::requests::restore_request(
            Some(super::super::sample::authority_publish()),
            Some(super::super::sample::now()),
            Some(super::super::sample::window()),
        );
        let mut host = Harness::new(Config::passed());

        let receipt = receipt(
            crate::recovery::execute_restore(&mut host, request)
                .expect("a current bound publication must be recorded"),
        );

        assert_eq!(receipt.status, Status::RestorePublished);
        assert_eq!(receipt.decision, "publish");
        assert!(receipt.is_observed);
        assert_eq!(
            receipt.publication_epoch_blake3.as_deref(),
            Some(identity_hex(0x31).as_str())
        );
        assert_eq!(receipt.publication_phase, Some("published"));
        assert_eq!(
            receipt
                .effects
                .iter()
                .map(|effect| (effect.action, effect.adapter_identity.as_deref()))
                .collect::<Vec<_>>(),
            [("stage", Some("fixture.restore"))]
        );
    }
}
