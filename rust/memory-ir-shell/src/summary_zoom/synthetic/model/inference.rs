use super::*;

#[cfg(test)]
mod tests;

impl Resident {
    pub(super) fn infer_once(
        &mut self,
        input: &[u8],
        decoding: Decoding,
        max_bytes: u32,
    ) -> Result<Vec<u8>, Error> {
        let prompt_hex = encode_hex(input);
        let request = InferRequest {
            schema: PROTOCOL,
            op: "infer",
            prompt_hex: &prompt_hex,
            revision_sha256: REVISION_HEX,
            seed: decoding.seed,
            limit_tokens: OutputTokenLimit(decoding.max_output_tokens),
            temperature_ppm: decoding.temperature_ppm,
            top_p_ppm: decoding.top_p_ppm,
            top_k: decoding.top_k,
            max_bytes,
        };
        let stdin = self.stdin.as_mut().ok_or(Error::Unavailable)?;
        serde_json::to_writer(&mut *stdin, &request).map_err(|_| Error::Unavailable)?;
        stdin.write_all(b"\n").map_err(|_| Error::Unavailable)?;
        stdin.flush().map_err(|_| Error::Unavailable)?;
        let deadline = super::super::clock::monotonic_now()
            .map_err(|_| Error::Unavailable)?
            .checked_add(std::time::Duration::from_secs(120))
            .ok_or(Error::Unavailable)?;
        let line = self.read_owned_line(deadline)?;
        self.finish_call(input, decoding, max_bytes, line)
    }

    fn finish_call(
        &mut self,
        input: &[u8],
        decoding: Decoding,
        max_bytes: u32,
        line: Vec<u8>,
    ) -> Result<Vec<u8>, Error> {
        let reply: super::diagnostics::Reply<'_> =
            serde_json::from_slice(&line).map_err(|_| Error::Binding)?;
        if (reply.schema, reply.kind) == (PROTOCOL, "error") {
            super::diagnostics::validate_failure(&line)?;
            self.sidecar_error_line = Some(line);
            return Err(Error::Binding);
        }
        if reply.schema != PROTOCOL {
            return Err(Error::Unavailable);
        }
        if reply.kind != "result" {
            return Err(Error::Unavailable);
        }
        if reply.attempt_started_wall_unix_ns.is_some() {
            return Err(Error::Binding);
        }
        if reply.attempt_failed_wall_unix_ns.is_some() {
            return Err(Error::Binding);
        }
        if reply.has_failure_fields() {
            return Err(Error::Binding);
        }
        let wire = reply.observation.ok_or(Error::Binding)?;
        self.check_wire(&wire, decoding)?;
        self.admit_response(input, &wire, decoding, max_bytes)
    }

    fn admit_response(
        &mut self,
        input: &[u8],
        wire: &WireObservation<'_>,
        decoding: Decoding,
        max_bytes: u32,
    ) -> Result<Vec<u8>, Error> {
        let output =
            if matches!(wire.completion, WireCompletion::Length) && wire.text_hex.is_empty() {
                Vec::new()
            } else {
                decode_hex(
                    wire.text_hex,
                    usize::try_from(max_bytes).map_err(|_| Error::Binding)?,
                )?
            };
        let prompt_sha256 = digest(input);
        let response_sha256 = digest(&output);
        if std::str::from_utf8(&output).is_err() {
            return Err(Error::Binding);
        }
        if digest_from_hex(wire.prompt_sha256)? != prompt_sha256 {
            return Err(Error::Binding);
        }
        if digest_from_hex(wire.response_sha256)? != response_sha256 {
            return Err(Error::Binding);
        }
        let (completion, http_body_sha256) = match wire.completion {
            WireCompletion::Stop if wire.http_body_sha256.is_none() && !output.is_empty() => {
                (Completion::Stop, None)
            }
            WireCompletion::Length if output.is_empty() => {
                let body = digest_from_hex(wire.http_body_sha256.ok_or(Error::Binding)?)?;
                if body == [0; 32] {
                    return Err(Error::Binding);
                }
                (Completion::Length, Some(body))
            }
            _ => return Err(Error::Binding),
        };
        let observation = Observation {
            completion,
            http_body_sha256,
            model: MODEL,
            revision: REVISION,
            executable_sha256: digest_from_hex(wire.executable_sha256)?,
            manifest_sha256: digest_from_hex(wire.manifest_sha256)?,
            listener_pid: wire.listener_pid,
            listener_port: wire.listener_port,
            prompt_sha256,
            response_sha256,
            call_started_wall_unix_ns: wire.call_started_wall_unix_ns,
            call_completed_wall_unix_ns: wire.call_completed_wall_unix_ns,
            prompt_tokens: wire.prompt_tokens,
            output_tokens: wire.output_tokens,
            requested_output_tokens: decoding.max_output_tokens,
            cached_prompt_tokens: wire.cached_prompt_tokens,
            total_duration_ns: wire.total_duration_ns,
            load_duration_ns: wire.load_duration_ns,
            prompt_duration_ns: wire.prompt_duration_ns,
            output_duration_ns: wire.output_duration_ns,
            attempts: wire.attempts,
        };
        self.call_bytes.push((input.to_vec(), output.clone()));
        self.observations.push(observation);
        if completion == Completion::Length {
            self.arm_stopped = true;
            return Err(Error::Unavailable);
        }
        Ok(output)
    }

    const fn check_wire(
        &self,
        wire: &WireObservation<'_>,
        decoding: Decoding,
    ) -> Result<(), Error> {
        if !pinned_equal(wire.model, MODEL.as_bytes()) {
            return Err(Error::Binding);
        }
        if !pinned_equal(wire.revision_sha256, REVISION_HEX.as_bytes()) {
            return Err(Error::Binding);
        }
        if !pinned_equal(wire.executable_sha256, EXECUTABLE_HEX.as_bytes()) {
            return Err(Error::Binding);
        }
        if !pinned_equal(wire.manifest_sha256, MANIFEST_HEX.as_bytes()) {
            return Err(Error::Binding);
        }
        if wire.listener_pid != self.listener_pid {
            return Err(Error::Binding);
        }
        if wire.listener_port.0 != self.listener_port.0 {
            return Err(Error::Binding);
        }
        self.check_usage(wire, decoding)
    }

    const fn check_usage(
        &self,
        wire: &WireObservation<'_>,
        decoding: Decoding,
    ) -> Result<(), Error> {
        if wire.attempts != 1 {
            return Err(Error::Binding);
        }
        if wire.prompt_tokens > 4096 {
            return Err(Error::Binding);
        }
        if wire.cached_prompt_tokens > wire.prompt_tokens {
            return Err(Error::Binding);
        }
        if wire.output_tokens > decoding.max_output_tokens as u64 {
            return Err(Error::Binding);
        }
        if matches!(wire.completion, WireCompletion::Length)
            && (wire.prompt_tokens == 0 || wire.output_tokens == 0 || wire.total_duration_ns == 0)
        {
            return Err(Error::Binding);
        }
        if wire.call_started_wall_unix_ns == 0 {
            return Err(Error::Binding);
        }
        if wire.call_completed_wall_unix_ns < wire.call_started_wall_unix_ns {
            return Err(Error::Binding);
        }
        Ok(())
    }
}
