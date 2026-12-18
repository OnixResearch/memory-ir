type Reason = neural_stream_memory_ir_core::coordinator::ExclusionReason;
type View = neural_stream_memory_ir_core::coordinator::ViewKind;

#[test]
fn inferred_belief_without_verified_source_stays_candidate() -> crate::support::TestResult {
    let views = neural_stream_memory_ir_core::coordinator::project_views(
        &crate::support::source()?,
        crate::support::bounds(),
    )
    .map_err(|_error| "views must project")?;
    let standings: Vec<_> = views.belief.iter().map(|entry| entry.standing).collect();
    assert_eq!(
        standings,
        [
            neural_stream_memory_ir_core::coordinator::Standing::Verified,
            neural_stream_memory_ir_core::coordinator::Standing::Candidate,
        ]
    );
    let inferred = views.belief.get(1).ok_or("inferred belief must render")?;
    assert_eq!(inferred.confidence.confidence_ppm(), 600_000);
    assert_eq!(inferred.provenance, [crate::support::id(111)]);
    assert!(!views.is_canonical);
    assert!(!views.has_authority);
    assert!(views.exclusions.is_empty());
    Ok(())
}

#[test]
fn bounds_ablation_and_missing_facts_become_explicit_exclusions() -> crate::support::TestResult {
    let mut source = crate::support::source()?;
    source.claims.pop();
    source.image.progress.push(crate::support::progress(21)?);
    if let Some(progress) = source.image.progress.last_mut() {
        progress.provenance.clear();
    }
    let bounds = neural_stream_memory_ir_core::coordinator::ViewBounds {
        experience_items: 1,
        ablated: None,
        ..crate::support::bounds()
    };
    let views = neural_stream_memory_ir_core::coordinator::project_views(&source, bounds)
        .map_err(|_error| "views must project")?;
    let reasons: Vec<_> = views
        .exclusions
        .iter()
        .map(|item| (item.view, item.reason))
        .collect();
    assert_eq!(
        reasons,
        [
            (View::Belief, Reason::MissingClaim),
            (View::Progress, Reason::MissingProvenance),
            (View::Experience, Reason::Budget),
        ]
    );
    assert_eq!(views.belief.len(), 1);
    assert_eq!(views.experience.len(), 1);
    let ablated = neural_stream_memory_ir_core::coordinator::ViewBounds {
        ablated: Some(View::Experience),
        ..crate::support::bounds()
    };
    let without = neural_stream_memory_ir_core::coordinator::project_views(
        &crate::support::source()?,
        ablated,
    )
    .map_err(|_error| "ablated views must project")?;
    assert!(without.experience.is_empty());
    assert!(without
        .exclusions
        .iter()
        .all(|item| item.view == View::Experience && item.reason == Reason::Ablated));
    Ok(())
}

#[test]
fn canonical_sources_and_oversized_bounds_are_rejected() -> crate::support::TestResult {
    let mut canonical = crate::support::source()?;
    canonical.image.canonical = true;
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::project_views(
            &canonical,
            crate::support::bounds()
        ),
        Err(neural_stream_memory_ir_core::coordinator::Error::CanonicalSource)
    );
    let mut authority_source = crate::support::source()?;
    authority_source.image.authority_source = true;
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::project_views(
            &authority_source,
            crate::support::bounds()
        ),
        Err(neural_stream_memory_ir_core::coordinator::Error::CanonicalSource)
    );
    let oversized = neural_stream_memory_ir_core::coordinator::ViewBounds {
        belief_items: 65,
        ..crate::support::bounds()
    };
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::project_views(
            &crate::support::source()?,
            oversized
        ),
        Err(neural_stream_memory_ir_core::coordinator::Error::InvalidBounds)
    );
    assert!(neural_stream_memory_ir_core::coordinator::project_views(
        &crate::support::source()?,
        neural_stream_memory_ir_core::coordinator::ViewBounds {
            belief_items: 64,
            ..crate::support::bounds()
        }
    )
    .is_ok());
    Ok(())
}

// A verified modality alone is not a verified standing: the source must be bound,
// and a bound source under an unverified modality is still a candidate.
#[test]
fn verified_modality_without_a_bound_source_stays_candidate() -> crate::support::TestResult {
    use neural_stream_memory_ir_contracts_core::EpistemicModality;
    use neural_stream_memory_ir_core::coordinator::{standing, Standing};

    for modality in [EpistemicModality::Observed, EpistemicModality::Verified] {
        assert_eq!(
            standing(&crate::support::claim(120, modality, None)?),
            Standing::Candidate
        );
        assert_eq!(
            standing(&crate::support::claim(
                121,
                modality,
                Some(crate::support::id(0))
            )?),
            Standing::Candidate
        );
        assert_eq!(
            standing(&crate::support::claim(
                122,
                modality,
                Some(crate::support::id(50))
            )?),
            Standing::Verified
        );
    }
    for modality in [
        EpistemicModality::Asserted,
        EpistemicModality::Inferred,
        EpistemicModality::Hypothesized,
    ] {
        assert_eq!(
            standing(&crate::support::claim(
                123,
                modality,
                Some(crate::support::id(50))
            )?),
            Standing::Candidate
        );
    }
    Ok(())
}

// A projection needs a bound source state identity.
#[test]
fn a_source_with_the_absent_state_identity_projects_nothing() -> crate::support::TestResult {
    let mut source = crate::support::source()?;
    source.state_identity = crate::support::id(0);
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::project_views(&source, crate::support::bounds()),
        Err(neural_stream_memory_ir_core::coordinator::Error::MissingIdentity)
    );
    Ok(())
}

// Each view is bounded by its own declared limit, not another view's.
#[test]
fn each_view_uses_its_own_item_bound() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::coordinator::{project_views, ExclusionReason, ViewBounds};

    let bounds = ViewBounds {
        belief_items: 1,
        progress_items: 0,
        experience_items: 2,
        ablated: None,
    };
    let views =
        project_views(&crate::support::source()?, bounds).map_err(|_error| "views must project")?;
    assert_eq!(views.belief.len(), 1);
    assert_eq!(views.progress.len(), 0);
    assert_eq!(views.experience.len(), 2);
    let budget = |view| {
        views
            .exclusions
            .iter()
            .filter(|item| item.view == view && item.reason == ExclusionReason::Budget)
            .count()
    };
    assert_eq!(
        budget(neural_stream_memory_ir_core::coordinator::ViewKind::Belief),
        1
    );
    assert_eq!(
        budget(neural_stream_memory_ir_core::coordinator::ViewKind::Progress),
        1
    );
    assert_eq!(
        budget(neural_stream_memory_ir_core::coordinator::ViewKind::Experience),
        0
    );
    Ok(())
}

// Claims are keyed by content identity: a repeat with identical facts changes
// nothing, while two claims that differ in any fact are refused in either
// order, so list order never chooses a standing.
#[test]
fn conflicting_claims_for_one_identity_are_refused_in_either_order() -> crate::support::TestResult {
    use neural_stream_memory_ir_contracts_core::EpistemicModality;
    use neural_stream_memory_ir_core::coordinator::{project_views, Error};

    let bounds = crate::support::bounds();
    let observed = crate::support::claim(
        11,
        EpistemicModality::Observed,
        Some(crate::support::id(51)),
    )?;
    let mut inferred_first = crate::support::source()?;
    inferred_first.claims.push(observed);
    assert_eq!(
        project_views(&inferred_first, bounds),
        Err(Error::ConflictingClaim)
    );
    let mut observed_first = crate::support::source()?;
    observed_first.claims.insert(1, observed);
    assert_eq!(
        project_views(&observed_first, bounds),
        Err(Error::ConflictingClaim)
    );

    let mut other_source = crate::support::source()?;
    other_source.claims.push(crate::support::claim(
        10,
        EpistemicModality::Observed,
        Some(crate::support::id(52)),
    )?);
    assert_eq!(
        project_views(&other_source, bounds),
        Err(Error::ConflictingClaim)
    );
    let mut other_confidence = crate::support::source()?;
    let mut doubted = other_confidence.claims[0];
    doubted.confidence =
        neural_stream_memory_ir_contracts_core::Confidence::from_confidence_ppm(100_000)
            .map_err(|_error| "confidence must validate")?;
    other_confidence.claims.push(doubted);
    assert_eq!(
        project_views(&other_confidence, bounds),
        Err(Error::ConflictingClaim)
    );
    let mut unlisted = crate::support::source()?;
    unlisted.claims.push(crate::support::claim(
        99,
        EpistemicModality::Observed,
        None,
    )?);
    unlisted.claims.push(crate::support::claim(
        99,
        EpistemicModality::Inferred,
        None,
    )?);
    assert_eq!(
        project_views(&unlisted, bounds),
        Err(Error::ConflictingClaim)
    );

    let single = project_views(&crate::support::source()?, bounds)
        .map_err(|_error| "the fixture must project")?;
    let mut repeated = crate::support::source()?;
    let inferred = repeated.claims[1];
    repeated.claims.push(inferred);
    assert_eq!(project_views(&repeated, bounds), Ok(single));
    Ok(())
}

// The absent digest names no item and no provenance: a source that lists it
// anywhere projects nothing, even in an ablated view or past a view's bound.
#[test]
fn a_source_item_naming_the_absent_identity_projects_nothing() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::coordinator::{project_views, Error, ViewBounds};

    let bounds = crate::support::bounds();
    let absent = crate::support::id(0);
    let mut belief = crate::support::source()?;
    belief.image.belief[1].content_identity = absent;
    assert_eq!(project_views(&belief, bounds), Err(Error::MissingIdentity));
    let mut progress = crate::support::source()?;
    progress.image.progress[0].identity = absent;
    assert_eq!(
        project_views(&progress, bounds),
        Err(Error::MissingIdentity)
    );
    let mut experience = crate::support::source()?;
    experience.image.experience[0].content_identity = absent;
    assert_eq!(
        project_views(&experience, bounds),
        Err(Error::MissingIdentity)
    );
    let mut belief_provenance = crate::support::source()?;
    belief_provenance.image.belief[0].provenance = vec![absent];
    assert_eq!(
        project_views(&belief_provenance, bounds),
        Err(Error::MissingIdentity)
    );
    let mut progress_provenance = crate::support::source()?;
    progress_provenance.image.progress[0]
        .provenance
        .push(absent);
    assert_eq!(
        project_views(&progress_provenance, bounds),
        Err(Error::MissingIdentity)
    );
    let mut experience_provenance = crate::support::source()?;
    experience_provenance.image.experience[1].provenance = vec![absent];
    assert_eq!(
        project_views(&experience_provenance, bounds),
        Err(Error::MissingIdentity)
    );

    let ablated = ViewBounds {
        ablated: Some(View::Belief),
        ..bounds
    };
    assert_eq!(project_views(&belief, ablated), Err(Error::MissingIdentity));
    let one_experience = ViewBounds {
        experience_items: 1,
        ..bounds
    };
    let mut past_bound = crate::support::source()?;
    past_bound.image.experience[1].content_identity = absent;
    assert_eq!(
        project_views(&past_bound, one_experience),
        Err(Error::MissingIdentity)
    );
    assert!(project_views(&crate::support::source()?, ablated).is_ok());
    assert!(project_views(&crate::support::source()?, one_experience).is_ok());
    Ok(())
}

// Each item lists its provenance identities once, as the linker requires: a
// repeat within one item, adjacent or not, projects nothing, even for an item
// that is ablated, past its view's bound, or without a claim. The same
// identity may still back several items.
#[test]
fn a_provenance_identity_repeated_within_one_item_projects_nothing() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::coordinator::{project_views, Error, ViewBounds};

    let bounds = crate::support::bounds();
    let id = crate::support::id;
    let patterns = |own: u8, other: u8| {
        [
            vec![id(own), id(own)],
            vec![id(own), id(other), id(own)],
            vec![id(own), id(other), id(other)],
        ]
    };
    for provenance in patterns(110, 150) {
        let mut belief = crate::support::source()?;
        belief.image.belief[0].provenance = provenance;
        assert_eq!(
            project_views(&belief, bounds),
            Err(Error::DuplicateProvenance)
        );
    }
    for provenance in patterns(120, 160) {
        let mut progress = crate::support::source()?;
        progress.image.progress[0].provenance = provenance;
        assert_eq!(
            project_views(&progress, bounds),
            Err(Error::DuplicateProvenance)
        );
    }
    for provenance in patterns(130, 170) {
        let mut experience = crate::support::source()?;
        experience.image.experience[0].provenance = provenance;
        assert_eq!(
            project_views(&experience, bounds),
            Err(Error::DuplicateProvenance)
        );
    }

    let ablated = ViewBounds {
        ablated: Some(View::Belief),
        ..bounds
    };
    let mut ablated_repeat = crate::support::source()?;
    ablated_repeat.image.belief[1].provenance = vec![id(111), id(111)];
    assert_eq!(
        project_views(&ablated_repeat, ablated),
        Err(Error::DuplicateProvenance)
    );
    let one_experience = ViewBounds {
        experience_items: 1,
        ..bounds
    };
    let mut past_bound = crate::support::source()?;
    past_bound.image.experience[1].provenance = vec![id(131), id(131)];
    assert_eq!(
        project_views(&past_bound, one_experience),
        Err(Error::DuplicateProvenance)
    );
    let mut unclaimed = ablated_repeat.clone();
    unclaimed.claims.pop();
    assert_eq!(
        project_views(&unclaimed, bounds),
        Err(Error::DuplicateProvenance)
    );
    // An absent identity is reported before the repetition it also forms.
    let mut absent_repeat = crate::support::source()?;
    absent_repeat.image.progress[0].provenance = vec![id(0), id(0)];
    assert_eq!(
        project_views(&absent_repeat, bounds),
        Err(Error::MissingIdentity)
    );

    let mut distinct = crate::support::source()?;
    distinct.image.belief[0].provenance = vec![id(110), id(150)];
    distinct.image.belief[1].provenance = vec![id(111), id(150)];
    distinct.image.progress[0].provenance = vec![id(120), id(160)];
    distinct.image.experience[0].provenance = vec![id(130), id(170)];
    let views =
        project_views(&distinct, bounds).map_err(|_error| "distinct provenance must project")?;
    assert_eq!(views.belief[0].provenance, [id(110), id(150)]);
    assert_eq!(views.belief[1].provenance, [id(111), id(150)]);
    assert_eq!(views.progress[0].provenance, [id(120), id(160)]);
    assert_eq!(views.experience[0].provenance, [id(130), id(170)]);
    assert!(project_views(&distinct, ablated).is_ok());
    assert!(project_views(&distinct, one_experience).is_ok());
    Ok(())
}

// The linker files every non-Experience item under Belief and lists each
// Progress identity once: an item filed under the other view, or a repeated
// Progress identity, identical or not, is not a linker view.
#[test]
fn misplaced_items_and_repeated_progress_project_nothing() -> crate::support::TestResult {
    use neural_stream_memory_ir_contracts_core::EpistemicModality;
    use neural_stream_memory_ir_core::coordinator::{project_views, Error, ViewBounds};
    use neural_stream_memory_ir_image_core::image::Use;

    let bounds = crate::support::bounds();
    for use_class in [Use::Belief, Use::Constraint, Use::Parametric] {
        let mut misplaced = crate::support::source()?;
        misplaced
            .image
            .experience
            .push(crate::support::selected(12, use_class)?);
        assert_eq!(project_views(&misplaced, bounds), Err(Error::MisplacedItem));
    }
    let mut misplaced = crate::support::source()?;
    misplaced
        .image
        .belief
        .push(crate::support::selected(32, Use::Experience)?);
    misplaced.claims.push(crate::support::claim(
        32,
        EpistemicModality::Observed,
        None,
    )?);
    assert_eq!(project_views(&misplaced, bounds), Err(Error::MisplacedItem));
    let mut filed = crate::support::source()?;
    for (byte, use_class) in [(12, Use::Constraint), (13, Use::Parametric)] {
        filed
            .image
            .belief
            .push(crate::support::selected(byte, use_class)?);
        filed.claims.push(crate::support::claim(
            byte,
            EpistemicModality::Observed,
            None,
        )?);
    }
    let views = project_views(&filed, bounds).map_err(|_error| "filed items must project")?;
    assert_eq!(views.belief.len(), 4);

    let mut completed = crate::support::progress(20)?;
    completed.complete = true;
    let one_progress = ViewBounds {
        progress_items: 1,
        ..bounds
    };
    for second in [completed, crate::support::progress(20)?] {
        let mut repeated = crate::support::source()?;
        repeated.image.progress.push(second);
        assert_eq!(
            project_views(&repeated, bounds),
            Err(Error::DuplicateProgress)
        );
        assert_eq!(
            project_views(&repeated, one_progress),
            Err(Error::DuplicateProgress)
        );
        repeated.image.progress.reverse();
        assert_eq!(
            project_views(&repeated, one_progress),
            Err(Error::DuplicateProgress)
        );
    }
    // An absent identity is reported before the repetition it also forms.
    let mut absent_repeat = crate::support::source()?;
    absent_repeat.image.progress[0].identity = crate::support::id(0);
    let absent_copy = absent_repeat.image.progress[0].clone();
    absent_repeat.image.progress.push(absent_copy);
    assert_eq!(
        project_views(&absent_repeat, bounds),
        Err(Error::MissingIdentity)
    );
    let mut distinct = crate::support::source()?;
    distinct.image.progress.push(crate::support::progress(21)?);
    let mut apart = distinct.clone();
    apart.image.progress.push(crate::support::progress(20)?);
    assert_eq!(project_views(&apart, bounds), Err(Error::DuplicateProgress));
    let views =
        project_views(&distinct, bounds).map_err(|_error| "distinct progress must project")?;
    assert_eq!(views.progress.len(), 2);
    Ok(())
}

// Views retain exclusions: Progress items the linker already excluded by its
// view budget stay counted after projection, beside this projection's own
// exclusions and whatever it keeps or ablates.
#[test]
fn the_linker_progress_exclusion_count_survives_projection() -> crate::support::TestResult {
    use neural_stream_memory_ir_core::coordinator::{project_views, ViewBounds};

    let mut source = crate::support::source()?;
    source.image.progress_excluded_items = 3;
    let views =
        project_views(&source, crate::support::bounds()).map_err(|_error| "views must project")?;
    assert_eq!(views.linker_progress_excluded_items, 3);
    assert_eq!(views.progress.len(), 1);
    assert!(views.exclusions.is_empty());
    let ablated = ViewBounds {
        ablated: Some(View::Progress),
        ..crate::support::bounds()
    };
    let without = project_views(&source, ablated).map_err(|_error| "views must project")?;
    assert_eq!(without.linker_progress_excluded_items, 3);
    assert!(without.progress.is_empty());
    let fixture = project_views(&crate::support::source()?, crate::support::bounds())
        .map_err(|_error| "views must project")?;
    assert_eq!(fixture.linker_progress_excluded_items, 0);
    Ok(())
}
