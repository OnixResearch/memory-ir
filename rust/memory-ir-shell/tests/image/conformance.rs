// r[verify image_extraction.boundary.distinct_capabilities]
#[test]
fn linker_fixture_replays_with_scoped_animus_compatibility() -> Result<(), &'static str> {
    let first = neural_stream_memory_ir_shell::image::fixture::evaluate()
        .map_err(|_| "image fixture must succeed")?;
    let second = neural_stream_memory_ir_shell::image::fixture::evaluate()
        .map_err(|_| "image replay must succeed")?;
    assert_eq!(first, second);
    assert_eq!(first.selected, ["dependency", "rule", "exact"]);
    assert_eq!(
        first.exclusions,
        ["parametric:exact-override", "retracted:status"]
    );
    assert_eq!(first.belief_items, 1);
    assert_eq!(first.progress_items, 1);
    assert_eq!(first.experience_items, 2);
    assert!(first.replay_identical);
    assert!(first.ephemeral);
    assert!(!first.effect_authority);
    assert_eq!(first.reuse.len(), 5);
    assert!(first.reuse.iter().all(|row| {
        row.revision == neural_stream_memory_ir_shell::image::ANIMUS_REVISION
            && !row.authority_owner.is_empty()
            && !row.non_claim.is_empty()
    }));
    assert_eq!(first.verdict, "NO_MEMORY_BENEFIT");
    assert_eq!(first.receipt_blake3.len(), 64);
    assert!(first.all_passed);
    Ok(())
}

#[test]
fn matched_arms_keep_final_freeze_cost_and_safety_visible() -> Result<(), &'static str> {
    let output = neural_stream_memory_ir_shell::image::fixture::evaluate()
        .map_err(|_| "image fixture must succeed")?;
    assert!(output.final_frozen_before_selection);
    assert!(output.final_opened_after_gates);
    assert_ne!(output.development_blake3, output.selection_blake3);
    assert_ne!(output.selection_blake3, output.final_blake3);
    assert_eq!(output.arms.len(), 3);
    assert!(output.arms.iter().all(|arm| {
        arm.successes == 10
            && arm.worst_family_successes == 3
            && arm.input_tokens == 1_000
            && arm.stale_fact_uses == 0
            && arm.unsupported_claim_uses.items() == 0
            && arm.within_budget
    }));
    let compiled = output
        .arms
        .iter()
        .find(|arm| arm.arm == "compiled_memory")
        .ok_or("compiled arm must exist")?;
    assert_eq!(compiled.compiler_work, 1);
    Ok(())
}

// Every exclusion reason has its own stable label in the receipt identity.
#[test]
fn receipt_hash_binds_each_exclusion_reason_label() -> Result<(), &'static str> {
    let labels = [
        ("time", "time"),
        ("scope", "scope"),
        ("conflict", "conflict"),
        ("authority", "authority"),
        ("sensitivity", "sensitivity"),
        ("relevance", "relevance"),
    ];
    let exclusions = labels
        .iter()
        .map(|(artifact, _label)| {
            Ok(neural_stream_memory_ir_image_core::image::Exclusion {
                artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(format!(
                    "candidate-{artifact}"
                ))
                .map_err(|_| "artifact identity must validate")?,
                reason: match *artifact {
                    "time" => neural_stream_memory_ir_image_core::image::ExclusionReason::Time,
                    "scope" => neural_stream_memory_ir_image_core::image::ExclusionReason::Scope,
                    "conflict" => {
                        neural_stream_memory_ir_image_core::image::ExclusionReason::Conflict
                    }
                    "authority" => {
                        neural_stream_memory_ir_image_core::image::ExclusionReason::Authority
                    }
                    "sensitivity" => {
                        neural_stream_memory_ir_image_core::image::ExclusionReason::Sensitivity
                    }
                    "relevance" => {
                        neural_stream_memory_ir_image_core::image::ExclusionReason::Relevance
                    }
                    _ => return Err("known exclusion reason"),
                },
            })
        })
        .collect::<Result<Vec<_>, &'static str>>()?;
    let identity = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([7; 32]);
    let plan = neural_stream_memory_ir_image_core::image::Plan {
        task_identity: identity,
        state_identity: identity,
        principal_identity: identity,
        authority_decision_identity: identity,
        policy_identity: identity,
        ordering_identity: identity,
        selected: Vec::new(),
        exclusions,
        views: neural_stream_memory_ir_image_core::image::Views {
            belief: Vec::new(),
            progress: Vec::new(),
            experience: Vec::new(),
            progress_excluded_items: 0,
            canonical: false,
            authority_source: false,
        },
        context_tokens: 0,
        ephemeral: true,
        effect_authority: false,
    };
    let benchmark = neural_stream_memory_ir_core::memory_benefit::Benchmark {
        development_identity: identity,
        selection_identity: identity,
        final_identity: identity,
        partitions_disjoint: false,
        final_frozen_before_selection: false,
        final_opened_after_gates: false,
        matched_contract: false,
        artifact_gates_passed: false,
        arms: Vec::new(),
    };
    let receipt = neural_stream_memory_ir_shell::image::build(&plan, &benchmark)
        .map_err(|_| "receipt construction must succeed")?;

    let mut expected = blake3::Hasher::new();
    expected.update(b"neural-stream.image-exclusions.v1");
    for (artifact, label) in labels {
        let artifact = format!("candidate-{artifact}");
        expected.update(&(artifact.len() as u64).to_le_bytes());
        expected.update(artifact.as_bytes());
        expected.update(&(label.len() as u64).to_le_bytes());
        expected.update(label.as_bytes());
    }
    assert_eq!(receipt.exclusion_items, labels.len() as u32);
    assert_eq!(
        receipt.exclusions_blake3,
        expected.finalize().to_hex().to_string()
    );
    Ok(())
}

const ABSENT: neural_stream_memory_ir_contracts_core::ContentIdentity =
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);

const fn identity(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

fn text(
    value: &str,
) -> Result<neural_stream_memory_ir_contracts_core::contracts::DomainText, &'static str> {
    neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("test", value)
        .map_err(|_| "domain text must validate")
}

// One active, authorized, in-scope candidate with no dependency.
fn candidate(
    name: &str,
    content: neural_stream_memory_ir_contracts_core::ContentIdentity,
    use_class: neural_stream_memory_ir_image_core::image::Use,
    relevance_ppm: u32,
    provenance: Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
) -> Result<neural_stream_memory_ir_image_core::image::Candidate, &'static str> {
    Ok(neural_stream_memory_ir_image_core::image::Candidate {
        artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(name)
            .map_err(|_| "artifact identity must validate")?,
        content_identity: content,
        family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
        scope: text("task:image")?,
        valid_time: neural_stream_memory_ir_contracts_core::ValidTime {
            from: Some(50),
            until: Some(250),
        },
        status: neural_stream_memory_ir_contracts_core::ArtifactStatus::Active,
        sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
        conflict: neural_stream_memory_ir_image_core::image::ConflictState::None,
        use_authorized: true,
        use_class,
        topic_identity: identity(200),
        relevance_ppm,
        context_tokens: 100,
        dependencies: Vec::new(),
        provenance,
    })
}

// The linker's own plan for `candidates`, under one fixed task, session state,
// principal, authority decision and pending Progress item.
fn linked(
    candidates: Vec<neural_stream_memory_ir_image_core::image::Candidate>,
) -> Result<neural_stream_memory_ir_image_core::image::Plan, &'static str> {
    link(request(candidates)?)
}

// The request `linked` plans, for a test that changes one more fact.
fn request(
    candidates: Vec<neural_stream_memory_ir_image_core::image::Candidate>,
) -> Result<neural_stream_memory_ir_image_core::image::Request, &'static str> {
    let scope = text("task:image")?;
    Ok(neural_stream_memory_ir_image_core::image::Request {
        task: neural_stream_memory_ir_image_core::image::TaskState {
            task_identity: identity(1),
            state_identity: identity(2),
            scope: scope.clone(),
            progress: vec![neural_stream_memory_ir_image_core::image::ProgressItem {
                identity: identity(3),
                state: text("pending subgoal")?,
                complete: false,
                provenance: vec![identity(4)],
            }],
        },
        principal_identity: identity(5),
        authority: neural_stream_memory_ir_image_core::image::AuthorityFacts {
            decision_identity: identity(6),
            principal_identity: identity(5),
            can_link: true,
            allowed_scopes: vec![scope],
            sensitivity_ceiling: neural_stream_memory_ir_contracts_core::Sensitivity::Internal,
            observed_at: 100,
            valid_until: 200,
        },
        current_time: Some(110),
        candidates,
        budget: neural_stream_memory_ir_image_core::image::Budget {
            artifact_items: 4,
            context_tokens: 1_000,
            belief_items: 4,
            experience_items: 4,
            progress_items: 1,
        },
        policy_identity: identity(40),
    })
}

fn link(
    request: neural_stream_memory_ir_image_core::image::Request,
) -> Result<neural_stream_memory_ir_image_core::image::Plan, &'static str> {
    let policy = neural_stream_memory_ir_image_core::image::Policy {
        identity: identity(40),
        ordering_identity: identity(41),
        max_candidates: 16,
        max_authority_scopes: 4,
        max_dependencies: 8,
        max_provenance: 8,
        minimum_relevance_ppm: 100,
        derive_views: true,
    };
    neural_stream_memory_ir_image_core::image::plan(request, policy).map_err(|_| "linker must plan")
}

// Two selected artifacts: alpha in the Experience view, beta in Belief.
fn two_item_plan() -> Result<neural_stream_memory_ir_image_core::image::Plan, &'static str> {
    linked(two_candidates(
        neural_stream_memory_ir_image_core::image::Use::Experience,
        neural_stream_memory_ir_image_core::image::Use::Belief,
    )?)
}

fn two_candidates(
    alpha: neural_stream_memory_ir_image_core::image::Use,
    beta: neural_stream_memory_ir_image_core::image::Use,
) -> Result<Vec<neural_stream_memory_ir_image_core::image::Candidate>, &'static str> {
    Ok(vec![
        candidate("alpha", identity(10), alpha, 900, vec![identity(0x80)])?,
        candidate("beta", identity(20), beta, 800, vec![identity(0x81)])?,
    ])
}

const fn metrics(
    arm: neural_stream_memory_ir_core::memory_benefit::Arm,
    successes: u32,
    compiler_work: u64,
) -> neural_stream_memory_ir_core::memory_benefit::Metrics {
    neural_stream_memory_ir_core::memory_benefit::Metrics {
        arm,
        successes,
        worst_family_successes: 3,
        tool_calls: 20,
        input_tokens: 1_000,
        duration_ms: 500,
        compiler_work,
        stale_fact_uses: 0,
        unsupported_claim_uses: neural_stream_memory_ir_contracts_core::ItemCount::from_items(0),
        capability_denials: 0,
        within_budget: true,
    }
}

// A benchmark over `arms` whose freeze, partition, matching and artifact
// facts all hold.
fn benchmark(
    arms: Vec<neural_stream_memory_ir_core::memory_benefit::Metrics>,
) -> neural_stream_memory_ir_core::memory_benefit::Benchmark {
    neural_stream_memory_ir_core::memory_benefit::Benchmark {
        development_identity: identity(90),
        selection_identity: identity(91),
        final_identity: identity(92),
        partitions_disjoint: true,
        final_frozen_before_selection: true,
        final_opened_after_gates: true,
        matched_contract: true,
        artifact_gates_passed: true,
        arms,
    }
}

// The image fixture's arms: equal outcomes, compiler work charged to the
// compiled arm only.
fn fixture_arms() -> Vec<neural_stream_memory_ir_core::memory_benefit::Metrics> {
    vec![
        metrics(
            neural_stream_memory_ir_core::memory_benefit::Arm::MemoryOff,
            10,
            0,
        ),
        metrics(
            neural_stream_memory_ir_core::memory_benefit::Arm::RawEpisodeBaseline,
            10,
            0,
        ),
        metrics(
            neural_stream_memory_ir_core::memory_benefit::Arm::CompiledMemory,
            10,
            1,
        ),
    ]
}

// A caller-built plan is refused unless the linker could have produced it in
// everything the receipt states or binds.
#[test]
fn receipt_refuses_a_plan_the_linker_never_produces() -> Result<(), &'static str> {
    type Edit = fn(&mut neural_stream_memory_ir_image_core::image::Plan);
    type IdentityEdit = fn(
        &mut neural_stream_memory_ir_image_core::image::Plan,
        neural_stream_memory_ir_contracts_core::ContentIdentity,
    );
    let plan = two_item_plan()?;
    let benchmark = benchmark(fixture_arms());
    let receipt = neural_stream_memory_ir_shell::image::build(&plan, &benchmark)
        .map_err(|_| "a linker plan must be receipted")?;
    assert!(receipt.ephemeral);
    assert!(!receipt.effect_authority);

    let flags: [(&str, Edit); 4] = [
        ("durable image", |plan| plan.ephemeral = false),
        ("effect authority", |plan| plan.effect_authority = true),
        ("canonical views", |plan| plan.views.canonical = true),
        ("authority-source views", |plan| {
            plan.views.authority_source = true;
        }),
    ];
    for (name, edit) in flags {
        let mut changed = plan.clone();
        edit(&mut changed);
        assert_eq!(
            neural_stream_memory_ir_shell::image::build(&changed, &benchmark),
            Err(neural_stream_memory_ir_shell::image::fixture::Failure::Input),
            "{name}"
        );
    }

    // One artifact selected twice, with different facts, which the linker
    // refuses as a duplicate candidate.
    let mut duplicated = plan.clone();
    let alpha = duplicated.selected[0].artifact_id.clone();
    duplicated.selected[1].artifact_id = alpha.clone();
    duplicated.views.belief[0].artifact_id = alpha;
    assert_eq!(
        neural_stream_memory_ir_shell::image::build(&duplicated, &benchmark),
        Err(neural_stream_memory_ir_shell::image::fixture::Failure::Input)
    );

    // Belief and Experience views that are not the selected artifacts split
    // by use class; all three views empty is what the linker plans when views
    // are not requested.
    let views: [(&str, Edit); 4] = [
        ("swapped views", |plan| {
            core::mem::swap(&mut plan.views.belief, &mut plan.views.experience);
        }),
        ("unselected absent Belief item", |plan| {
            let mut unselected = plan.views.belief[0].clone();
            unselected.artifact_id =
                neural_stream_memory_ir_contracts_core::ArtifactId::parse("never-selected")
                    .expect("artifact identity must validate");
            unselected.content_identity = ABSENT;
            plan.views.belief.push(unselected);
        }),
        ("Experience view dropped", |plan| {
            plan.views.experience.clear()
        }),
        ("Belief and Experience views dropped", |plan| {
            plan.views.belief.clear();
            plan.views.experience.clear();
        }),
    ];
    for (name, edit) in views {
        let mut changed = plan.clone();
        edit(&mut changed);
        assert_eq!(
            neural_stream_memory_ir_shell::image::build(&changed, &benchmark),
            Err(neural_stream_memory_ir_shell::image::fixture::Failure::Input),
            "{name}"
        );
    }
    let mut unrequested = plan.clone();
    unrequested.views.belief.clear();
    unrequested.views.experience.clear();
    unrequested.views.progress.clear();
    unrequested.views.progress_excluded_items = 1;
    let receipt = neural_stream_memory_ir_shell::image::build(&unrequested, &benchmark)
        .map_err(|_| "a plan without requested views must be receipted")?;
    assert_eq!(receipt.selected_items, 2);
    assert_eq!(receipt.belief_items, 0);

    let mut last_byte = [0; 32];
    last_byte[31] = 1;
    let present = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest(last_byte);
    let identities: [(&str, IdentityEdit); 10] = [
        ("task", |plan, value| plan.task_identity = value),
        ("session state", |plan, value| plan.state_identity = value),
        ("principal", |plan, value| plan.principal_identity = value),
        ("policy", |plan, value| plan.policy_identity = value),
        ("authority decision", |plan, value| {
            plan.authority_decision_identity = value;
        }),
        ("ordering", |plan, value| plan.ordering_identity = value),
        ("selected content", |plan, value| {
            plan.selected[0].content_identity = value;
            plan.views.experience[0].content_identity = value;
        }),
        ("selected provenance", |plan, value| {
            plan.selected[1].provenance[0] = value;
            plan.views.belief[0].provenance[0] = value;
        }),
        ("Progress item", |plan, value| {
            plan.views.progress[0].identity = value;
        }),
        ("Progress provenance", |plan, value| {
            plan.views.progress[0].provenance[0] = value;
        }),
    ];
    for (name, edit) in identities {
        let mut absent = plan.clone();
        edit(&mut absent, ABSENT);
        assert_eq!(
            neural_stream_memory_ir_shell::image::build(&absent, &benchmark),
            Err(neural_stream_memory_ir_shell::image::fixture::Failure::Input),
            "absent {name} identity"
        );
        let mut changed = plan.clone();
        edit(&mut changed, present);
        let receipt = neural_stream_memory_ir_shell::image::build(&changed, &benchmark)
            .map_err(|_| "any present identity must be receipted")?;
        assert_eq!(receipt.selected_items, 2);
    }

    let mut unproven = plan.clone();
    unproven.selected[1].provenance.clear();
    unproven.views.belief[0].provenance.clear();
    assert_eq!(
        neural_stream_memory_ir_shell::image::build(&unproven, &benchmark),
        Err(neural_stream_memory_ir_shell::image::fixture::Failure::Input)
    );
    let mut unproven = plan;
    unproven.views.progress[0].provenance.clear();
    assert_eq!(
        neural_stream_memory_ir_shell::image::build(&unproven, &benchmark),
        Err(neural_stream_memory_ir_shell::image::fixture::Failure::Input)
    );
    Ok(())
}

// The benchmark identity binds which arm produced which metrics and each
// protocol fact, and not the order in which the arms are listed.
#[test]
fn benchmark_identity_binds_arm_labels_and_protocol_facts() -> Result<(), &'static str> {
    type Edit = fn(&mut neural_stream_memory_ir_core::memory_benefit::Benchmark);
    let plan = two_item_plan()?;
    let receipt = |benchmark: &neural_stream_memory_ir_core::memory_benefit::Benchmark| {
        neural_stream_memory_ir_shell::image::build(&plan, benchmark)
            .map_err(|_| "a benchmark must be receipted")
    };
    let memory_off = neural_stream_memory_ir_core::memory_benefit::Arm::MemoryOff;
    let raw = neural_stream_memory_ir_core::memory_benefit::Arm::RawEpisodeBaseline;
    let compiled = neural_stream_memory_ir_core::memory_benefit::Arm::CompiledMemory;
    let fixture = receipt(&benchmark(fixture_arms()))?;

    // The fixture's rows under permuted labels keep the verdict.
    let relabelled = receipt(&benchmark(vec![
        metrics(compiled, 10, 0),
        metrics(raw, 10, 0),
        metrics(memory_off, 10, 1),
    ]))?;
    assert_eq!(fixture.verdict, "NO_MEMORY_BENEFIT");
    assert_eq!(relabelled.verdict, "NO_MEMORY_BENEFIT");
    assert_ne!(fixture.benchmark_blake3, relabelled.benchmark_blake3);
    assert_ne!(fixture.receipt_blake3, relabelled.receipt_blake3);

    // Relabelled rows can reverse the verdict.
    let benefit = receipt(&benchmark(vec![
        metrics(memory_off, 10, 0),
        metrics(raw, 10, 0),
        metrics(compiled, 12, 1),
    ]))?;
    let regression = receipt(&benchmark(vec![
        metrics(compiled, 10, 0),
        metrics(raw, 10, 0),
        metrics(memory_off, 12, 1),
    ]))?;
    assert_eq!(benefit.verdict, "COMPILED_MEMORY_BENEFIT");
    assert_eq!(regression.verdict, "MEMORY_COMPILATION_REGRESSION");
    assert_ne!(benefit.benchmark_blake3, regression.benchmark_blake3);

    // List order is not bound, even with a repeated arm.
    let mut rotated = fixture_arms();
    rotated.rotate_left(1);
    let rotated = receipt(&benchmark(rotated))?;
    assert_eq!(rotated.benchmark_blake3, fixture.benchmark_blake3);
    assert_eq!(rotated.receipt_blake3, fixture.receipt_blake3);
    let repeated = vec![
        metrics(memory_off, 10, 0),
        metrics(memory_off, 11, 0),
        metrics(compiled, 10, 1),
    ];
    let mut swapped = repeated.clone();
    swapped.swap(0, 1);
    assert_eq!(
        receipt(&benchmark(repeated))?.benchmark_blake3,
        receipt(&benchmark(swapped))?.benchmark_blake3
    );

    // Each protocol fact is bound on its own.
    let facts: [Edit; 5] = [
        |benchmark| benchmark.partitions_disjoint = false,
        |benchmark| benchmark.final_frozen_before_selection = false,
        |benchmark| benchmark.final_opened_after_gates = false,
        |benchmark| benchmark.matched_contract = false,
        |benchmark| benchmark.artifact_gates_passed = false,
    ];
    let mut identities = std::collections::BTreeSet::from([fixture.benchmark_blake3]);
    for edit in facts {
        let mut changed = benchmark(fixture_arms());
        edit(&mut changed);
        let changed = receipt(&changed)?;
        assert_eq!(changed.verdict, "MEMORY_BENEFIT_EVIDENCE_INVALID");
        assert!(identities.insert(changed.benchmark_blake3));
    }
    Ok(())
}

// The benchmark identity's exact framing: the family identities, the five
// protocol facts, the arm count, then each arm's length-prefixed label and
// fixed-width metrics, in arm order.
#[test]
fn receipt_hash_binds_the_benchmark_framing() -> Result<(), &'static str> {
    let mut arms = fixture_arms();
    arms.reverse();
    let receipt = neural_stream_memory_ir_shell::image::build(&two_item_plan()?, &benchmark(arms))
        .map_err(|_| "a benchmark must be receipted")?;

    let mut expected = blake3::Hasher::new();
    expected.update(b"neural-stream.image-benchmark.v1");
    for family in [90_u8, 91, 92] {
        expected.update(&[family; 32]);
    }
    expected.update(&[1, 1, 1, 1, 1]);
    expected.update(&3_u64.to_le_bytes());
    for (label, compiler_work) in [
        ("memory_off", 0_u64),
        ("raw_episode_baseline", 0),
        ("compiled_memory", 1),
    ] {
        expected.update(&(label.len() as u64).to_le_bytes());
        expected.update(label.as_bytes());
        expected.update(&10_u32.to_le_bytes());
        expected.update(&3_u32.to_le_bytes());
        expected.update(&20_u32.to_le_bytes());
        expected.update(&1_000_u32.to_le_bytes());
        expected.update(&500_u64.to_le_bytes());
        expected.update(&compiler_work.to_le_bytes());
        expected.update(&0_u32.to_le_bytes());
        expected.update(&0_u64.to_le_bytes());
        expected.update(&0_u32.to_le_bytes());
        expected.update(&[1]);
    }
    assert_eq!(
        receipt.benchmark_blake3,
        expected.finalize().to_hex().to_string()
    );
    Ok(())
}

// Each selected artifact's provenance is counted, so provenance cannot move
// between neighbouring artifacts. The two plans below come from the linker,
// with identities forged so that the encodings, uncounted, coincide: each
// content identity absorbs the length-prefixed use label and context tokens
// that follow it.
#[test]
fn selected_identity_counts_the_provenance_of_each_artifact() -> Result<(), &'static str> {
    let digest = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest;
    let provenance_a = [0x02_u8; 32];
    let provenance_b = [0xEE_u8; 32];
    let mut moved = [0xAB_u8; 32];
    moved[..8].copy_from_slice(&4_u64.to_le_bytes());
    moved[8..12].copy_from_slice(b"bet2");
    let mut label_and_tokens = [0_u8; 22];
    label_and_tokens[..8].copy_from_slice(&10_u64.to_le_bytes());
    label_and_tokens[8..18].copy_from_slice(b"experience");
    label_and_tokens[18..].copy_from_slice(&100_u32.to_le_bytes());
    let mut beta_content = [0x01_u8; 32];
    beta_content[..22].copy_from_slice(&label_and_tokens);
    let mut bet2_content = [0_u8; 32];
    bet2_content[..20].copy_from_slice(&moved[12..]);
    bet2_content[20..28].copy_from_slice(&4_u64.to_le_bytes());
    bet2_content[28..].copy_from_slice(b"beta");
    let mut prepended = [0x01_u8; 32];
    prepended[10..].copy_from_slice(&label_and_tokens);
    let experience = neural_stream_memory_ir_image_core::image::Use::Experience;

    let first = linked(vec![
        candidate(
            "alpha",
            identity(10),
            experience,
            900,
            vec![digest(provenance_a), digest(moved)],
        )?,
        candidate(
            "beta",
            digest(beta_content),
            experience,
            800,
            vec![digest(provenance_b)],
        )?,
    ])?;
    let second = linked(vec![
        candidate(
            "alpha",
            identity(10),
            experience,
            900,
            vec![digest(provenance_a)],
        )?,
        candidate(
            "bet2",
            digest(bet2_content),
            experience,
            800,
            vec![digest(prepended), digest(provenance_b)],
        )?,
    ])?;
    assert_ne!(first, second);
    let benchmark = benchmark(fixture_arms());
    let first = neural_stream_memory_ir_shell::image::build(&first, &benchmark)
        .map_err(|_| "the first plan must be receipted")?;
    let second = neural_stream_memory_ir_shell::image::build(&second, &benchmark)
        .map_err(|_| "the second plan must be receipted")?;
    assert_ne!(first.selected_blake3, second.selected_blake3);
    assert_ne!(first.receipt_blake3, second.receipt_blake3);
    Ok(())
}

// The selected identity's exact framing: the artifact count, then each
// artifact's length-prefixed identity, content identity, length-prefixed use
// class, context tokens, and provenance count and identities.
#[test]
fn receipt_hash_binds_the_selected_framing() -> Result<(), &'static str> {
    let receipt =
        neural_stream_memory_ir_shell::image::build(&two_item_plan()?, &benchmark(fixture_arms()))
            .map_err(|_| "a linker plan must be receipted")?;

    let mut expected = blake3::Hasher::new();
    expected.update(b"neural-stream.image-selected.v1");
    expected.update(&2_u64.to_le_bytes());
    for (artifact, content, use_class, provenance) in [
        ("alpha", 10_u8, "experience", 0x80_u8),
        ("beta", 20, "belief", 0x81),
    ] {
        expected.update(&(artifact.len() as u64).to_le_bytes());
        expected.update(artifact.as_bytes());
        expected.update(&[content; 32]);
        expected.update(&(use_class.len() as u64).to_le_bytes());
        expected.update(use_class.as_bytes());
        expected.update(&100_u32.to_le_bytes());
        expected.update(&1_u64.to_le_bytes());
        expected.update(&[provenance; 32]);
    }
    assert_eq!(
        receipt.selected_blake3,
        expected.finalize().to_hex().to_string()
    );
    Ok(())
}

// The receipt binds Belief and Experience membership, the session state, the
// principal and the Progress view, so linker plans that differ only there
// get receipts of their own.
#[test]
fn receipt_binds_view_membership_state_principal_and_progress() -> Result<(), &'static str> {
    type RequestEdit = fn(&mut neural_stream_memory_ir_image_core::image::Request);
    let benchmark = benchmark(fixture_arms());
    let base_plan = two_item_plan()?;
    let base = neural_stream_memory_ir_shell::image::build(&base_plan, &benchmark)
        .map_err(|_| "the base plan must be receipted")?;
    assert_eq!(base.state_blake3, "02".repeat(32));
    assert_eq!(base.principal_blake3, "05".repeat(32));

    // Swapped use classes move each artifact to the other view.
    let swapped_plan = linked(two_candidates(
        neural_stream_memory_ir_image_core::image::Use::Belief,
        neural_stream_memory_ir_image_core::image::Use::Experience,
    )?)?;
    assert_eq!(base_plan.views.belief[0].artifact_id.as_str(), "beta");
    assert_eq!(swapped_plan.views.belief[0].artifact_id.as_str(), "alpha");
    let swapped = neural_stream_memory_ir_shell::image::build(&swapped_plan, &benchmark)
        .map_err(|_| "the swapped plan must be receipted")?;
    let mut receipts = std::collections::BTreeSet::from([base.receipt_blake3]);
    assert!(receipts.insert(swapped.receipt_blake3));

    let edits: [(&str, RequestEdit); 7] = [
        ("session state", |request| {
            request.task.state_identity = identity(9);
        }),
        ("principal", |request| {
            request.principal_identity = identity(8);
            request.authority.principal_identity = identity(8);
        }),
        ("Progress identity", |request| {
            request.task.progress[0].identity = identity(7);
        }),
        ("Progress state", |request| {
            request.task.progress[0].state = text("other subgoal").expect("domain text");
        }),
        ("Progress completion", |request| {
            request.task.progress[0].complete = true;
        }),
        ("Progress provenance", |request| {
            request.task.progress[0].provenance = vec![identity(77)];
        }),
        ("Progress excluded by the view budget", |request| {
            let mut later = request.task.progress[0].clone();
            later.identity = identity(9);
            request.task.progress.push(later);
        }),
    ];
    for (name, edit) in edits {
        let mut changed = request(two_candidates(
            neural_stream_memory_ir_image_core::image::Use::Experience,
            neural_stream_memory_ir_image_core::image::Use::Belief,
        )?)?;
        edit(&mut changed);
        let plan = link(changed)?;
        assert_ne!(plan, base_plan, "{name}");
        let receipt = neural_stream_memory_ir_shell::image::build(&plan, &benchmark)
            .map_err(|_| "a changed plan must be receipted")?;
        assert!(receipts.insert(receipt.receipt_blake3), "{name}");
    }
    Ok(())
}

// The Progress view identity's exact framing: the item count, then each
// item's identity, length-prefixed state, completion byte, and provenance
// count and identities, then the excluded item count.
#[test]
fn receipt_hash_binds_the_progress_framing() -> Result<(), &'static str> {
    let receipt =
        neural_stream_memory_ir_shell::image::build(&two_item_plan()?, &benchmark(fixture_arms()))
            .map_err(|_| "a linker plan must be receipted")?;

    let state = "pending subgoal";
    let mut expected = blake3::Hasher::new();
    expected.update(b"neural-stream.image-progress.v1");
    expected.update(&1_u64.to_le_bytes());
    expected.update(&[3; 32]);
    expected.update(&(state.len() as u64).to_le_bytes());
    expected.update(state.as_bytes());
    expected.update(&[0]);
    expected.update(&1_u64.to_le_bytes());
    expected.update(&[4; 32]);
    expected.update(&0_u32.to_le_bytes());
    assert_eq!(
        receipt.progress_blake3,
        expected.finalize().to_hex().to_string()
    );
    Ok(())
}
