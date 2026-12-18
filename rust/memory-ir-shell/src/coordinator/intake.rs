/// Maximum accepted size of a published campaign report.
pub const MAX_REPORT_BYTES: u64 = 1024 * 1024;

/// Looped-model source and runtime decision consumed from a published report.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PublishedDecision {
    /// Published decision label.
    pub label: String,
    /// Typed decision.
    pub decision: neural_stream_memory_ir_core::looped::Decision,
    /// BLAKE3 identity of the exact report bytes.
    pub identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Report self-identity recorded by the publisher: 64 lowercase
    /// hexadecimal digits naming a present identity.
    pub report_blake3: String,
}

/// Whether a report object repeats a top-level key.
///
/// A JSON value keeps the last of repeated keys, so the keys of a document
/// already parsed whole as a JSON object are read again to find a repeat;
/// values are skipped, since that parse checked them.
struct KeyRepeat(bool);

impl<'de> serde::Deserialize<'de> for KeyRepeat {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_map(KeyRepeatVisitor)
    }
}

/// Records every top-level key of one report object.
struct KeyRepeatVisitor;

impl<'de> serde::de::Visitor<'de> for KeyRepeatVisitor {
    type Value = KeyRepeat;

    fn expecting(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str("a report object")
    }

    fn visit_map<A>(self, mut map: A) -> Result<KeyRepeat, A::Error>
    where
        A: serde::de::MapAccess<'de>,
    {
        let mut keys = std::collections::BTreeSet::new();
        let mut is_repeated = false;
        while let Some(key) = map.next_key::<String>()? {
            is_repeated |= !keys.insert(key);
            let _checked: serde::de::IgnoredAny = map.next_value()?;
        }
        Ok(KeyRepeat(is_repeated))
    }
}

/// Read and decode one committed looped-model campaign report.
///
/// The path is opened without blocking and must name a regular file: a FIFO,
/// device or directory is `report unreadable` rather than a wait for a writer.
/// At most `MAX_REPORT_BYTES` bytes are accepted.
pub fn read_published(path: &std::path::Path) -> Result<PublishedDecision, super::Error> {
    let mut bytes = Vec::new();
    let file = std::fs::File::from(
        rustix::fs::open(
            path,
            rustix::fs::OFlags::RDONLY | rustix::fs::OFlags::CLOEXEC | rustix::fs::OFlags::NONBLOCK,
            rustix::fs::Mode::empty(),
        )
        .map_err(|_error| super::Error::Decision("report missing"))?,
    );
    let metadata = file
        .metadata()
        .map_err(|_error| super::Error::Decision("report unreadable"))?;
    if !metadata.is_file() {
        return Err(super::Error::Decision("report unreadable"));
    }
    std::io::Read::read_to_end(
        &mut std::io::Read::take(file, MAX_REPORT_BYTES.saturating_add(1)),
        &mut bytes,
    )
    .map_err(|_error| super::Error::Decision("report unreadable"))?;
    let size_bytes = super::flow::count_u64(bytes.len())?;
    if size_bytes > MAX_REPORT_BYTES {
        return Err(super::Error::Decision("report too large"));
    }
    decode_report(&bytes)
}

/// Decode report bytes; only the published evaluation decision controls routing.
///
/// The report is one JSON object that repeats no top-level key, and its
/// `report_blake3` is 64 lowercase hexadecimal digits naming a present
/// identity.
pub fn decode_report(bytes: &[u8]) -> Result<PublishedDecision, super::Error> {
    let value: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|_error| super::Error::Decision("report not JSON"))?;
    if !value.is_object() {
        return Err(super::Error::Decision("published decision missing"));
    }
    let KeyRepeat(is_key_repeated) = serde_json::from_slice(bytes)
        .map_err(|_error| super::Error::Decision("report not JSON"))?;
    if is_key_repeated {
        return Err(super::Error::Decision("report key repeated"));
    }
    let published = value
        .pointer("/decision")
        .ok_or(super::Error::Decision("published decision missing"))?;
    let label = published
        .get("label")
        .and_then(serde_json::Value::as_str)
        .ok_or(super::Error::Decision("published decision label missing"))?;
    let verdict = published
        .get("verdict")
        .and_then(serde_json::Value::as_str)
        .ok_or(super::Error::Decision("decision verdict missing"))?;
    let report_blake3 = value
        .pointer("/report_blake3")
        .and_then(serde_json::Value::as_str)
        .ok_or(super::Error::Decision("report identity missing"))?;
    // The campaign copies this identity into its cohort row, so it must name
    // a present identity in the form hex writes.
    if super::parse_hex(report_blake3).is_none_or(|identity| identity.digest_bytes() == [0; 32]) {
        return Err(super::Error::Decision("report identity invalid"));
    }
    let decision = parse_decision(label).ok_or(super::Error::Decision("unknown decision"))?;
    if verdict != label && !(matches!(decision, Decision::Blocked(_)) && verdict == "blocked") {
        return Err(super::Error::Decision("decision verdict disagrees"));
    }
    if published
        .get("adapter_active")
        .and_then(serde_json::Value::as_bool)
        != Some(matches!(decision, Decision::Admitted))
    {
        return Err(super::Error::Decision("adapter activation disagrees"));
    }
    if !matches!(decision, Decision::Blocked(_))
        && published
            .get("evidence_complete")
            .and_then(serde_json::Value::as_bool)
            != Some(true)
    {
        return Err(super::Error::Decision("evaluation evidence incomplete"));
    }
    debug_assert_eq!(parse_decision(label), Some(decision));
    Ok(PublishedDecision {
        label: label.to_owned(),
        decision,
        identity: neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(
            *blake3::hash(bytes).as_bytes(),
        ),
        report_blake3: report_blake3.to_owned(),
    })
}

type Decision = neural_stream_memory_ir_core::looped::Decision;
type Reason = neural_stream_memory_ir_core::looped::BlockReason;

/// Every published decision label and its typed decision.
pub const DECISION_LABELS: [(&str, Decision); 5] = [
    ("admitted", Decision::Admitted),
    ("not-adopted", Decision::NotAdopted),
    (
        "blocked:source-not-admitted",
        Decision::Blocked(Reason::SourceNotAdmitted),
    ),
    (
        "blocked:runtime-unavailable",
        Decision::Blocked(Reason::RuntimeUnavailable),
    ),
    (
        "blocked:evaluation-incomplete",
        Decision::Blocked(Reason::EvaluationIncomplete),
    ),
];

/// Map a published decision label to the typed decision.
#[must_use]
pub fn parse_decision(label: &str) -> Option<Decision> {
    DECISION_LABELS
        .into_iter()
        .find(|(name, _)| *name == label)
        .map(|(_, decision)| decision)
}
