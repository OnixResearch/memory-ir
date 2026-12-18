#[path = "roster/contents.rs"]
mod contents;

pub(super) struct ArmEffects<'a> {
    pub root: &'a std::path::Path,
    pub case: &'a crate::summary_zoom::synthetic::cases::Case,
    pub seed: u64,
    pub arm: &'a str,
    pub row: &'a super::super::collection::OpaqueRow,
    pub names: &'a [String],
}

impl ArmEffects<'_> {
    fn count(&self, prefix: &str) -> u64 {
        self.names
            .iter()
            .filter(|name| name.starts_with(prefix))
            .count() as u64
    }

    fn present(&self, name: &str) -> bool {
        self.names.iter().any(|entry| entry == name)
    }

    fn check_counts(&self) -> Result<(), String> {
        let actual = (
            self.count("repository-"),
            self.count("admission-"),
            self.count("query-"),
            self.count("audit-"),
            self.count("commit-"),
        );
        let expected = (
            self.row.observed_repository_receipts,
            self.row.observed_admission_receipts,
            self.row.observed_query_receipts,
            self.row.restricted_authority_audits,
            self.row.observed_repository_receipts,
        );
        if actual != expected {
            return Err("FINAL effect files disagree with opaque receipt counts".into());
        }
        for (prefix, count) in [
            ("query-", self.row.observed_query_receipts),
            ("audit-", self.row.restricted_authority_audits),
        ] {
            if (1..=count).any(|index| !self.present(&format!("{prefix}{index}"))) {
                return Err("FINAL effect ordinal sequence incomplete".into());
            }
        }
        Ok(())
    }
}

struct SourceEvidence<'a> {
    roster: ArmEffects<'a>,
    arm_root: std::path::PathBuf,
    published: u64,
    e1_digest: [u8; 32],
    e1_hex: String,
    is_stale_hierarchy: bool,
    has_stale_denial: bool,
    has_baseline_graph: bool,
    has_withdrawal: bool,
}

impl<'a> SourceEvidence<'a> {
    fn new(roster: ArmEffects<'a>) -> Result<Self, String> {
        if roster.case.sources.len() != 8 {
            return Err("FINAL frozen source roster size changed".into());
        }
        let published = roster.count("commit-");
        let is_stale_hierarchy = roster.case.control.as_deref() == Some("stale_lineage")
            && roster.arm == "hierarchical_read";
        let has_stale_denial = is_stale_hierarchy && published == 1;
        let has_baseline_graph =
            roster.case.control.as_deref() == Some("stale_lineage") && !is_stale_hierarchy;
        let has_withdrawal = roster.case.control.as_deref() == Some("unauthorized_source");
        let e1 = crate::summary_zoom::synthetic::authority::source_epoch(roster.case, "E1");
        let e1_digest = e1.content_identity().digest_bytes();
        let e1_hex = blake3::Hash::from_bytes(e1_digest).to_hex().to_string();
        let arm_root = roster.root.join(format!(
            "case-{}-s{}-{}",
            roster.case.id.replace('/', "-"),
            roster.seed,
            roster.arm
        ));
        Ok(Self {
            roster,
            arm_root,
            published,
            e1_digest,
            e1_hex,
            is_stale_hierarchy,
            has_stale_denial,
            has_baseline_graph,
            has_withdrawal,
        })
    }

    fn count(&self, prefix: &str) -> u64 {
        self.roster.count(prefix)
    }

    fn present(&self, name: &str) -> bool {
        self.roster.present(name)
    }

    fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        crate::summary_zoom::synthetic::finalgate::read_private_effect(&self.arm_root, name)
    }

    fn check_source_files(&self) -> Result<(), String> {
        if !self.present("active") || !self.present("clock-initial") {
            return Err("FINAL initial repository authority or clock missing".into());
        }
        let first_epoch_len = if self.roster.case.epoch == "E0" { 4 } else { 8 };
        let expected_sources = if self.is_stale_hierarchy && self.published > 0 {
            8
        } else {
            first_epoch_len
        };
        if self.count("source-") != expected_sources as u64
            || self
                .roster
                .case
                .sources
                .iter()
                .take(expected_sources)
                .any(|source| {
                    !self.present(&format!(
                        "source-{}-{}",
                        blake3::hash(&source.bytes).to_hex(),
                        blake3::hash(source.id.as_bytes()).to_hex(),
                    ))
                })
        {
            return Err("FINAL frozen source file coverage incomplete".into());
        }
        Ok(())
    }

    fn check_markers(&self) -> Result<(), String> {
        let has_omission = self.roster.case.control.as_deref() == Some("omitted_child")
            && self.roster.arm == "hierarchical_read";
        for marker in [
            "forged-manifest-omitted-child",
            "forged-payload-omitted-child",
        ] {
            if self.present(marker) != has_omission {
                return Err("FINAL omitted candidate proof missing or misfiled".into());
            }
        }
        if ["stale-denial", "clock-6-to-14", "clock-14-to-60"]
            .iter()
            .any(|marker| self.present(marker) != self.has_stale_denial)
        {
            return Err("FINAL temporal denial proof missing or misfiled".into());
        }
        if self.present(&format!("transition-{}", self.e1_hex)) != self.has_stale_denial
            || self.count("transition-") != u64::from(self.has_stale_denial)
            || self.present(&format!("wall-e1-active-pointer-{}", self.e1_hex))
                != self.has_stale_denial
        {
            return Err("FINAL E1 transition proof missing or misfiled".into());
        }
        if self.present("initial-graph") != self.has_baseline_graph {
            return Err("FINAL initial supersession graph missing or misfiled".into());
        }
        self.check_withdrawal_name()
    }

    fn withdrawal_source(&self) -> Option<&crate::summary_zoom::synthetic::cases::Source> {
        self.roster
            .case
            .sources
            .iter()
            .find(|source| Some(source.slot) == self.roster.case.hidden_slot)
    }

    fn check_withdrawal_name(&self) -> Result<(), String> {
        let withdrawal = self.withdrawal_source();
        let expected_withdrawal = withdrawal
            .map(|source| format!("withdrawal-{}", blake3::hash(source.id.as_bytes()).to_hex()));
        if self.has_withdrawal && withdrawal.is_none() {
            return Err("FINAL current-rights withdrawal missing or misfiled".into());
        }
        if expected_withdrawal
            .as_deref()
            .is_some_and(|name| self.present(name) != self.has_withdrawal)
            || self.count("withdrawal-") != u64::from(self.has_withdrawal)
        {
            return Err("FINAL current-rights withdrawal missing or misfiled".into());
        }
        Ok(())
    }

    fn check_wall_names(&self) -> Result<(), String> {
        for epoch in self
            .roster
            .names
            .iter()
            .filter_map(|name| name.strip_prefix("commit-"))
        {
            for phase in [
                "canonical-fsync",
                "active-pointer",
                "repository-receipt",
                "admission-receipt",
            ] {
                if !self.present(&format!("wall-{phase}-{epoch}")) {
                    return Err("FINAL published effect wall receipt missing".into());
                }
            }
        }
        let expected = self
            .published
            .saturating_mul(4)
            .checked_add(u64::from(self.has_stale_denial))
            .ok_or("FINAL effect wall receipt count overflow")?;
        if self.count("wall-") != expected {
            return Err("FINAL extra or incomplete effect wall receipts".into());
        }
        Ok(())
    }
}

pub(super) fn verify(roster: ArmEffects<'_>) -> Result<(), String> {
    roster.check_counts()?;
    if roster.case.sources.is_empty() {
        return Ok(());
    }
    let evidence = SourceEvidence::new(roster)?;
    evidence.check_source_files()?;
    evidence.check_markers()?;
    evidence.check_wall_names()?;
    evidence.check_contents()
}
