pub type TestResult = Result<(), &'static str>;

pub const fn identity(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

pub fn text(
    value: &str,
) -> Result<neural_stream_memory_ir_contracts_core::contracts::DomainText, &'static str> {
    neural_stream_memory_ir_contracts_core::contracts::DomainText::parse("fixture", value)
        .map_err(|_| "text must validate")
}

pub const fn policy() -> neural_stream_memory_ir_image_core::image::Policy {
    neural_stream_memory_ir_image_core::image::Policy {
        identity: identity(40),
        ordering_identity: identity(41),
        max_candidates: 32,
        max_authority_scopes: 4,
        max_dependencies: 8,
        max_provenance: 8,
        minimum_relevance_ppm: 100,
        derive_views: true,
    }
}

pub fn candidate(
    name: &str,
    content_byte: u8,
    use_class: neural_stream_memory_ir_image_core::image::Use,
    relevance_ppm: u32,
) -> Result<neural_stream_memory_ir_image_core::image::Candidate, &'static str> {
    Ok(neural_stream_memory_ir_image_core::image::Candidate {
        artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse(name)
            .map_err(|_| "artifact id must validate")?,
        content_identity: identity(content_byte),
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
        topic_identity: identity(content_byte.saturating_add(100)),
        relevance_ppm,
        context_tokens: 100,
        dependencies: Vec::new(),
        provenance: vec![identity(content_byte.saturating_add(150))],
    })
}

pub fn request() -> Result<neural_stream_memory_ir_image_core::image::Request, &'static str> {
    let scope = text("task:image")?;
    let candidates = candidates(&scope)?;
    let result = neural_stream_memory_ir_image_core::image::Request {
        task: neural_stream_memory_ir_image_core::image::TaskState {
            task_identity: identity(1),
            state_identity: identity(2),
            scope: scope.clone(),
            progress: vec![
                neural_stream_memory_ir_image_core::image::ProgressItem {
                    identity: identity(3),
                    state: text("pending subgoal")?,
                    complete: false,
                    provenance: vec![identity(4)],
                },
                neural_stream_memory_ir_image_core::image::ProgressItem {
                    identity: identity(5),
                    state: text("second subgoal")?,
                    complete: false,
                    provenance: vec![identity(6)],
                },
            ],
        },
        principal_identity: identity(7),
        authority: neural_stream_memory_ir_image_core::image::AuthorityFacts {
            decision_identity: identity(8),
            principal_identity: identity(7),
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
            context_tokens: 400,
            belief_items: 2,
            experience_items: 2,
            progress_items: 1,
        },
        policy_identity: identity(40),
    };
    debug_assert_eq!(result.candidates.len(), 11);
    debug_assert_eq!(result.task.progress.len(), 2);
    Ok(result)
}

fn candidates(
    scope: &neural_stream_memory_ir_contracts_core::contracts::DomainText,
) -> Result<Vec<neural_stream_memory_ir_image_core::image::Candidate>, &'static str> {
    let mut values = invalid_candidates(scope)?;
    values.extend(valid_candidates()?);
    debug_assert_eq!(values.len(), 11);
    debug_assert!(values.iter().any(|item| !item.dependencies.is_empty()));
    Ok(values)
}

fn valid_candidates(
) -> Result<Vec<neural_stream_memory_ir_image_core::image::Candidate>, &'static str> {
    let mut dependency = candidate(
        "dependency",
        10,
        neural_stream_memory_ir_image_core::image::Use::Experience,
        300,
    )?;
    dependency.family = neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence;
    let mut rule = candidate(
        "rule",
        20,
        neural_stream_memory_ir_image_core::image::Use::Experience,
        900,
    )?;
    rule.family = neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::SymbolicRule;
    rule.dependencies.push(dependency.artifact_id.clone());
    let mut exact = candidate(
        "exact",
        30,
        neural_stream_memory_ir_image_core::image::Use::Constraint,
        800,
    )?;
    exact.topic_identity = identity(90);
    let mut parametric = candidate(
        "parametric",
        31,
        neural_stream_memory_ir_image_core::image::Use::Parametric,
        1_000_000,
    )?;
    parametric.topic_identity = identity(90);
    let belief = candidate(
        "belief",
        40,
        neural_stream_memory_ir_image_core::image::Use::Belief,
        700,
    )?;
    let values = vec![belief, dependency, exact, rule, parametric];
    debug_assert_eq!(values.len(), 5);
    debug_assert!(values.iter().any(|item| !item.dependencies.is_empty()));
    Ok(values)
}

fn invalid_candidates(
    scope: &neural_stream_memory_ir_contracts_core::contracts::DomainText,
) -> Result<Vec<neural_stream_memory_ir_image_core::image::Candidate>, &'static str> {
    let mut retracted = candidate(
        "retracted",
        50,
        neural_stream_memory_ir_image_core::image::Use::Experience,
        1_000_000,
    )?;
    retracted.status = neural_stream_memory_ir_contracts_core::ArtifactStatus::Retracted;
    let mut unresolved = candidate(
        "unresolved",
        51,
        neural_stream_memory_ir_image_core::image::Use::Belief,
        950_000,
    )?;
    unresolved.conflict = neural_stream_memory_ir_image_core::image::ConflictState::Unresolved;
    let mut unauthorized = candidate(
        "unauthorized",
        52,
        neural_stream_memory_ir_image_core::image::Use::Experience,
        950_000,
    )?;
    unauthorized.use_authorized = false;
    let mut expired = candidate(
        "expired",
        53,
        neural_stream_memory_ir_image_core::image::Use::Experience,
        950_000,
    )?;
    expired.valid_time.until = Some(100);
    let mut restricted = candidate(
        "restricted",
        54,
        neural_stream_memory_ir_image_core::image::Use::Experience,
        950_000,
    )?;
    restricted.sensitivity = neural_stream_memory_ir_contracts_core::Sensitivity::Restricted;
    let mut low = candidate(
        "low",
        55,
        neural_stream_memory_ir_image_core::image::Use::Experience,
        99,
    )?;
    low.scope = scope.clone();
    let values = vec![
        retracted,
        unresolved,
        unauthorized,
        expired,
        restricted,
        low,
    ];
    debug_assert_eq!(values.len(), 6);
    debug_assert!(values.iter().all(|item| item.provenance.len() == 1));
    Ok(values)
}
