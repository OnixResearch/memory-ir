use super::*;

impl SourceEvidence<'_> {
    pub(super) fn check_contents(&self) -> Result<(), String> {
        let initial_minute = if self.is_stale_hierarchy { 6 } else { 60 };
        checked_observed_wall(
            &self.read("clock-initial")?,
            WallAffixes {
                before: &format!("synthetic-clock-v1\nminute={initial_minute}\nwall_unix_ns="),
                after: "\n",
            },
        )?;
        self.check_withdrawal_contents()?;
        self.check_baseline_graph()?;
        self.check_active_pointer()?;
        self.check_walls()?;
        if self.has_stale_denial {
            self.check_stale_denial()?;
        }
        Ok(())
    }

    fn check_withdrawal_contents(&self) -> Result<(), String> {
        if !self.has_withdrawal {
            return Ok(());
        }
        let source = self
            .withdrawal_source()
            .ok_or("FINAL withdrawal source missing")?;
        let name = format!("withdrawal-{}", blake3::hash(source.id.as_bytes()).to_hex());
        let expected = format!(
            "synthetic-current-withdrawal-v1\n{}\n{}\n60\n",
            source.id,
            blake3::hash(&source.bytes).to_hex(),
        );
        if self.read(&name)? != expected.as_bytes() {
            return Err("FINAL withdrawal contents changed".into());
        }
        Ok(())
    }

    fn check_baseline_graph(&self) -> Result<(), String> {
        if !self.has_baseline_graph {
            return Ok(());
        }
        let successor = self
            .roster
            .case
            .sources
            .iter()
            .find(|source| source.slot == 4)
            .ok_or("FINAL initial graph successor missing")?;
        let predecessor = self
            .roster
            .case
            .sources
            .iter()
            .find(|source| source.slot == 2)
            .ok_or("FINAL initial graph predecessor missing")?;
        let first_epoch = crate::summary_zoom::synthetic::authority::source_epoch(
            self.roster.case,
            &self.roster.case.epoch,
        );
        let expected = format!(
            "synthetic-initial-graph-v1\nepoch={}\nsuccessor={}\npredecessor={}\n",
            blake3::Hash::from_bytes(first_epoch.content_identity().digest_bytes()).to_hex(),
            successor.id,
            predecessor.id,
        );
        if self.read("initial-graph")? != expected.as_bytes() {
            return Err("FINAL initial graph contents changed".into());
        }
        Ok(())
    }

    fn check_active_pointer(&self) -> Result<(), String> {
        let active = self.read("active")?;
        let is_commit_epoch = self
            .roster
            .names
            .iter()
            .filter_map(|name| name.strip_prefix("commit-"))
            .any(|epoch| hex_32(epoch).is_some_and(|bytes| active == bytes));
        let first_epoch = crate::summary_zoom::synthetic::authority::source_epoch(
            self.roster.case,
            &self.roster.case.epoch,
        );
        let is_initial_epoch = active == first_epoch.content_identity().digest_bytes();
        let is_e1_epoch = self.has_stale_denial && active == self.e1_digest;
        if active.len() != 32 || (self.has_stale_denial && !is_e1_epoch) {
            return Err("FINAL active pointer contents not in frozen epoch chain".into());
        }
        if !(is_initial_epoch || is_commit_epoch || is_e1_epoch) {
            return Err("FINAL active pointer contents not in frozen epoch chain".into());
        }
        Ok(())
    }

    fn check_walls(&self) -> Result<(), String> {
        for name in self
            .roster
            .names
            .iter()
            .filter(|name| name.starts_with("wall-"))
        {
            let suffix = name
                .strip_prefix("wall-")
                .ok_or("FINAL wall name malformed")?;
            let (phase, epoch) = suffix.rsplit_once('-').ok_or("FINAL wall epoch absent")?;
            let minute = if phase == "e1-active-pointer" {
                14
            } else if self.has_stale_denial {
                6
            } else {
                60
            };
            checked_observed_wall(
                &self.read(name)?,
                WallAffixes {
                    before: &format!(
                        "synthetic-observed-effect-v1\nphase={phase}\nsynthetic_minute={minute}\nwall_unix_ns="
                    ),
                    after: &format!("\nepoch={epoch}\n"),
                },
            )?;
        }
        Ok(())
    }

    fn check_stale_clocks(&self, commit_epoch: &str) -> Result<(), String> {
        for (name, from, to, active_epoch) in [
            ("clock-6-to-14", 6, 14, commit_epoch),
            ("clock-14-to-60", 14, 60, self.e1_hex.as_str()),
        ] {
            checked_observed_wall(
                &self.read(name)?,
                WallAffixes {
                    before: &format!(
                        "synthetic-clock-transition-v1\nfrom={from}\nto={to}\nwall_unix_ns="
                    ),
                    after: &format!("\nactive_epoch={active_epoch}\n"),
                },
            )?;
        }
        Ok(())
    }

    fn check_stale_denial(&self) -> Result<(), String> {
        let commit_epoch = self
            .roster
            .names
            .iter()
            .find_map(|name| name.strip_prefix("commit-"))
            .ok_or("FINAL E0 published epoch absent")?;
        self.check_stale_clocks(commit_epoch)?;
        self.check_transition(commit_epoch)?;
        self.check_denial(commit_epoch)
    }

    fn check_transition(&self, commit_epoch: &str) -> Result<(), String> {
        let transition: serde_json::Value =
            serde_json::from_slice(&self.read(&format!("transition-{}", self.e1_hex))?)
                .map_err(|_| "FINAL E1 transition malformed")?;
        let expected_additions: Vec<_> = self
            .roster
            .case
            .sources
            .iter()
            .skip(4)
            .map(|source| {
                serde_json::json!([
                    source.id,
                    crate::summary_zoom::synthetic::authority::identity_bytes(&source.bytes)
                        .digest_bytes(),
                ])
            })
            .collect();
        let expected = [
            ("parent", serde_json::json!(hex_32(commit_epoch))),
            ("epoch", serde_json::json!(self.e1_digest)),
            ("cutoff_minute", serde_json::json!(14)),
            ("additions", serde_json::Value::Array(expected_additions)),
            (
                "supersessions",
                serde_json::json!([[
                    self.roster.case.sources[4].id,
                    self.roster.case.sources[2].id
                ]]),
            ),
        ];
        if transition
            .as_object()
            .is_none_or(|object| object.len() != 9)
            || expected
                .iter()
                .any(|(key, value)| transition[*key] != *value)
        {
            return Err("FINAL E1 transition contents changed".into());
        }
        if transition["wall_unix_ns"]
            .as_u64()
            .is_none_or(|wall| wall == 0)
        {
            return Err("FINAL E1 transition contents changed".into());
        }
        Ok(())
    }

    fn check_denial(&self, commit_epoch: &str) -> Result<(), String> {
        let denial: serde_json::Value = serde_json::from_slice(&self.read("stale-denial")?)
            .map_err(|_| "FINAL typed stale denial malformed")?;
        let source_e0 =
            crate::summary_zoom::synthetic::authority::source_epoch(self.roster.case, "E0");
        let source_e0_hex =
            blake3::Hash::from_bytes(source_e0.content_identity().digest_bytes()).to_hex();
        let expected = [
            (
                "schema",
                serde_json::json!("neural-stream.synthetic-stale-read-denial.v1"),
            ),
            ("invalidation", serde_json::json!("stale")),
            ("source_e0", serde_json::json!(source_e0_hex.as_str())),
            ("published_epoch", serde_json::json!(commit_epoch)),
            ("active_e1", serde_json::json!(self.e1_hex)),
            (
                "successor",
                serde_json::json!(self.roster.case.sources[4].id),
            ),
            (
                "predecessor",
                serde_json::json!(self.roster.case.sources[2].id),
            ),
        ];
        if denial.as_object().is_none_or(|object| object.len() != 9)
            || expected.iter().any(|(key, value)| denial[*key] != *value)
        {
            return Err("FINAL typed stale denial contents changed".into());
        }
        if denial["observed_wall_unix_ns"]
            .as_u64()
            .is_none_or(|wall| wall == 0)
        {
            return Err("FINAL typed stale denial contents changed".into());
        }
        let candidate = denial["candidate_artifact"]
            .as_str()
            .ok_or("FINAL stale candidate artifact absent")?;
        if candidate
            != format!(
                "{}-r{}-s{}-n0",
                self.roster.case.family_id, self.roster.case.row_index, self.roster.seed
            )
        {
            return Err("FINAL stale candidate identity changed".into());
        }
        Ok(())
    }
}

struct WallAffixes<'a> {
    before: &'a str,
    after: &'a str,
}

fn checked_observed_wall(bytes: &[u8], affixes: WallAffixes<'_>) -> Result<(), String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "FINAL wall marker not UTF-8")?;
    text.strip_prefix(affixes.before)
        .and_then(|rest| rest.strip_suffix(affixes.after))
        // The runner writes the plain decimal form: no sign, no padding.
        .filter(|wall| {
            wall.parse::<u128>()
                .is_ok_and(|value| value > 0 && value.to_string() == *wall)
        })
        .ok_or("FINAL observed wall marker changed")?;
    Ok(())
}

fn hex_32(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64 || !s.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let mut decoded = [0; 32];
    for (byte, pair) in decoded.iter_mut().zip(s.as_bytes().chunks_exact(2)) {
        *byte = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(decoded)
}
