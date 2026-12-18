//! External typed-proposal and bounded task-fixture JSON shapes.

mod domain;

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Family {
    Evidence,
    Episode,
    CandidateClaim,
    VerifiedClaim,
    Conflict,
    Hypothesis,
    SymbolicRule,
    TypedSkill,
    TrainingRequest,
    TrainingSet,
    ParametricPatch,
    TaskImage,
    Activation,
}

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum ModelFamily {
    Gru,
    Recurrent,
    StateSpace,
    Rwkv,
    LanguageModel,
    Symbolic,
    Ensemble,
}

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Kind {
    Add,
    Update,
    Supersede,
    PreserveConflict,
    ProposeRule,
    ProposeSkill,
    RequestTraining,
    Noop,
    Abstain,
}

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Surface {
    Content,
    Relationships,
    Status,
    ValidTime,
    TrainingContract,
}

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Effect {
    CreateCandidate,
    ReplaceVersion,
    SupersedeTarget,
    PreserveConflict,
    RequestTraining,
}

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Role {
    Observation,
    Assertion,
    Execution,
    DerivedSummary,
    ModelNote,
}

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Reason {
    InsufficientSupport,
    CounterexampleConflict,
    TargetUnavailable,
    UncertaintyTooHigh,
}

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Selector {
    Exact,
    DeclaredNew,
    #[serde(other)]
    Unknown,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Target {
    pub selector: Selector,
    pub family: Family,
    pub identity: String,
    pub surface: Surface,
    pub expected: Effect,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Reference {
    pub identity: String,
    pub role: Role,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Evidence {
    pub support: Vec<Reference>,
    pub counterexamples: Vec<Reference>,
    pub contradictions: Vec<Reference>,
    pub uncertainty_ppm: u32,
}

// Read an operation key that must be present even when its value is null:
// serde reads a missing `Option` field as `None`, which would give one
// operation a second, keyless encoding that the upstream protocol never writes.
fn required<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    <Option<T> as serde::Deserialize>::deserialize(deserializer)
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Operation {
    pub kind: Kind,
    #[serde(deserialize_with = "required")]
    pub target: Option<Target>,
    pub evidence: Evidence,
    pub dependencies: Vec<String>,
    #[serde(deserialize_with = "required")]
    pub abstention: Option<Reason>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Proposal {
    pub schema: String,
    pub identity: String,
    pub model: String,
    pub family: ModelFamily,
    pub compiler: String,
    pub policy: String,
    pub parent_epoch: String,
    pub input_notes: Vec<String>,
    pub operations: Vec<Operation>,
}

#[derive(serde::Deserialize)]
pub(super) struct Artifact {
    pub id: String,
    pub family: Family,
    pub active: bool,
}

#[derive(serde::Deserialize)]
pub(super) struct EvidenceFact {
    pub id: String,
    pub role: Role,
    #[serde(default = "yes")]
    pub admitted: bool,
    #[serde(default)]
    pub retracted: bool,
    pub valid_until: Option<i64>,
}

const fn yes() -> bool {
    true
}

fn item_count<'de, D>(
    deserializer: D,
) -> Result<neural_stream_memory_ir_contracts_core::ItemCount, D::Error>
where
    D: serde::Deserializer<'de>,
{
    <u64 as serde::Deserialize>::deserialize(deserializer)
        .map(neural_stream_memory_ir_contracts_core::ItemCount::from_items)
}

#[derive(serde::Deserialize)]
pub(super) struct Authority {
    pub decision_id: String,
    pub can_propose: bool,
    pub allowed_families: Vec<Family>,
    pub observed_at: i64,
    pub valid_until: i64,
}

#[derive(serde::Deserialize)]
pub(super) struct Context {
    pub artifacts: Vec<Artifact>,
    pub evidence: Vec<EvidenceFact>,
    pub parent_epoch: String,
    pub compiler: String,
    pub policy: String,
    pub input_notes: Vec<String>,
    pub current_time: i64,
    pub authority: Authority,
    pub boundary_closed_at: i64,
    pub note_recorded_at: i64,
    #[serde(deserialize_with = "item_count")]
    pub input_limit: neural_stream_memory_ir_contracts_core::ItemCount,
    #[serde(deserialize_with = "item_count")]
    pub operation_limit: neural_stream_memory_ir_contracts_core::ItemCount,
}

/// One actually observed fixed-depth GPU generation, not a request to run a model.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Generation {
    pub repository: String,
    pub revision: String,
    pub files_blake3: String,
    pub code_blake3: String,
    pub runtime_blake3: String,
    pub runtime_record_sha256: String,
    pub model_id: String,
    pub prompt: String,
    pub prompt_sha256: String,
    pub depth: u8,
    pub executed_steps: u8,
    pub selected_step: u8,
    pub prompt_tokens: u32,
    pub output_tokens: u32,
    pub elapsed_us: u64,
    pub peak_memory_bytes: u64,
    pub forward_passes: u64,
    pub work_block_applications: u64,
}

/// An observed candidate. serde_json's own value keeps the last copy of a
/// repeated object key, so the copy that decided would depend on key order: a
/// candidate in which any object repeats a key keeps no value at all.
pub(super) enum Candidate {
    /// No object anywhere inside the candidate repeats a key.
    Unique(serde_json::Value),
    /// Some object inside the candidate repeats this key.
    Repeated(String),
}

impl Candidate {
    /// The candidate value, or the first key found repeated inside it.
    pub(super) fn unique(self) -> Result<serde_json::Value, String> {
        match self {
            Self::Unique(value) => Ok(value),
            Self::Repeated(key) => Err(key),
        }
    }
}

impl<'de> serde::Deserialize<'de> for Candidate {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_any(CandidateVisitor)
    }
}

/// Builds a candidate value, noting a key repeated by an object at any depth.
struct CandidateVisitor;

impl<'de> serde::de::Visitor<'de> for CandidateVisitor {
    type Value = Candidate;

    fn expecting(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_bool<E: serde::de::Error>(self, value: bool) -> Result<Candidate, E> {
        Ok(Candidate::Unique(serde_json::Value::Bool(value)))
    }

    fn visit_i64<E: serde::de::Error>(self, value: i64) -> Result<Candidate, E> {
        Ok(Candidate::Unique(serde_json::Value::from(value)))
    }

    fn visit_u64<E: serde::de::Error>(self, value: u64) -> Result<Candidate, E> {
        Ok(Candidate::Unique(serde_json::Value::from(value)))
    }

    fn visit_f64<E: serde::de::Error>(self, value: f64) -> Result<Candidate, E> {
        serde_json::Number::from_f64(value)
            .map(|number| Candidate::Unique(serde_json::Value::Number(number)))
            .ok_or_else(|| E::custom("non-finite number"))
    }

    fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Candidate, E> {
        Ok(Candidate::Unique(serde_json::Value::from(value)))
    }

    fn visit_string<E: serde::de::Error>(self, value: String) -> Result<Candidate, E> {
        Ok(Candidate::Unique(serde_json::Value::String(value)))
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<Candidate, E> {
        Ok(Candidate::Unique(serde_json::Value::Null))
    }

    fn visit_seq<A>(self, mut items: A) -> Result<Candidate, A::Error>
    where
        A: serde::de::SeqAccess<'de>,
    {
        let mut values = Vec::new();
        let mut repeated = None;
        while let Some(item) = items.next_element::<Candidate>()? {
            match item.unique() {
                Ok(value) => values.push(value),
                Err(key) => {
                    if repeated.is_none() {
                        repeated = Some(key);
                    }
                }
            }
        }
        Ok(match repeated {
            Some(key) => Candidate::Repeated(key),
            None => Candidate::Unique(serde_json::Value::Array(values)),
        })
    }

    fn visit_map<A>(self, mut entries: A) -> Result<Candidate, A::Error>
    where
        A: serde::de::MapAccess<'de>,
    {
        let mut object = serde_json::Map::new();
        let mut repeated = None;
        while let Some(key) = entries.next_key::<String>()? {
            let found = match entries.next_value::<Candidate>()?.unique() {
                Ok(_) if object.contains_key(&key) => Some(key),
                Ok(value) => {
                    object.insert(key, value);
                    None
                }
                Err(inner) => Some(inner),
            };
            if repeated.is_none() {
                repeated = found;
            }
        }
        Ok(match repeated {
            Some(key) => Candidate::Repeated(key),
            None => Candidate::Unique(serde_json::Value::Object(object)),
        })
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Request {
    pub schema: String,
    pub context: Context,
    pub candidate: Candidate,
    pub expected_family: ModelFamily,
    pub model_id: String,
    pub generation: Option<Generation>,
}

#[cfg(test)]
mod tests {
    // A candidate in which no object repeats a key reads exactly as serde_json
    // reads it, for every kind of JSON value; one key name used by different
    // objects is not a repeat.
    #[test]
    fn candidate_without_a_repeat_reads_as_json() {
        let text = r#"{"a":[1,-2,3.5,"s",true,false,null,{"b":{}},{"b":[]}],"c":{"d":[],"b":0},"e":18446744073709551615}"#;
        let expected = serde_json::from_str::<serde_json::Value>(text).ok();
        assert!(expected.is_some());
        let read = serde_json::from_str::<super::Candidate>(text)
            .ok()
            .and_then(|candidate| candidate.unique().ok());
        assert_eq!(read, expected);
    }

    // A key repeated by any object, at the top, nested in an object or in an
    // array element, keeps no value: the first repeated key is reported.
    #[test]
    fn candidate_repeating_a_key_at_any_depth_keeps_no_value() {
        for (text, key) in [
            (r#"{"a":1,"a":1}"#, "a"),
            (r#"{"a":1,"b":{"c":true,"c":false}}"#, "c"),
            (r#"[{"x":1},{"y":[],"y":{}}]"#, "y"),
            (r#"{"a":[{"b":null,"b":null}],"a":2}"#, "b"),
        ] {
            let read = serde_json::from_str::<super::Candidate>(text)
                .map(super::Candidate::unique)
                .ok();
            assert_eq!(read, Some(Err(key.to_owned())), "{text}");
        }
    }
}
