struct StagedEpoch<'a> {
    case: &'a crate::summary_zoom::synthetic::cases::Case,
    seed: u64,
    commit_epoch: String,
    e1_digest: [u8; 32],
    e1_hex: String,
    e0_hex: String,
}

impl<'a> StagedEpoch<'a> {
    fn new(case: &'a crate::summary_zoom::synthetic::cases::Case, seed: u64) -> Self {
        let e1 = crate::summary_zoom::synthetic::authority::source_epoch(case, "E1");
        let e0 = crate::summary_zoom::synthetic::authority::source_epoch(case, "E0");
        let e1_digest = e1.content_identity().digest_bytes();
        Self {
            case,
            seed,
            commit_epoch: "ab".repeat(32),
            e1_digest,
            e1_hex: blake3::Hash::from_bytes(e1_digest).to_hex().to_string(),
            e0_hex: blake3::Hash::from_bytes(e0.content_identity().digest_bytes())
                .to_hex()
                .to_string(),
        }
    }

    fn transition_bytes(&self) -> Vec<u8> {
        let additions: Vec<_> = self
            .case
            .sources
            .iter()
            .skip(4)
            .map(|source| serde_json::json!([source.id, blake3::hash(&source.bytes).as_bytes()]))
            .collect();
        serde_json::to_vec(&serde_json::json!({
            "parent": vec![171_u8;32], "epoch": self.e1_digest,
            "artifact_set": vec![1_u8;32], "graph": vec![2_u8;32], "statuses": vec![3_u8;32],
            "cutoff_minute": 14, "wall_unix_ns": 123,
            "additions": additions,
            "supersessions": [[self.case.sources[4].id, self.case.sources[2].id]],
        }))
        .expect("E1 metadata")
    }

    fn denial_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "schema": "neural-stream.synthetic-stale-read-denial.v1",
            "invalidation": "stale", "source_e0": self.e0_hex,
            "candidate_artifact": format!("{}-r{}-s{}-n0", self.case.family_id, self.case.row_index, self.seed),
            "published_epoch": self.commit_epoch, "active_e1": self.e1_hex,
            "successor": self.case.sources[4].id, "predecessor": self.case.sources[2].id,
            "observed_wall_unix_ns": 124,
        })).expect("typed denial metadata")
    }

    fn effect_bytes(&self, name: &str) -> Vec<u8> {
        if name.strip_prefix("transition-") == Some(self.e1_hex.as_str()) {
            return self.transition_bytes();
        }
        if name == "stale-denial" {
            return self.denial_bytes();
        }
        let clock = match name {
            "clock-6-to-14" => Some((6, 14, self.commit_epoch.as_str())),
            "clock-14-to-60" => Some((14, 60, self.e1_hex.as_str())),
            _ => None,
        };
        if let Some((from, to, epoch)) = clock {
            return format!("synthetic-clock-transition-v1\nfrom={from}\nto={to}\nwall_unix_ns=122\nactive_epoch={epoch}\n").into_bytes();
        }
        if let Some(suffix) = name.strip_prefix("wall-") {
            let (phase, epoch) = suffix.rsplit_once('-').expect("registered wall name");
            let minute = match phase {
                "e1-active-pointer" => 14,
                _ => 6,
            };
            return format!("synthetic-observed-effect-v1\nphase={phase}\nsynthetic_minute={minute}\nwall_unix_ns=121\nepoch={epoch}\n").into_bytes();
        }
        b"test effect".to_vec()
    }
}

pub(super) fn stage_effects(
    fixture: &crate::summary_zoom::synthetic::finalevaluator::tests::Fixture,
    case: &crate::summary_zoom::synthetic::cases::Case,
    seed: u64,
) -> (std::path::PathBuf, String) {
    let (arm_root, _) = super::stage(fixture, case, seed);
    let directory = std::fs::File::open(&arm_root).expect("arm descriptor");
    let evidence = StagedEpoch::new(case, seed);
    let transition = format!("transition-{}", evidence.e1_hex);
    for name in [
        format!("commit-{}", evidence.commit_epoch),
        format!("repository-{}", evidence.commit_epoch),
        format!("admission-{}", evidence.commit_epoch),
        format!("wall-canonical-fsync-{}", evidence.commit_epoch),
        format!("wall-active-pointer-{}", evidence.commit_epoch),
        format!("wall-repository-receipt-{}", evidence.commit_epoch),
        format!("wall-admission-receipt-{}", evidence.commit_epoch),
        format!("wall-e1-active-pointer-{}", evidence.e1_hex),
        transition.clone(),
        "clock-6-to-14".into(),
        "clock-14-to-60".into(),
        "stale-denial".into(),
    ] {
        crate::summary_zoom::synthetic::audit::write_private(
            &directory,
            &name,
            &evidence.effect_bytes(&name),
        )
        .expect("private stage effect");
    }
    std::fs::remove_file(arm_root.join("active")).expect("replace owned active");
    crate::summary_zoom::synthetic::audit::write_private(&directory, "active", &evidence.e1_digest)
        .expect("active E1 pointer");
    (arm_root, transition)
}
