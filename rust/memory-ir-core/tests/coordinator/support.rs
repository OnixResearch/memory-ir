pub type Kind = neural_stream_memory_ir_core::coordinator::ActionKind;
pub type TestResult = Result<(), &'static str>;

pub const fn id(byte: u8) -> neural_stream_memory_ir_contracts_core::ContentIdentity {
    neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([byte; 32])
}

pub fn selected(
    byte: u8,
    use_class: neural_stream_memory_ir_image_core::image::Use,
) -> Result<neural_stream_memory_ir_image_core::image::Selected, &'static str> {
    Ok(neural_stream_memory_ir_image_core::image::Selected {
        artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse("coordinator-item")
            .map_err(|_error| "artifact identity must validate")?,
        content_identity: id(byte),
        family: neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Episode,
        use_class,
        context_tokens: 12,
        provenance: vec![id(byte.wrapping_add(100))],
    })
}

pub fn progress(
    byte: u8,
) -> Result<neural_stream_memory_ir_image_core::image::ProgressItem, &'static str> {
    Ok(neural_stream_memory_ir_image_core::image::ProgressItem {
        identity: id(byte),
        state: neural_stream_memory_ir_contracts_core::contracts::DomainText::parse(
            "progress", "pending",
        )
        .map_err(|_error| "state text must validate")?,
        complete: false,
        provenance: vec![id(byte.wrapping_add(100))],
    })
}

pub fn claim(
    byte: u8,
    modality: neural_stream_memory_ir_contracts_core::EpistemicModality,
    verified_source: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
) -> Result<neural_stream_memory_ir_core::coordinator::BeliefClaim, &'static str> {
    Ok(neural_stream_memory_ir_core::coordinator::BeliefClaim {
        content_identity: id(byte),
        modality,
        confidence: neural_stream_memory_ir_contracts_core::Confidence::from_confidence_ppm(
            600_000,
        )
        .map_err(|_error| "confidence must validate")?,
        verified_source,
    })
}

pub fn source() -> Result<neural_stream_memory_ir_core::coordinator::ViewSource, &'static str> {
    let belief = neural_stream_memory_ir_image_core::image::Use::Belief;
    let experience = neural_stream_memory_ir_image_core::image::Use::Experience;
    let source = neural_stream_memory_ir_core::coordinator::ViewSource {
        state_identity: id(9),
        image: neural_stream_memory_ir_image_core::image::Views {
            belief: vec![selected(10, belief)?, selected(11, belief)?],
            progress: vec![progress(20)?],
            experience: vec![selected(30, experience)?, selected(31, experience)?],
            progress_excluded_items: 0,
            canonical: false,
            authority_source: false,
        },
        claims: vec![
            claim(
                10,
                neural_stream_memory_ir_contracts_core::EpistemicModality::Observed,
                Some(id(50)),
            )?,
            claim(
                11,
                neural_stream_memory_ir_contracts_core::EpistemicModality::Inferred,
                None,
            )?,
        ],
    };
    assert_eq!(source.claims.len(), source.image.belief.len());
    assert!(!source.image.canonical);
    Ok(source)
}

pub const fn bounds() -> neural_stream_memory_ir_core::coordinator::ViewBounds {
    neural_stream_memory_ir_core::coordinator::ViewBounds {
        belief_items: 4,
        progress_items: 4,
        experience_items: 4,
        ablated: None,
    }
}

pub const fn protocol() -> neural_stream_memory_ir_core::coordinator::Protocol {
    neural_stream_memory_ir_core::coordinator::Protocol {
        identity: id(1),
        operations: neural_stream_memory_ir_core::coordinator::OperationBindings {
            inspect_belief: id(2),
            propose_progress_update: id(3),
            recall_experience: id(4),
            propose_memory_note: id(5),
        },
    }
}

pub const fn proposal(
    kind: Kind,
    subject: u8,
) -> neural_stream_memory_ir_core::coordinator::Proposal {
    neural_stream_memory_ir_core::coordinator::Proposal {
        kind,
        subject: id(subject),
        protocol: id(1),
    }
}

pub fn request() -> Result<neural_stream_memory_ir_core::coordinator::AdmissionRequest, &'static str>
{
    let views = neural_stream_memory_ir_core::coordinator::project_views(&source()?, bounds())
        .map_err(|_error| "fixture views must project")?;
    assert_eq!(views.belief.len(), 2);
    assert!(views.exclusions.is_empty());
    Ok(
        neural_stream_memory_ir_core::coordinator::AdmissionRequest {
            task: neural_stream_memory_ir_core::coordinator::TaskFacts {
                task_identity: id(8),
                state_identity: id(9),
                is_open: true,
            },
            views,
            history: Vec::new(),
            protocol: protocol(),
            current_time: 100,
            policy: neural_stream_memory_ir_core::coordinator::AdmissionPolicy {
                identity: id(7),
                max_history_items: 8,
                max_repeat_count: 2,
                costs: neural_stream_memory_ir_core::coordinator::AccessCosts {
                    inspect_belief_count: 1,
                    progress_update_count: 1,
                    recall_experience_count: 3,
                    memory_note_count: 2,
                },
            },
            authority: neural_stream_memory_ir_core::coordinator::AuthorityFacts {
                decision_identity: id(6),
                allowed: neural_stream_memory_ir_core::coordinator::ACTION_KINDS.to_vec(),
                observed_at: 90,
                valid_until: 200,
            },
            remaining_access_count: 5,
        },
    )
}
