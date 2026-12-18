#[derive(PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename = "successor-artifact")]
struct Envelope {
    fields: Vec<(String, String)>,
}

pub(super) fn descriptor(
    fields: Vec<(String, String)>,
) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, super::Error> {
    Ok(hash(&pack(&Envelope { fields }, "successor-artifact")?))
}

pub(super) fn hash(bytes: &[u8]) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
        *blake3::hash(bytes).as_bytes(),
    )
}

pub(super) fn hex(identity: neural_stream_memory_ir_contracts_core::ContentIdentity) -> String {
    blake3::Hash::from_bytes(identity.digest_bytes())
        .to_hex()
        .to_string()
}

pub(super) fn named(name: &str) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    hash(name.as_bytes())
}

pub(super) fn pack<T: serde::Serialize + serde::de::DeserializeOwned + PartialEq>(
    value: &T,
    label: &'static str,
) -> Result<Vec<u8>, super::Error> {
    let schema = kamacite_core::PreservesSchema {
        schema_version: "neural-stream.successor.v1",
        root_label: label,
    };
    let limits = limits();
    let encoded = kamacite_core::encode_typed_preserves(value, schema, limits)
        .map_err(|_| super::Error::Binding)?;
    let checked = kamacite_core::verify_typed_preserves(
        &encoded.packed_bytes,
        kamacite_core::PreservesSyntax::Packed,
        value,
        schema,
        limits,
    )
    .map_err(|_| super::Error::Binding)?;
    if checked.packed_bytes != encoded.packed_bytes {
        return Err(super::Error::Binding);
    }
    debug_assert!(!encoded.packed_bytes.is_empty());
    debug_assert!(encoded.packed_bytes.len() <= limits.max_input_bytes);
    Ok(encoded.packed_bytes)
}

/// Canonical complete campaign bytes from the pinned Kamacite adapter.
pub fn canonical(campaign: &super::Campaign) -> Result<Vec<u8>, super::Error> {
    pack(campaign, "successor-campaign")
}

/// Reject corrupt, trailing, or noncanonical campaign bytes.
pub fn check_canonical(campaign: &super::Campaign, bytes: &[u8]) -> Result<(), super::Error> {
    if canonical(campaign)? != bytes {
        return Err(super::Error::Binding);
    }
    Ok(())
}

const fn limits() -> kamacite_core::PreservesLimits {
    kamacite_core::PreservesLimits {
        max_input_bytes: 4 << 20,
        max_output_bytes: 4 << 20,
        max_depth: 32,
        max_collection_items: 65536,
        max_atom_bytes: 1 << 20,
        max_values: 262144,
    }
}

pub(super) struct Store {
    pub entries: std::collections::BTreeMap<String, Vec<u8>>,
    pub snapshots:
        std::collections::BTreeMap<String, neural_stream_memory_ir_core::successor::study::Program>,
}

impl Store {
    pub fn new() -> Self {
        Self {
            entries: std::collections::BTreeMap::new(),
            snapshots: std::collections::BTreeMap::new(),
        }
    }
    pub fn insert(
        &mut self,
        fields: Vec<(String, String)>,
    ) -> Result<neural_stream_memory_ir_contracts_core::ContentIdentity, super::Error> {
        let bytes = pack(&Envelope { fields }, "successor-artifact")?;
        let identity = hash(&bytes);
        let key = hex(identity);
        if let Some(previous) = self.entries.get(&key) {
            if previous != &bytes {
                return Err(super::Error::Binding);
            }
        } else {
            self.entries.insert(key, bytes);
        }
        Ok(identity)
    }
}

pub(super) fn field(
    name: &str,
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> (String, String) {
    (name.to_string(), hex(identity))
}
