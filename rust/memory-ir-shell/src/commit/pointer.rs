const POINTER_SCHEMA: &str = "neural-stream.memory-repository-active-epoch.v1";
const POINTER_ROOT: &str = "MemoryRepositoryActiveEpoch";
const POINTER_LEAF: &str = "active-epoch.preserves";
const MAX_POINTER_BYTES: usize = 4_096;
const COLLISION_ATTEMPTS: usize = 4;
const FINAL_MODE: u32 = 0o640;
/// Reviewed one-file publication adapter identity.
pub const ADAPTER_ID: &str =
    "durable-file-publication@animus-4f08f89d652a6e6c83b2a41fd9d3c7651daf5d68";

#[derive(serde::Serialize)]
#[serde(rename = "MemoryRepositoryActiveEpoch")]
struct ActiveEpochWire {
    schema: &'static str,
    epoch_blake3: String,
}

/// One-file adapter backed by the reviewed Durable File Publication contract.
pub struct DurableFileAdapter<I, N> {
    io: I,
    names: N,
}

impl<I, N> DurableFileAdapter<I, N> {
    /// Compose injected capability-relative I/O and bounded stage names.
    #[must_use]
    pub const fn new(io: I, names: N) -> Self {
        Self { io, names }
    }

    /// Return the owned adapter parts.
    #[must_use]
    pub fn into_parts(self) -> (I, N) {
        (self.io, self.names)
    }
}

impl<I, N> super::ports::ActivePointerPort for DurableFileAdapter<I, N>
where
    I: durable_file_publication::shell::PublicationIo,
    N: durable_file_publication::shell::StageNameSource,
{
    fn publish_active(
        &mut self,
        request: neural_stream_memory_ir_store_core::store::PublicationRequest,
    ) -> Result<super::ports::PointerObservation, super::issue::ExecutionFailure> {
        publish_with(&mut self.io, &mut self.names, request)
    }
}

/// Publish one canonical active pointer through injected one-file mechanics.
/// A request naming the absent epoch or authority decision is refused before
/// any file effect.
pub fn publish_with(
    io: &mut impl durable_file_publication::shell::PublicationIo,
    names: &mut impl durable_file_publication::shell::StageNameSource,
    request: neural_stream_memory_ir_store_core::store::PublicationRequest,
) -> Result<super::ports::PointerObservation, super::issue::ExecutionFailure> {
    // The absent digest names no epoch and no authority decision: a pointer
    // to it, or one that no decision authorized, publishes nothing admitted.
    if request.epoch.content_identity().digest_bytes() == [0; 32]
        || request.authority_decision_identity.digest_bytes() == [0; 32]
    {
        return Err(super::issue::ExecutionFailure::DurablePublication);
    }
    let wire = ActiveEpochWire {
        schema: POINTER_SCHEMA,
        epoch_blake3: super::evidence::identity_hex(request.epoch.content_identity()),
    };
    let schema = kamacite_core::PreservesSchema {
        schema_version: POINTER_SCHEMA,
        root_label: POINTER_ROOT,
    };
    let encoded =
        kamacite_core::encode_typed_preserves(&wire, schema, crate::kamacite::codec::limits())
            .map_err(|_error| super::issue::ExecutionFailure::DurablePublication)?;
    debug_assert!(!encoded.packed_bytes.is_empty());
    debug_assert!(encoded.packed_bytes.len() <= MAX_POINTER_BYTES);
    let publication_request = durable_file_publication::core::PublicationRequest {
        destination_leaf: POINTER_LEAF.to_string(),
        payload_bytes: encoded.packed_bytes.len(),
        maximum_payload_bytes: MAX_POINTER_BYTES,
        collision_attempt_limit: COLLISION_ATTEMPTS,
        final_mode: FINAL_MODE,
        replacement: durable_file_publication::core::ReplacementMode::Replace,
        durability: durable_file_publication::core::DurabilityMode::DurabilityRequired,
    };
    let classification = durable_file_publication::shell::publish_one_file(
        io,
        names,
        &publication_request,
        &encoded.packed_bytes,
    )
    .map_err(|_error| super::issue::ExecutionFailure::DurablePublication)?;
    Ok(classify(request.epoch, classification.disposition))
}

pub(crate) fn classify(
    epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    disposition: durable_file_publication::core::PublicationDisposition,
) -> super::ports::PointerObservation {
    let is_durable = disposition
        == durable_file_publication::core::PublicationDisposition::CommittedAndParentSynchronized;
    let is_uncertain = matches!(
        disposition,
        durable_file_publication::core::PublicationDisposition::CommittedDurabilityUnknown
            | durable_file_publication::core::PublicationDisposition::CommittedVisibilityOnly
    );
    let phase = if is_durable {
        neural_stream_memory_ir_store_core::store::ObservedPhase::Published
    } else if is_uncertain {
        neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationUncertain
    } else {
        neural_stream_memory_ir_store_core::store::ObservedPhase::PublicationFailed
    };
    debug_assert!(!(is_durable && is_uncertain));
    debug_assert_eq!(
        phase == neural_stream_memory_ir_store_core::store::ObservedPhase::Published,
        is_durable
    );
    super::ports::PointerObservation {
        epoch,
        phase,
        adapter_identity: ADAPTER_ID.to_string(),
        durability_observed: is_durable,
    }
}
