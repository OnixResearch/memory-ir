//! Private pinned Ollama sidecar. This is synthetic-only and never contacts a
//! user-managed Ollama endpoint. Development imports into a fresh private
//! scratch store; later partitions reuse that same verified store without an
//! additional import. The child owns its loopback listener in either case.

mod codec;
pub(super) use codec::*;
mod diagnostics;
#[cfg(test)]
pub(crate) mod fixtures;
mod inference;
mod lifecycle;
mod validation;

use sha2::Digest;
use std::io::{BufRead, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;

use crate::summary_zoom::generation::ModelPort;

type Error = crate::summary_zoom::lineage::Error;
type ContentIdentity = neural_stream_memory_ir_contracts_core::ContentIdentity;
type Decoding = neural_stream_memory_ir_core::summary_zoom::generation::Decoding;
type Completion = neural_stream_memory_ir_core::summary_zoom::evaluation::ModelCompletion;
type InferenceResult = Result<Vec<u8>, Error>;
const MAX_BYTES: usize = neural_stream_memory_ir_core::summary_zoom::generation::MAX_BYTES;

const PROTOCOL: &str = "neural-stream.summary-zoom-owned-model.v3";
pub(super) const MODEL: &str = "summary-zoom-pinned:latest";
pub(super) const REVISION_HEX: &str =
    "ac2d97712095a558e31573f62f466a3f9d93990898b0ec79d7c974c1780d524a";
pub(super) const EXECUTABLE_HEX: &str =
    "a5a7a0f3a37d4ffa9d8cacad6a82d55a52756a32f514cd7d5b968a022a4e8efb";
pub(super) const MANIFEST_HEX: &str =
    "f51e08ea8bdd8dcc912aa34c2bd170e72986440a53b5e70b0875d19d64035bdc";
pub(super) const PYTHON_PATH: &str =
    "/nix/store/sgr5qv39ji4gddv37jw1iw069gqxa0x2-python3-3.12.14/bin/python3.12";
const PYTHON_SHA256: &str = "9754436689c668f33cbe4678d20d17aab10f43736899433a8029d2f8f7063d46";
const MAX_LINE: usize = MAX_BYTES.saturating_mul(2).saturating_add(2048);

/// Immutable model revision: SHA-256 of the frozen GGUF bytes, represented as
/// the shell's 32-byte content identity (not a mutable Ollama model tag).
pub const REVISION: ContentIdentity = ContentIdentity::from_digest([
    0xac, 0x2d, 0x97, 0x71, 0x20, 0x95, 0xa5, 0x58, 0xe3, 0x15, 0x73, 0xf6, 0x2f, 0x46, 0x6a, 0x3f,
    0x9d, 0x93, 0x99, 0x08, 0x98, 0xb0, 0xec, 0x79, 0xd7, 0xc9, 0x74, 0xc1, 0x78, 0x0d, 0x52, 0x4a,
]);

/// Loopback listener endpoint allocated by the private child; serialized as
/// a numeric port in the current v3 sidecar wire.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct ListenerPort(u16);

/// The only supported deterministic registered benchmark settings.
#[must_use]
pub const fn decoding(seed: u64, max_output_tokens: u32) -> Decoding {
    Decoding {
        max_output_tokens,
        temperature_ppm: 700_000,
        top_p_ppm: 800_000,
        top_k: 20,
        seed,
    }
}

/// One validated, observed response from the owned listener; not a publication
/// or policy receipt. Retained in call order for independent budget accounting.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Observation {
    /// Complete finished answer versus complete, counted, unusable length stop.
    pub completion: Completion,
    /// SHA-256 of the fully framed private HTTP JSON when output was stopped
    /// by length; its partial response text is not published in any receipt.
    pub http_body_sha256: Option<[u8; 32]>,
    /// Ollama's returned pinned model tag.
    pub model: &'static str,
    /// Immutable GGUF SHA-256 revision.
    pub revision: ContentIdentity,
    /// Digest of the verified Ollama executable.
    pub executable_sha256: [u8; 32],
    /// Digest of the imported model manifest.
    pub manifest_sha256: [u8; 32],
    /// PID of the sidecar-owned Ollama listener.
    pub listener_pid: u32,
    /// Ephemeral, non-default loopback listener port.
    pub listener_port: ListenerPort,
    /// SHA-256 of exact model-visible prompt bytes.
    pub prompt_sha256: [u8; 32],
    /// SHA-256 of exact UTF-8 response bytes.
    pub response_sha256: [u8; 32],
    /// Actual UTC wall time measured immediately before the HTTP model call.
    pub call_started_wall_unix_ns: u64,
    /// Actual UTC wall time observed when the model's HTTP response completed.
    pub call_completed_wall_unix_ns: u64,
    /// Ollama's observed prompt token count.
    pub prompt_tokens: u64,
    /// Ollama's observed generated token count.
    pub output_tokens: u64,
    /// Exactly the registered `num_predict` for this summary or answer call.
    pub requested_output_tokens: u32,
    /// Ollama's observed cached prompt token count.
    pub cached_prompt_tokens: u64,
    /// Ollama's observed total duration in nanoseconds.
    pub total_duration_ns: u64,
    /// Ollama's observed load duration in nanoseconds.
    pub load_duration_ns: u64,
    /// Ollama's observed prompt evaluation duration in nanoseconds.
    pub prompt_duration_ns: u64,
    /// Ollama's observed generation duration in nanoseconds.
    pub output_duration_ns: u64,
    /// One HTTP request and no retries for this observation.
    pub attempts: u32,
}

/// Exact synthetic model call bytes paired with the verified model observation.
/// The bytes remain available even if later repository admission is unavailable.
#[derive(Clone, Copy, Debug)]
pub struct ObservedCall<'a> {
    /// Exact prompt bytes sent to the private sidecar.
    pub input: &'a [u8],
    /// Exact returned model bytes before any shell admission.
    pub output: &'a [u8],
    /// Verified owner identity, SHA-256 digests, counts and timing.
    pub observation: &'a Observation,
}

/// An attempted call that did not yield a complete model observation. This is
/// an invalid arm, never a zero-token observation or publication receipt.
#[derive(Debug)]
pub struct FailedAttempt {
    /// Exact prompt bytes the bridge tried to send.
    pub input: Vec<u8>,
    /// Exact sidecar error line, if one was actually received and validated.
    /// Absent for transport failure or malformed/missing model receipt.
    pub sidecar_error_line: Option<Vec<u8>>,
}

/// Owns the Python sidecar and its stdio, never a shared or user Ollama server.
/// The Python executable, sidecar script and 0700 owned store must be supplied
/// explicitly as absolute paths. Only development uses an empty store; reuse
/// requires its already imported pinned contents. The child independently
/// checks the 20 GiB untouched reserve and absence of foreign builds, with
/// the extra 1 GiB import allowance required only for development.
pub struct Resident {
    child: std::process::Child,
    stdin: Option<std::process::ChildStdin>,
    stdout: Option<std::io::BufReader<std::process::ChildStdout>>,
    listener_pid: u32,
    listener_port: ListenerPort,
    observations: Vec<Observation>,
    call_bytes: Vec<(Vec<u8>, Vec<u8>)>,
    failed_attempt: Option<FailedAttempt>,
    sidecar_error_line: Option<Vec<u8>>,
    arm_stopped: bool,
    usable: bool,
    terminated_group: bool,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Ready<'a> {
    schema: &'a str,
    kind: &'a str,
    model: &'a str,
    revision_sha256: &'a str,
    executable_sha256: &'a str,
    manifest_sha256: &'a str,
    listener_pid: u32,
    listener_port: ListenerPort,
}

#[derive(serde::Serialize)]
struct InferRequest<'a> {
    schema: &'static str,
    op: &'static str,
    prompt_hex: &'a str,
    revision_sha256: &'static str,
    seed: u64,
    #[serde(rename = "limit")]
    limit_tokens: OutputTokenLimit,
    temperature_ppm: u32,
    top_p_ppm: u32,
    top_k: u32,
    max_bytes: u32,
}

#[derive(serde::Serialize)]
#[serde(transparent)]
struct OutputTokenLimit(u32);

const fn pinned_equal(actual: &str, expected: &[u8]) -> bool {
    let actual = actual.as_bytes();
    if actual.len() != expected.len() {
        return false;
    }
    let mut index_bytes = 0;
    while index_bytes < actual.len() {
        if actual[index_bytes] != expected[index_bytes] {
            return false;
        }
        index_bytes = index_bytes.saturating_add(1);
    }
    true
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct WireObservation<'a> {
    text_hex: &'a str,
    completion: WireCompletion,
    #[serde(deserialize_with = "diagnostics::required_nullable")]
    http_body_sha256: Option<&'a str>,
    prompt_tokens: u64,
    output_tokens: u64,
    cached_prompt_tokens: u64,
    total_duration_ns: u64,
    load_duration_ns: u64,
    prompt_duration_ns: u64,
    output_duration_ns: u64,
    model: &'a str,
    revision_sha256: &'a str,
    executable_sha256: &'a str,
    manifest_sha256: &'a str,
    listener_pid: u32,
    listener_port: ListenerPort,
    prompt_sha256: &'a str,
    response_sha256: &'a str,
    call_started_wall_unix_ns: u64,
    call_completed_wall_unix_ns: u64,
    attempts: u32,
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum WireCompletion {
    Stop,
    Length,
}

impl ModelPort for Resident {
    fn infer(
        &mut self,
        input: &[u8],
        revision: ContentIdentity,
        decoding: Decoding,
        max_bytes: u32,
    ) -> InferenceResult {
        if !self.usable || self.arm_stopped {
            return Err(Error::Binding);
        }
        if !validation::valid_inference(input, revision, decoding, max_bytes) {
            return Err(Error::Binding);
        }
        // `generate_bound` maps Unavailable to an ordinary unavailable source.
        // An attempted model call is different: any missing/incomplete receipt
        // invalidates the arm, even if the transport failed before response.
        let result = self
            .infer_once(input, decoding, max_bytes)
            .map_err(|_| Error::Binding);
        if result.is_err() && !self.arm_stopped {
            self.failed_attempt = Some(FailedAttempt {
                input: input.to_vec(),
                sidecar_error_line: self.sidecar_error_line.take(),
            });
            self.usable = false; // Never retry an ambiguous model invocation.
        }
        result
    }
}

impl Resident {
    /// Each scheduled arm has its own terminal length-stop boundary; the
    /// same pinned resident remains available to later distinct arms.
    pub(super) fn begin_arm(&mut self) -> Result<(), Error> {
        if !self.usable || self.failed_attempt.is_some() {
            return Err(Error::Binding);
        }
        self.arm_stopped = false;
        Ok(())
    }
}
