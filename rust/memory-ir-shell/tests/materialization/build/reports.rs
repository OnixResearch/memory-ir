#[test]
fn every_native_outcome_retains_its_status_and_receipt() -> super::native_fixture::TestResult {
    for outcome in [
        mantle_build_contract::BuildOutcome::Success,
        mantle_build_contract::BuildOutcome::Failed,
        mantle_build_contract::BuildOutcome::Cancelled,
        mantle_build_contract::BuildOutcome::TimedOut,
        mantle_build_contract::BuildOutcome::Unknown,
    ] {
        let mut case = super::native_fixture::case()?;
        case.observation.outcome = outcome;
        if outcome != mantle_build_contract::BuildOutcome::Success {
            case.observation.products.clear();
        }
        if outcome == mantle_build_contract::BuildOutcome::Unknown {
            case.observation.receipt_identity = None;
        }
        case.observation.identity = mantle_build_contract::observation_identity(&case.observation);
        let bytes = case.records()?;
        let mut host = case.host(&bytes)?;
        let value = case
            .inspect(&bytes, &mut host)
            .map_err(|error| format!("{error:?}"))?;
        assert_eq!(value.native_observation(), &case.observation);
        assert_eq!(value.native_observation().outcome, outcome);
        assert_eq!(
            value.inspection().observation().products.len(),
            case.observation.products.len()
        );
        assert_eq!(host.calls.len(), 1);
        let expected = match outcome {
            mantle_build_contract::BuildOutcome::Success => {
                neural_stream_memory_ir_core::materialization::build::Outcome::Success
            }
            mantle_build_contract::BuildOutcome::Failed => {
                neural_stream_memory_ir_core::materialization::build::Outcome::Failed
            }
            mantle_build_contract::BuildOutcome::Cancelled => {
                neural_stream_memory_ir_core::materialization::build::Outcome::Cancelled
            }
            mantle_build_contract::BuildOutcome::TimedOut => {
                neural_stream_memory_ir_core::materialization::build::Outcome::TimedOut
            }
            mantle_build_contract::BuildOutcome::Unknown => {
                neural_stream_memory_ir_core::materialization::build::Outcome::Unknown
            }
        };
        assert_eq!(value.inspection().observation().outcome, expected);
    }
    Ok(())
}

#[test]
fn cache_provenance_is_not_translated_into_fresh_training() -> super::native_fixture::TestResult {
    for kind in [
        mantle_build_contract::CacheKind::None,
        mantle_build_contract::CacheKind::Local,
        mantle_build_contract::CacheKind::Substitution,
    ] {
        let mut case = super::native_fixture::case()?;
        let source = case.request.effect_identity.clone();
        case.observation.cache = mantle_build_contract::CacheObservation {
            kind,
            source_identity: if kind == mantle_build_contract::CacheKind::None {
                None
            } else {
                Some(source.clone())
            },
        };
        case.observation.identity = mantle_build_contract::observation_identity(&case.observation);
        let bytes = case.records()?;
        let mut host = case.host(&bytes)?;
        let value = case
            .inspect(&bytes, &mut host)
            .map_err(|error| format!("{error:?}"))?;
        let expected = match kind {
            mantle_build_contract::CacheKind::None => {
                neural_stream_memory_ir_core::materialization::build::Cache::None
            }
            mantle_build_contract::CacheKind::Local => {
                neural_stream_memory_ir_core::materialization::build::Cache::Local(
                    super::native_fixture::identity(&source)?,
                )
            }
            mantle_build_contract::CacheKind::Substitution => {
                neural_stream_memory_ir_core::materialization::build::Cache::Substitution(
                    super::native_fixture::identity(&source)?,
                )
            }
        };
        assert_eq!(value.inspection().observation().cache, expected);
        assert_eq!(value.native_observation().cache, case.observation.cache);
        assert_eq!(host.calls.len(), 1);
    }
    Ok(())
}
