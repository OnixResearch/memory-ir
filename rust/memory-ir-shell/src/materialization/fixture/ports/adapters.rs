//! Injected dataset, store, evaluator, and rebuild port implementations.

use super::super::super::ports::{DatasetPort, EvaluatorPort, RebuildPort, TensorStorePort};

/// Whether the supplied rebuild authority window is still open.
const fn is_window_open(request: &super::super::super::ports::RebuildRequest) -> bool {
    request.current_time < request.valid_until
}

impl DatasetPort for super::PilotHost {
    fn observe(
        &mut self,
    ) -> Result<super::super::super::ports::DatasetObservation, super::PortFailure> {
        self.dataset_reads = self.dataset_reads.saturating_add(1);
        let file = super::open_input(&self.artifacts.pilot)?;
        let bytes = super::read_bounded(file, super::PILOT_LIMIT_BYTES)
            .map_err(|_error| super::PortFailure::MissingCapability)?;
        let Ok(complete_bytes) = u64::try_from(bytes.len()) else {
            return Err(super::PortFailure::Unavailable);
        };
        if complete_bytes > super::PILOT_LIMIT_BYTES {
            return Err(super::PortFailure::Unavailable);
        }
        let text = std::str::from_utf8(&bytes).map_err(|_error| super::PortFailure::Unavailable)?;
        let rows = super::super::inputs::parse_pilot(text)
            .map_err(|_error| super::PortFailure::Unavailable)?;
        let identity = super::Identity::from_digest(*blake3::hash(&bytes).as_bytes());
        let observation = super::super::super::ports::DatasetObservation {
            identity,
            bytes: complete_bytes,
            training: rows.training.clone(),
            cohorts: rows
                .cohorts
                .iter()
                .map(
                    |(partition, cohort)| super::super::super::ports::CohortObservation {
                        partition: *partition,
                        rows: cohort.clone(),
                    },
                )
                .collect(),
        };
        debug_assert_eq!(observation.cohorts.len(), 3);
        self.observed = Some(rows);
        Ok(observation)
    }
}

impl TensorStorePort for super::PilotHost {
    fn serve(
        &mut self,
        role: super::ProductRole,
        expected_bytes: u64,
    ) -> Result<super::Served, super::PortFailure> {
        self.read_product(role, expected_bytes)
    }

    fn write(
        &mut self,
        role: super::ProductRole,
        text: &str,
    ) -> Result<super::Written, super::PortFailure> {
        self.write_product(role, text)
    }
}

impl EvaluatorPort for super::PilotHost {
    fn probability(
        &mut self,
        request: super::super::super::ports::EvaluationRequest<'_>,
    ) -> Result<f64, super::PortFailure> {
        self.evaluations = self.evaluations.saturating_add(1);
        let value = if request.arm == super::super::super::ports::ArmKind::Adapter {
            let logit = request.parameters.weight * request.scalar + request.parameters.bias;
            1.0 / (1.0 + (-logit).exp())
        } else if request.arm == super::super::super::ports::ArmKind::ExplicitMemory {
            let answer =
                neural_stream_memory_ir_core::materialization::evaluation::nearest_retained(
                    request.training,
                    request.scalar,
                )
                .map_err(|_error| super::PortFailure::Unavailable)?;
            neural_stream_memory_ir_core::materialization::evaluation::explicit_probability(answer)
        } else if request.arm == super::super::super::ports::ArmKind::NoMemory {
            0.5
        } else {
            return Err(super::PortFailure::MissingCapability);
        };
        // A not-a-number or out-of-range result is no probability.
        if !(0.0..=1.0).contains(&value) {
            return Err(super::PortFailure::Unavailable);
        }
        Ok(value)
    }
}

impl RebuildPort for super::PilotHost {
    fn rebuild(
        &mut self,
        request: super::super::super::ports::RebuildRequest,
    ) -> Result<super::super::super::ports::RebuildObservation, super::PortFailure> {
        if !is_window_open(&request)
            || super::super::is_unbound_digest(request.manifest)
            || super::super::is_unbound_digest(request.decision)
            || super::super::is_unbound_digest(request.sources)
        {
            return Err(super::PortFailure::AuthorityRevoked);
        }
        self.rebuilds = self.rebuilds.saturating_add(1);
        let derivative = super::Identity::from_digest(
            *blake3::hash(b"neural-stream.parametric.rebuilt-derivative.v1").as_bytes(),
        );
        assert_ne!(request.manifest.digest_bytes(), [0; 32]);
        debug_assert!(is_window_open(&request));
        Ok(super::super::super::ports::RebuildObservation {
            derivative: if derivative.eq(&request.manifest) {
                super::super::identity(0x91)
            } else {
                derivative
            },
            sources: request.sources,
            verified: false,
            promoted: false,
        })
    }
}
