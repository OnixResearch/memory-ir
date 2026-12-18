#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Reply<'a> {
    pub(super) schema: &'a str,
    pub(super) kind: &'a str,
    pub(super) observation: Option<super::WireObservation<'a>>,
    pub(super) attempt_started_wall_unix_ns: Option<u64>,
    pub(super) attempt_failed_wall_unix_ns: Option<u64>,
    pub(super) failure_phase: Option<FailurePhase>,
    pub(super) failure_category: Option<FailureCategory>,
    pub(super) http_status: Option<u16>,
    pub(super) os_errno: Option<u16>,
    pub(super) elapsed_monotonic_ns: Option<u64>,
    pub(super) elapsed_capped: Option<bool>,
}

impl Reply<'_> {
    pub(super) const fn has_failure_fields(&self) -> bool {
        if self.failure_phase.is_some() || self.failure_category.is_some() {
            return true;
        }
        if self.http_status.is_some() || self.os_errno.is_some() {
            return true;
        }
        self.elapsed_monotonic_ns.is_some() || self.elapsed_capped.is_some()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum FailurePhase {
    RequestValidation,
    Preflight,
    Connect,
    OwnerBeforeSend,
    SendRequest,
    ReceiveHeaders,
    ReceiveBody,
    ParseResponse,
    ValidateResponse,
    OwnerAfterResponse,
    PublishReply,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum FailureCategory {
    InvalidRequest,
    PreflightRejected,
    ConnectionRefused,
    Timeout,
    ConnectionClosed,
    TransportError,
    HttpStatus,
    OversizedResponse,
    MalformedJson,
    MissingUsage,
    TruncatedOutput,
    InvalidResponse,
    InternalError,
}

// `deserialize_with` makes these nullable fields required: Serde calls the
// deserializer for an explicit null but rejects an absent field.
pub(super) fn required_nullable<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    <Option<T> as serde::Deserialize>::deserialize(deserializer)
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct FailureEnvelope<'a> {
    schema: &'a str,
    kind: &'a str,
    #[serde(deserialize_with = "required_nullable")]
    attempt_started_wall_unix_ns: Option<u64>,
    attempt_failed_wall_unix_ns: u64,
    failure_phase: FailurePhase,
    failure_category: FailureCategory,
    #[serde(deserialize_with = "required_nullable")]
    http_status: Option<u16>,
    #[serde(deserialize_with = "required_nullable")]
    os_errno: Option<u16>,
    elapsed_monotonic_ns: u64,
    #[serde(rename = "elapsed_capped")]
    is_elapsed_capped: bool,
}

pub(super) fn validate_failure(line: &[u8]) -> Result<(), super::Error> {
    if line.len() > 512 {
        return Err(super::Error::Binding);
    }
    let reply: FailureEnvelope<'_> =
        serde_json::from_slice(line).map_err(|_| super::Error::Binding)?;
    if reply.schema != super::PROTOCOL || reply.kind != "error" {
        return Err(super::Error::Binding);
    }
    validate_failure_measurements(&reply)?;
    validate_failure_phase(&reply)
}

fn validate_failure_measurements(reply: &FailureEnvelope<'_>) -> Result<(), super::Error> {
    let failed = reply.attempt_failed_wall_unix_ns;
    let elapsed = reply.elapsed_monotonic_ns;
    if failed == 0 {
        return Err(super::Error::Binding);
    }
    if reply
        .attempt_started_wall_unix_ns
        .is_some_and(|started| started > failed)
    {
        return Err(super::Error::Binding);
    }
    if elapsed > 120_000_000_000 {
        return Err(super::Error::Binding);
    }
    if reply.is_elapsed_capped && elapsed != 120_000_000_000 {
        return Err(super::Error::Binding);
    }
    if reply
        .http_status
        .is_some_and(|status| !(100..=599).contains(&status))
    {
        return Err(super::Error::Binding);
    }
    if reply
        .os_errno
        .is_some_and(|errno| !(1..=4095).contains(&errno))
    {
        return Err(super::Error::Binding);
    }
    Ok(())
}

fn validate_failure_phase(reply: &FailureEnvelope<'_>) -> Result<(), super::Error> {
    let phase = reply.failure_phase;
    let category = reply.failure_category;
    let is_before_send = matches!(
        phase,
        FailurePhase::RequestValidation
            | FailurePhase::Preflight
            | FailurePhase::Connect
            | FailurePhase::OwnerBeforeSend
    );
    if is_before_send != reply.attempt_started_wall_unix_ns.is_none() {
        return Err(super::Error::Binding);
    }
    if reply.http_status.is_some()
        && matches!(
            phase,
            FailurePhase::RequestValidation
                | FailurePhase::Preflight
                | FailurePhase::Connect
                | FailurePhase::OwnerBeforeSend
                | FailurePhase::SendRequest
        )
    {
        return Err(super::Error::Binding);
    }
    if reply.os_errno.is_some()
        && !matches!(
            category,
            FailureCategory::ConnectionRefused
                | FailureCategory::Timeout
                | FailureCategory::ConnectionClosed
                | FailureCategory::TransportError
        )
    {
        return Err(super::Error::Binding);
    }
    if !category_matches_phase(reply, phase, category)
        || (category != FailureCategory::HttpStatus
            && reply.http_status.is_some_and(|status| status != 200))
    {
        return Err(super::Error::Binding);
    }
    Ok(())
}

fn category_matches_phase(
    reply: &FailureEnvelope<'_>,
    phase: FailurePhase,
    category: FailureCategory,
) -> bool {
    if category == FailureCategory::ConnectionRefused {
        return phase == FailurePhase::Connect;
    }
    if category == FailureCategory::InvalidRequest {
        return phase == FailurePhase::RequestValidation;
    }
    if category == FailureCategory::OversizedResponse {
        return phase == FailurePhase::ReceiveBody;
    }
    if category == FailureCategory::MalformedJson {
        return phase == FailurePhase::ParseResponse;
    }
    category_matches_restricted_phase(reply, phase, category)
}

fn category_matches_restricted_phase(
    reply: &FailureEnvelope<'_>,
    phase: FailurePhase,
    category: FailureCategory,
) -> bool {
    if matches!(
        category,
        FailureCategory::MissingUsage | FailureCategory::TruncatedOutput
    ) {
        return phase == FailurePhase::ValidateResponse;
    }
    if category == FailureCategory::PreflightRejected {
        return is_owner_preflight_phase(phase);
    }
    category_matches_remaining_phase(reply, phase, category)
}

fn is_owner_preflight_phase(phase: FailurePhase) -> bool {
    matches!(
        phase,
        FailurePhase::Preflight | FailurePhase::OwnerBeforeSend | FailurePhase::OwnerAfterResponse
    )
}

fn category_matches_remaining_phase(
    reply: &FailureEnvelope<'_>,
    phase: FailurePhase,
    category: FailureCategory,
) -> bool {
    if category == FailureCategory::HttpStatus {
        return phase == FailurePhase::ReceiveHeaders
            && reply.http_status.is_some_and(|status| status != 200);
    }
    if category == FailureCategory::InvalidResponse {
        return matches!(
            phase,
            FailurePhase::ValidateResponse | FailurePhase::PublishReply
        );
    }
    is_phase_agnostic_error(category)
}

fn is_phase_agnostic_error(category: FailureCategory) -> bool {
    matches!(
        category,
        FailureCategory::Timeout
            | FailureCategory::ConnectionClosed
            | FailureCategory::TransportError
            | FailureCategory::InternalError
    )
}
