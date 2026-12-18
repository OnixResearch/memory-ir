#[test]
fn copied_public_bytes_cannot_replace_committed_cohort() {
    static NEXT_COPY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let inputs = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../research/current/epoch_bound_summary_zoom_prospective_d");
    let token = NEXT_COPY.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let scratch = std::env::temp_dir().join(format!(
        "summary-zoom-input-copy-{}-{token}",
        std::process::id()
    ));
    std::fs::create_dir(&scratch).expect("isolated copy directory");
    let copied = scratch.join("COHORT.json");
    std::fs::copy(inputs.join("COHORT.json"), &copied).expect("copy exact public bytes");
    assert_eq!(
        std::fs::read(&copied).expect("copied cohort bytes"),
        std::fs::read(inputs.join("COHORT.json")).expect("committed cohort bytes"),
    );
    let result = super::load(
        &copied,
        &inputs.join("PREREGISTRATION_V2.md"),
        super::Partition::Development,
    );
    std::fs::remove_file(copied).expect("remove copied input");
    std::fs::remove_dir(scratch).expect("remove isolated copy directory");
    assert_eq!(
        result.err().map(|error| error.to_string()),
        Some("frozen input is not the committed checkout file".to_string())
    );
}

#[test]
fn replace_refs_never_substitute_a_committed_blob() {
    static NEXT_CHECKOUT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let token = NEXT_CHECKOUT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let checkout = std::env::temp_dir().join(format!(
        "summary-zoom-replaced-blob-{}-{token}",
        std::process::id()
    ));
    let relative = "research/current/frozen.json";
    std::fs::create_dir_all(checkout.join("research/current")).expect("throwaway checkout");
    std::fs::write(checkout.join(relative), b"committed bytes\n").expect("committed input");
    std::fs::write(checkout.join("forged"), b"forged bytes!!\n").expect("forged input");
    let git = |args: &[&str]| {
        let output = super::super::git::command(&checkout)
            .args(args)
            .output()
            .expect("fixture Git");
        assert!(
            output.status.success(),
            "fixture Git command failed: {args:?}"
        );
        String::from_utf8(output.stdout)
            .expect("fixture Git stdout")
            .trim()
            .to_owned()
    };
    git(&["init", "--quiet"]);
    git(&["add", relative]);
    git(&[
        "-c",
        "user.name=Fixture",
        "-c",
        "user.email=fixture@example.invalid",
        "commit",
        "--quiet",
        "-m",
        "frozen",
    ]);
    let committed = git(&["rev-parse", &format!("HEAD:{relative}")]);
    let forged = git(&["hash-object", "-w", "forged"]);
    let read = |bytes: &[u8]| {
        super::matches_committed_blob(&checkout, relative, bytes).map_err(|error| error.to_string())
    };
    let control = (read(b"committed bytes\n"), read(b"forged bytes!!\n"));
    git(&["replace", &committed, &forged]);
    let replaced = (read(b"committed bytes\n"), read(b"forged bytes!!\n"));
    std::fs::remove_dir_all(&checkout).expect("remove only the throwaway checkout");
    assert_eq!(control, (Ok(true), Ok(false)));
    assert_eq!(
        replaced,
        (Ok(true), Ok(false)),
        "a replace ref substituted the blob"
    );
}

fn first_generation_prompt(lines: &[Vec<u8>]) -> Vec<u8> {
    neural_stream_memory_ir_core::summary_zoom::generation::render(
        &crate::summary_zoom::generation::synthetic_template(),
        &[&lines[0], &lines[1]],
    )
    .expect("model-visible first source pair")
}

struct PriorPrompts {
    questions: std::collections::BTreeSet<String>,
    memory: std::collections::BTreeSet<Vec<u8>>,
    raw: std::collections::BTreeSet<Vec<u8>>,
    first_generation: std::collections::BTreeSet<Vec<u8>>,
}

fn prior_lines(old: &super::Manifest, family: &super::Family) -> Vec<Vec<u8>> {
    old.source_schedule
        .iter()
        .zip(&family.source_bytes)
        .map(|(scheduled, text)| {
            super::super::prompt::raw_line(&super::Source {
                id: format!("{}-s{}", family.id, scheduled.slot),
                slot: u8::try_from(scheduled.slot).expect("source slot"),
                bytes: text.as_bytes().to_vec(),
                recorded_minute: scheduled.recorded_minute,
                valid_minute: scheduled.valid_minute,
                is_target: scheduled.role != "other-subject",
                replaces: scheduled.replaces.clone(),
            })
            .expect("prior source serialization")
        })
        .collect()
}

fn prior_question(old: &super::Manifest, family: &super::Family, index: usize) -> String {
    let row = &old.case_rows_per_family[index];
    let effective_minute = if row.kind == "control"
        && old.control_by_family_position[family.position][index
            .checked_sub(4)
            .expect("control row follows primary rows")]
            == "unresolved_conflict"
    {
        old.control_overrides.unresolved_conflict.effective_minute
    } else {
        row.effective_minute
    };
    let cutoff = if row.epoch == "E0" { 5 } else { 14 };
    format!(
        "At epoch {}, recorded cutoff minute {}, current read minute 60, and effective minute {}, what is {}'s {}? Reply only JSON with keys status, value, source_ids.\n",
        row.epoch, cutoff, effective_minute, family.subject, family.field
    )
}

fn old_prompt_sets(old: &super::Manifest) -> PriorPrompts {
    let mut prompts = PriorPrompts {
        questions: std::collections::BTreeSet::new(),
        memory: std::collections::BTreeSet::new(),
        raw: std::collections::BTreeSet::new(),
        first_generation: std::collections::BTreeSet::new(),
    };
    for family in &old.families {
        let lines = prior_lines(old, family);
        prompts
            .first_generation
            .insert(first_generation_prompt(&lines));
        for index in 0..old.case_rows_per_family.len() {
            let question = prior_question(old, family, index);
            prompts.memory.insert(
                super::super::prompt::answer(b"No historical source was supplied.\n", &question)
                    .expect("prior memory-off prompt"),
            );
            if index < 2 {
                let raw: Vec<_> = lines
                    .iter()
                    .take(if index == 0 { 8 } else { 4 })
                    .flatten()
                    .copied()
                    .collect();
                prompts.raw.insert(
                    super::super::prompt::answer(&raw, &question).expect("prior raw-source prompt"),
                );
            }
            prompts.questions.insert(question);
        }
    }
    prompts
}

fn check_new_partition(
    directory: &std::path::Path,
    partition: super::Partition,
    old_ids: &std::collections::BTreeSet<&str>,
    prior: &PriorPrompts,
) -> std::collections::BTreeSet<String> {
    let cases = super::load(
        &directory.join("COHORT.json"),
        &directory.join("PREREGISTRATION_V2.md"),
        partition,
    )
    .expect("committed prospective partition");
    let ids: std::collections::BTreeSet<_> =
        cases.iter().map(|case| case.family_id.clone()).collect();
    assert_eq!(ids.len(), 3, "three distinct families per partition");
    assert!(ids.iter().all(|id| !old_ids.contains(id.as_str())));
    for case in &cases {
        assert!(!prior.questions.contains(&case.question));
        let memory_prompt =
            super::super::prompt::answer(b"No historical source was supplied.\n", &case.question)
                .expect("prospective memory-off prompt");
        assert!(!prior.memory.contains(&memory_prompt));
        if case.row_index < 2 {
            let lines: Vec<_> = case
                .sources
                .iter()
                .map(|source| {
                    super::super::prompt::raw_line(source).expect("prospective source line")
                })
                .collect();
            let raw: Vec<_> = lines
                .iter()
                .take(if case.row_index == 0 { 8 } else { 4 })
                .flatten()
                .copied()
                .collect();
            let raw_prompt =
                super::super::prompt::answer(&raw, &case.question).expect("prospective raw prompt");
            assert!(!prior.raw.contains(&raw_prompt));
            assert!(
                !prior
                    .first_generation
                    .contains(&first_generation_prompt(&lines))
            );
        }
    }
    ids
}

fn check_one_historical_cohort(prior: &std::path::Path, prospective: &std::path::Path) {
    let old: super::Manifest =
        serde_json::from_slice(&std::fs::read(prior.join("COHORT.json")).expect("prior cohort"))
            .expect("prior manifest shape");
    let new: super::Manifest = serde_json::from_slice(
        &std::fs::read(prospective.join("COHORT.json")).expect("prospective cohort"),
    )
    .expect("prospective manifest shape");
    assert_eq!(old.families.len(), 9);
    assert_eq!(new.families.len(), 9);
    let old_ids: std::collections::BTreeSet<_> = old
        .families
        .iter()
        .map(|family| family.id.as_str())
        .collect();
    let old_subjects: std::collections::BTreeSet<_> = old
        .families
        .iter()
        .map(|family| family.subject.as_str())
        .collect();
    let old_sources: std::collections::BTreeSet<_> = old
        .families
        .iter()
        .flat_map(|family| family.source_bytes.iter().map(String::as_bytes))
        .collect();
    let new_sources: std::collections::BTreeSet<_> = new
        .families
        .iter()
        .flat_map(|family| family.source_bytes.iter().map(String::as_bytes))
        .collect();
    assert_eq!(new_sources.len(), 72, "each prospective source must be new");
    assert!(new_sources.is_disjoint(&old_sources));

    let prior_prompts = old_prompt_sets(&old);
    let partition_ids: Vec<_> = [
        super::Partition::Development,
        super::Partition::Selection,
        super::Partition::Final,
    ]
    .into_iter()
    .map(|partition| check_new_partition(prospective, partition, &old_ids, &prior_prompts))
    .collect();
    let new_ids: std::collections::BTreeSet<_> = partition_ids
        .iter()
        .flat_map(|ids| ids.iter().cloned())
        .collect();
    assert_eq!(new_ids.len(), 9, "partitions must not share a family");
    assert!(partition_ids[0].is_disjoint(&partition_ids[1]));
    assert!(partition_ids[0].is_disjoint(&partition_ids[2]));
    assert!(partition_ids[1].is_disjoint(&partition_ids[2]));
    let mut new_subjects = std::collections::BTreeSet::new();
    for family in &new.families {
        assert!(new_ids.contains(&family.id));
        assert!(!old_ids.contains(family.id.as_str()));
        assert!(!old_subjects.contains(family.subject.as_str()));
        assert!(new_subjects.insert(family.subject.as_str()));
    }
    assert_eq!(new_subjects.len(), 9);

    let rejected = super::load(
        &prior.join("COHORT.json"),
        &prior.join("PREREGISTRATION.md"),
        super::Partition::Development,
    );
    assert!(
        rejected.is_err(),
        "a previous cohort/protocol pair must not authenticate as prospective input"
    );
}

#[test]
fn prospective_families_sources_and_model_inputs_are_independent_of_four_prior_cohorts() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/current");
    let prospective = root.join("epoch_bound_summary_zoom_prospective_d");
    for name in [
        "epoch_bound_summary_zoom",
        "epoch_bound_summary_zoom_prospective",
        "epoch_bound_summary_zoom_prospective_b",
        "epoch_bound_summary_zoom_prospective_c",
    ] {
        check_one_historical_cohort(&root.join(name), &prospective);
    }
}
