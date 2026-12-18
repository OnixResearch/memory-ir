// r[verify summary_zoom.lineage.complete_derived_lineage_is_available]
#[test]
fn incomplete_stored_manifest_rejects_without_indexing_missing_child() -> super::support::TestResult
{
    let request = super::support::request()?;
    let plan = neural_stream_memory_ir_query_core::query::plan(
        request.query,
        super::support::query_policy(),
    )
    .map_err(|_| "fixture query plan")?;
    let page = neural_stream_memory_ir_query_core::query::scan(&plan, super::support::records()?)
        .map_err(|_| "fixture scan")?;
    let mut candidate = neural_stream_memory_ir_core::summary_zoom::Candidate {
        generation: None,
        epoch: super::support::epoch(2),
        content: super::support::id(50),
        manifest: super::support::id(51),
        children: vec![super::support::id(52), super::support::id(53)],
        leaves: page
            .records
            .iter()
            .enumerate()
            .map(
                |(index, record)| neural_stream_memory_ir_core::summary_zoom::RawLeaf {
                    child: super::support::id(if index == 0 { 52 } else { 53 }),
                    source: record.content_identity,
                    start_bytes: 0,
                    end_bytes: 4,
                    chronology: record.valid_time.from.unwrap_or_default(),
                },
            )
            .collect(),
        from: 10,
        until: 10,
        compiler_version: super::support::id(54),
        compiler_config: super::support::id(55),
        policy: super::support::id(40),
        authority: super::support::id(56),
        tests: vec![super::support::id(57)],
        known_loss: "detail omitted".to_string(),
        uncertainty: "unverified source".to_string(),
    };
    assert!(neural_stream_memory_ir_core::summary_zoom::validate_structure(&candidate).is_ok());
    candidate.children.pop();
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::validate_structure(&candidate),
        Err(neural_stream_memory_ir_core::summary_zoom::Failure::Children),
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::validate(
            &candidate,
            neural_stream_memory_ir_core::summary_zoom::ProposedRole::Observation,
            &page,
            super::support::id(40),
            super::support::id(56),
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::Failure::FalseRole),
    );
    Ok(())
}

#[test]
fn checked_child_subset_never_fabricates_a_complete_source_page() -> super::support::TestResult {
    let request = super::support::request()?;
    let plan = neural_stream_memory_ir_query_core::query::plan(
        request.query,
        super::support::query_policy(),
    )
    .map_err(|_| "query plan")?;
    let page = neural_stream_memory_ir_query_core::query::scan(&plan, super::support::records()?)
        .map_err(|_| "source page")?;
    let first = page.records.first().ok_or("first record")?;
    let leaf = neural_stream_memory_ir_core::summary_zoom::RawLeaf {
        child: super::support::id(52),
        source: first.content_identity,
        start_bytes: 0,
        end_bytes: 4,
        chronology: first.valid_time.from.ok_or("valid time")?,
    };
    let candidate = neural_stream_memory_ir_core::summary_zoom::Candidate {
        epoch: page.binding.epoch,
        content: super::support::id(50),
        manifest: super::support::id(51),
        children: vec![leaf.child],
        leaves: vec![leaf.clone()],
        from: leaf.chronology,
        until: leaf.chronology,
        compiler_version: super::support::id(54),
        compiler_config: super::support::id(55),
        policy: page.binding.policy_identity,
        authority: super::support::id(56),
        tests: vec![super::support::id(57)],
        known_loss: "detail omitted".to_string(),
        uncertainty: "unverified source".to_string(),
        generation: None,
    };
    let bound = neural_stream_memory_ir_core::summary_zoom::SubsetAuthority {
        policy: candidate.policy,
        authority: candidate.authority,
    };
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::validate_subset(
            &candidate,
            neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
            &page,
            std::slice::from_ref(first),
            bound,
        ),
        Ok(())
    );
    // A subset cannot be validated when its candidate content identity is absent.
    let mut absent_content = candidate.clone();
    absent_content.content =
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::validate_subset(
            &absent_content,
            neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
            &page,
            std::slice::from_ref(first),
            bound,
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::Failure::MissingBinding)
    );
    assert_subset_page_boundaries(&candidate, &page, first, bound)?;
    assert_chronological_exclusion(&candidate, &page, first, bound)?;
    assert_subset_bindings_and_completeness(&candidate, &page, first, bound);
    Ok(())
}

fn assert_subset_bindings_and_completeness(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    page: &neural_stream_memory_ir_query_core::query::Page,
    first: &neural_stream_memory_ir_query_core::query::Record,
    bound: neural_stream_memory_ir_core::summary_zoom::SubsetAuthority,
) {
    use neural_stream_memory_ir_core::summary_zoom::{validate_subset, Failure, ProposedRole};

    let selected = std::slice::from_ref(first);
    assert_eq!(
        validate_subset(candidate, ProposedRole::Observation, page, selected, bound,),
        Err(Failure::FalseRole),
    );

    let mut incomplete = page.clone();
    incomplete.complete = false;
    assert_eq!(
        validate_subset(
            candidate,
            ProposedRole::DerivedCandidate,
            &incomplete,
            selected,
            bound
        ),
        Err(Failure::Children),
    );

    assert_eq!(
        validate_subset(candidate, ProposedRole::DerivedCandidate, page, &[], bound),
        Err(Failure::Children),
    );
    let mut truncated = page.clone();
    truncated.truncated = true;
    assert_eq!(
        validate_subset(
            candidate,
            ProposedRole::DerivedCandidate,
            &truncated,
            selected,
            bound
        ),
        Err(Failure::Children),
    );

    let mut foreign_epoch = candidate.clone();
    foreign_epoch.epoch = super::support::epoch(99);
    assert_eq!(
        validate_subset(
            &foreign_epoch,
            ProposedRole::DerivedCandidate,
            page,
            selected,
            bound
        ),
        Err(Failure::Children),
    );
    let mut foreign_policy = candidate.clone();
    foreign_policy.policy = super::support::id(99);
    assert_eq!(
        validate_subset(
            &foreign_policy,
            ProposedRole::DerivedCandidate,
            page,
            selected,
            bound
        ),
        Err(Failure::Children),
    );
    let mut foreign_authority = candidate.clone();
    foreign_authority.authority = super::support::id(99);
    assert_eq!(
        validate_subset(
            &foreign_authority,
            ProposedRole::DerivedCandidate,
            page,
            selected,
            bound,
        ),
        Err(Failure::Children),
    );

    let mut foreign_source = candidate.clone();
    foreign_source.leaves[0].source = super::support::id(99);
    assert_eq!(
        validate_subset(
            &foreign_source,
            ProposedRole::DerivedCandidate,
            page,
            selected,
            bound
        ),
        Err(Failure::Source),
    );
    let mut foreign_chronology = candidate.clone();
    foreign_chronology.leaves[0].chronology += 1;
    foreign_chronology.from = foreign_chronology.leaves[0].chronology;
    foreign_chronology.until = foreign_chronology.leaves[0].chronology;
    assert_eq!(
        validate_subset(
            &foreign_chronology,
            ProposedRole::DerivedCandidate,
            page,
            selected,
            bound,
        ),
        Err(Failure::Source),
    );

    let mut duplicate_selected = candidate.clone();
    let mut duplicate_leaf = duplicate_selected.leaves[0].clone();
    duplicate_leaf.child = super::support::id(98);
    duplicate_selected.children.push(duplicate_leaf.child);
    duplicate_selected.leaves.push(duplicate_leaf);
    assert_eq!(
        validate_subset(
            &duplicate_selected,
            ProposedRole::DerivedCandidate,
            page,
            &[first.clone(), first.clone()],
            bound,
        ),
        Err(Failure::Children),
    );
}

fn assert_subset_page_boundaries(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    page: &neural_stream_memory_ir_query_core::query::Page,
    first: &neural_stream_memory_ir_query_core::query::Record,
    bound: neural_stream_memory_ir_core::summary_zoom::SubsetAuthority,
) -> super::support::TestResult {
    let mut missing = (*page).clone();
    missing.records.remove(0);
    missing.eligible_items -= 1;
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::validate_subset(
            candidate,
            neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
            &missing,
            std::slice::from_ref(first),
            bound,
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::Failure::Children)
    );
    let mut hidden = (*page).clone();
    hidden
        .exclusions
        .push(neural_stream_memory_ir_query_core::query::Exclusion {
            artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse("hidden-source")
                .map_err(|_| "hidden artifact")?,
            reason: neural_stream_memory_ir_query_core::query::ExclusionReason::Sensitivity,
        });
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::validate_subset(
            candidate,
            neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
            &hidden,
            std::slice::from_ref(first),
            bound,
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::Failure::Children)
    );
    let extra = page.records.get(1).ok_or("second record")?;
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::validate_subset(
            candidate,
            neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
            page,
            &[first.clone(), extra.clone()],
            bound,
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::Failure::Children)
    );
    Ok(())
}

fn assert_chronological_exclusion(
    candidate: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    page: &neural_stream_memory_ir_query_core::query::Page,
    first: &neural_stream_memory_ir_query_core::query::Record,
    bound: neural_stream_memory_ir_core::summary_zoom::SubsetAuthority,
) -> super::support::TestResult {
    let mut chronologically_filtered = (*page).clone();
    chronologically_filtered.exclusions.push(
        neural_stream_memory_ir_query_core::query::Exclusion {
            artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse("later-source")
                .map_err(|_| "source artifact")?,
            reason: neural_stream_memory_ir_query_core::query::ExclusionReason::Time,
        },
    );
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::validate_subset(
            candidate,
            neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
            &chronologically_filtered,
            std::slice::from_ref(first),
            bound,
        ),
        Ok(())
    );

    // A complete cross-family scan may also exclude unrelated family rows.
    let mut family_filtered = (*page).clone();
    family_filtered
        .exclusions
        .push(neural_stream_memory_ir_query_core::query::Exclusion {
            artifact_id: neural_stream_memory_ir_contracts_core::ArtifactId::parse("other-family")
                .map_err(|_| "family exclusion artifact")?,
            reason: neural_stream_memory_ir_query_core::query::ExclusionReason::Family,
        });
    assert_eq!(
        neural_stream_memory_ir_core::summary_zoom::validate_subset(
            candidate,
            neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
            &family_filtered,
            std::slice::from_ref(first),
            bound,
        ),
        Ok(())
    );
    Ok(())
}

// The full-page lineage check refuses an empty child set, an incomplete page, a
// foreign policy or authority, and a leaf that does not describe its record.
#[test]
fn full_page_lineage_requires_complete_children_and_exact_bindings() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::{
        validate, Candidate, Failure, ProposedRole, RawLeaf,
    };

    let request = super::support::request()?;
    let plan = neural_stream_memory_ir_query_core::query::plan(
        request.query,
        super::support::query_policy(),
    )
    .map_err(|_| "fixture query plan")?;
    let page = neural_stream_memory_ir_query_core::query::scan(&plan, super::support::records()?)
        .map_err(|_| "fixture scan")?;
    let children: Vec<_> = (0..page.records.len())
        .map(|index| super::support::id(u8::try_from(60 + index).unwrap_or(60)))
        .collect();
    let leaves: Vec<_> = page
        .records
        .iter()
        .zip(&children)
        .map(|(record, child)| RawLeaf {
            child: *child,
            source: record.content_identity,
            start_bytes: 0,
            end_bytes: 4,
            chronology: record.valid_time.from.unwrap_or_default(),
        })
        .collect();
    let candidate = Candidate {
        epoch: page.binding.epoch,
        content: super::support::id(50),
        manifest: super::support::id(51),
        children: children.clone(),
        leaves: leaves.clone(),
        from: leaves
            .iter()
            .map(|leaf| leaf.chronology)
            .min()
            .unwrap_or_default(),
        until: leaves
            .iter()
            .map(|leaf| leaf.chronology)
            .max()
            .unwrap_or_default(),
        compiler_version: super::support::id(54),
        compiler_config: super::support::id(55),
        policy: page.binding.policy_identity,
        authority: super::support::id(56),
        tests: vec![super::support::id(57)],
        known_loss: "detail omitted".to_string(),
        uncertainty: "unverified source".to_string(),
        generation: None,
    };
    let policy = page.binding.policy_identity;
    let authority = super::support::id(56);
    assert_eq!(
        validate(
            &candidate,
            ProposedRole::DerivedCandidate,
            &page,
            policy,
            authority
        ),
        Ok(())
    );

    // A full-page lineage cannot bypass the candidate's non-absent identities.
    let mut absent_content = candidate.clone();
    absent_content.content =
        neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);
    assert_eq!(
        validate(
            &absent_content,
            ProposedRole::DerivedCandidate,
            &page,
            policy,
            authority
        ),
        Err(Failure::MissingBinding)
    );

    let mut childless = candidate.clone();
    childless.children.clear();
    assert_eq!(
        validate(
            &childless,
            ProposedRole::DerivedCandidate,
            &page,
            policy,
            authority
        ),
        Err(Failure::Children)
    );

    let mut partial_leaves = candidate.clone();
    partial_leaves.leaves.pop();
    partial_leaves.children.pop();
    partial_leaves.from = partial_leaves
        .leaves
        .iter()
        .map(|leaf| leaf.chronology)
        .min()
        .unwrap_or_default();
    partial_leaves.until = partial_leaves
        .leaves
        .iter()
        .map(|leaf| leaf.chronology)
        .max()
        .unwrap_or_default();
    assert_eq!(
        validate(
            &partial_leaves,
            ProposedRole::DerivedCandidate,
            &page,
            policy,
            authority
        ),
        Err(Failure::Children)
    );

    let mut truncated = page.clone();
    truncated.truncated = true;
    assert_eq!(
        validate(
            &candidate,
            ProposedRole::DerivedCandidate,
            &truncated,
            policy,
            authority
        ),
        Err(Failure::Children)
    );

    assert_eq!(
        validate(
            &candidate,
            ProposedRole::DerivedCandidate,
            &page,
            super::support::id(70),
            authority
        ),
        Err(Failure::MissingBinding)
    );
    assert_eq!(
        validate(
            &candidate,
            ProposedRole::DerivedCandidate,
            &page,
            policy,
            super::support::id(71)
        ),
        Err(Failure::MissingBinding)
    );

    let mut foreign_source = candidate.clone();
    foreign_source.leaves[0].source = super::support::id(72);
    assert_eq!(
        validate(
            &foreign_source,
            ProposedRole::DerivedCandidate,
            &page,
            policy,
            authority
        ),
        Err(Failure::Source)
    );
    let mut shifted_page = page.clone();
    shifted_page.records[0].valid_time.from = Some(9_999);
    assert_eq!(
        validate(
            &candidate,
            ProposedRole::DerivedCandidate,
            &shifted_page,
            policy,
            authority
        ),
        Err(Failure::Source)
    );
    Ok(())
}

// A complete derivation binds the page epoch, the reviewed policy and the current
// authority, and needs a complete untruncated page.
#[test]
fn lineage_bindings_and_page_completeness_are_load_bearing() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::{
        validate, Candidate, Failure, ProposedRole, RawLeaf,
    };

    let request = super::support::request()?;
    let plan = neural_stream_memory_ir_query_core::query::plan(
        request.query,
        super::support::query_policy(),
    )
    .map_err(|_| "query plan")?;
    let page = neural_stream_memory_ir_query_core::query::scan(&plan, super::support::records()?)
        .map_err(|_| "page")?;
    let leaves: Vec<RawLeaf> = page
        .records
        .iter()
        .enumerate()
        .map(|(index, record)| RawLeaf {
            child: super::support::id(52 + u8::try_from(index).unwrap_or(0)),
            source: record.content_identity,
            start_bytes: 0,
            end_bytes: 4,
            chronology: record.valid_time.from.unwrap_or_default(),
        })
        .collect();
    let candidate = Candidate {
        generation: None,
        epoch: page.binding.epoch,
        content: super::support::id(50),
        manifest: super::support::id(51),
        children: leaves.iter().map(|leaf| leaf.child).collect(),
        from: leaves
            .iter()
            .map(|leaf| leaf.chronology)
            .min()
            .unwrap_or_default(),
        until: leaves
            .iter()
            .map(|leaf| leaf.chronology)
            .max()
            .unwrap_or_default(),
        leaves,
        compiler_version: super::support::id(54),
        compiler_config: super::support::id(55),
        policy: super::support::id(40),
        authority: super::support::id(56),
        tests: vec![super::support::id(57)],
        known_loss: "detail omitted".to_string(),
        uncertainty: "unverified source".to_string(),
    };
    let policy = super::support::id(40);
    let authority = super::support::id(56);
    assert_eq!(
        validate(
            &candidate,
            ProposedRole::DerivedCandidate,
            &page,
            policy,
            authority,
        ),
        Ok(())
    );

    let mut foreign_epoch = candidate.clone();
    foreign_epoch.epoch = super::support::epoch(99);
    assert_eq!(
        validate(
            &foreign_epoch,
            ProposedRole::DerivedCandidate,
            &page,
            policy,
            authority
        ),
        Err(Failure::MissingBinding)
    );

    let mut foreign_policy = candidate.clone();
    foreign_policy.policy = super::support::id(41);
    assert_eq!(
        validate(
            &foreign_policy,
            ProposedRole::DerivedCandidate,
            &page,
            policy,
            authority
        ),
        Err(Failure::MissingBinding)
    );

    let mut foreign_authority = candidate.clone();
    foreign_authority.authority = super::support::id(58);
    assert_eq!(
        validate(
            &foreign_authority,
            ProposedRole::DerivedCandidate,
            &page,
            policy,
            authority
        ),
        Err(Failure::MissingBinding)
    );

    let mut incomplete = page.clone();
    incomplete.complete = false;
    assert_eq!(
        validate(
            &candidate,
            ProposedRole::DerivedCandidate,
            &incomplete,
            policy,
            authority
        ),
        Err(Failure::Children)
    );

    let mut truncated = page;
    truncated.truncated = true;
    assert_eq!(
        validate(
            &candidate,
            ProposedRole::DerivedCandidate,
            &truncated,
            policy,
            authority
        ),
        Err(Failure::Children)
    );
    Ok(())
}

fn valid_structure_candidate() -> neural_stream_memory_ir_core::summary_zoom::Candidate {
    use neural_stream_memory_ir_core::summary_zoom::{Candidate, RawLeaf};

    Candidate {
        generation: None,
        epoch: super::support::epoch(2),
        content: super::support::id(50),
        manifest: super::support::id(51),
        children: vec![super::support::id(52)],
        leaves: vec![RawLeaf {
            child: super::support::id(52),
            source: super::support::id(53),
            start_bytes: 0,
            end_bytes: 1,
            chronology: 10,
        }],
        from: 10,
        until: 10,
        compiler_version: super::support::id(54),
        compiler_config: super::support::id(55),
        policy: super::support::id(56),
        authority: super::support::id(57),
        tests: vec![super::support::id(58)],
        known_loss: "loss".to_string(),
        uncertainty: "uncertain".to_string(),
    }
}

// Every absent identity, empty collection, and out-of-range length is rejected.
#[test]
fn structure_rejects_absent_bindings_and_empty_or_oversized_collections() {
    use neural_stream_memory_ir_core::summary_zoom::{validate_structure, Failure};

    let absent = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);
    for field in 0..6 {
        let mut candidate = valid_structure_candidate();
        match field {
            0 => candidate.content = absent,
            1 => candidate.manifest = absent,
            2 => candidate.compiler_version = absent,
            3 => candidate.compiler_config = absent,
            4 => candidate.policy = absent,
            _ => candidate.authority = absent,
        }
        assert_eq!(validate_structure(&candidate), Err(Failure::MissingBinding));
    }

    let mut candidate = valid_structure_candidate();
    candidate.epoch = super::support::epoch(0);
    assert_eq!(validate_structure(&candidate), Err(Failure::MissingBinding));
    let mut candidate = valid_structure_candidate();
    candidate.leaves.clear();
    assert_eq!(validate_structure(&candidate), Err(Failure::MissingBinding));
    let mut candidate = valid_structure_candidate();
    candidate.tests.clear();
    assert_eq!(validate_structure(&candidate), Err(Failure::MissingBinding));

    let mut candidate = valid_structure_candidate();
    candidate.leaves = (0..65)
        .map(|index| {
            let mut leaf = candidate.leaves[0].clone();
            leaf.child = super::support::id(60 + index);
            leaf.chronology = i64::from(index);
            leaf
        })
        .collect();
    candidate.children = candidate.leaves.iter().map(|leaf| leaf.child).collect();
    candidate.from = 0;
    candidate.until = 64;
    assert_eq!(validate_structure(&candidate), Err(Failure::MissingBinding));

    let mut candidate = valid_structure_candidate();
    candidate.tests = (0..65)
        .map(|index| super::support::id(60 + index))
        .collect();
    assert_eq!(validate_structure(&candidate), Err(Failure::MissingBinding));

    let mut candidate = valid_structure_candidate();
    candidate.leaves = (0..64)
        .map(|index| {
            let mut leaf = candidate.leaves[0].clone();
            leaf.child = super::support::id(60 + index);
            leaf.chronology = i64::from(index);
            leaf
        })
        .collect();
    candidate.children = candidate.leaves.iter().map(|leaf| leaf.child).collect();
    candidate.from = 0;
    candidate.until = 63;
    assert_eq!(validate_structure(&candidate), Ok(()));
    let mut candidate = valid_structure_candidate();
    candidate.tests = (0..64)
        .map(|index| super::support::id(60 + index))
        .collect();
    assert_eq!(validate_structure(&candidate), Ok(()));
}

// Test identities are nonzero and strictly increasing, and descriptions are bounded.
#[test]
fn structure_rejects_bad_test_ids_order_and_bad_descriptions() {
    use neural_stream_memory_ir_core::summary_zoom::{validate_structure, Failure};

    let absent = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);
    let mut candidate = valid_structure_candidate();
    candidate.tests[0] = absent;
    assert_eq!(validate_structure(&candidate), Err(Failure::MissingBinding));

    let mut candidate = valid_structure_candidate();
    candidate.tests = vec![super::support::id(60), super::support::id(60)];
    assert_eq!(validate_structure(&candidate), Err(Failure::MissingBinding));
    let mut candidate = valid_structure_candidate();
    candidate.tests = vec![super::support::id(61), super::support::id(60)];
    assert_eq!(validate_structure(&candidate), Err(Failure::MissingBinding));

    for loss in [true, false] {
        let mut candidate = valid_structure_candidate();
        if loss {
            candidate.known_loss = " \t\n".to_string();
        } else {
            candidate.uncertainty = " \t\n".to_string();
        }
        assert_eq!(validate_structure(&candidate), Err(Failure::MissingBinding));
        let mut candidate = valid_structure_candidate();
        if loss {
            candidate.known_loss = "x".repeat(4_097);
        } else {
            candidate.uncertainty = "x".repeat(4_097);
        }
        assert_eq!(validate_structure(&candidate), Err(Failure::MissingBinding));
    }
    let mut candidate = valid_structure_candidate();
    candidate.known_loss = "x".repeat(4_096);
    assert_eq!(validate_structure(&candidate), Ok(()));
    let mut candidate = valid_structure_candidate();
    candidate.uncertainty = "x".repeat(4_096);
    assert_eq!(validate_structure(&candidate), Ok(()));
}

// Child membership, source presence, nonempty spans, and exact coverage are required.
#[test]
fn structure_rejects_invalid_child_source_span_and_coverage() {
    use neural_stream_memory_ir_core::summary_zoom::{validate_structure, Failure};

    let absent = neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);
    let mut candidate = valid_structure_candidate();
    candidate.children[0] = super::support::id(59);
    assert_eq!(validate_structure(&candidate), Err(Failure::Children));
    let mut candidate = valid_structure_candidate();
    candidate.children[0] = absent;
    candidate.leaves[0].child = absent;
    assert_eq!(validate_structure(&candidate), Err(Failure::Children));
    let mut candidate = valid_structure_candidate();
    candidate.leaves[0].source = absent;
    assert_eq!(validate_structure(&candidate), Err(Failure::Source));
    let mut candidate = valid_structure_candidate();
    candidate.leaves[0].start_bytes = 1;
    candidate.leaves[0].end_bytes = 1;
    assert_eq!(validate_structure(&candidate), Err(Failure::Source));
    let mut candidate = valid_structure_candidate();
    candidate.from = 9;
    assert_eq!(validate_structure(&candidate), Err(Failure::Coverage));
    let mut candidate = valid_structure_candidate();
    candidate.until = 11;
    assert_eq!(validate_structure(&candidate), Err(Failure::Coverage));

    let mut candidate = valid_structure_candidate();
    candidate.leaves.push(candidate.leaves[0].clone());
    candidate.children.push(candidate.children[0]);
    assert_eq!(validate_structure(&candidate), Err(Failure::Children));
}

// A checked subset follows page order: the same two sources selected in reverse
// order are not a subset of that page.
#[test]
fn a_checked_subset_follows_page_order() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::{
        validate_subset, Candidate, Failure, ProposedRole, RawLeaf, SubsetAuthority,
    };
    use neural_stream_memory_ir_query_core::query::Record;

    let request = super::support::request()?;
    let plan = neural_stream_memory_ir_query_core::query::plan(
        request.query,
        super::support::query_policy(),
    )
    .map_err(|_| "query plan")?;
    let page = neural_stream_memory_ir_query_core::query::scan(&plan, super::support::records()?)
        .map_err(|_| "source page")?;
    let first = page.records.first().ok_or("first record")?.clone();
    let second = page.records.get(1).ok_or("second record")?.clone();
    let candidate = |records: &[&Record]| -> Result<Candidate, &'static str> {
        let leaves: Vec<RawLeaf> = records
            .iter()
            .enumerate()
            .map(|(index, record)| {
                Ok(RawLeaf {
                    child: super::support::id(52 + u8::try_from(index).map_err(|_| "leaf index")?),
                    source: record.content_identity,
                    start_bytes: 0,
                    end_bytes: 4,
                    chronology: record.valid_time.from.ok_or("valid time")?,
                })
            })
            .collect::<Result<_, &'static str>>()?;
        Ok(Candidate {
            epoch: page.binding.epoch,
            content: super::support::id(50),
            manifest: super::support::id(51),
            children: leaves.iter().map(|leaf| leaf.child).collect(),
            from: leaves
                .iter()
                .map(|leaf| leaf.chronology)
                .min()
                .ok_or("from")?,
            until: leaves
                .iter()
                .map(|leaf| leaf.chronology)
                .max()
                .ok_or("until")?,
            leaves,
            compiler_version: super::support::id(54),
            compiler_config: super::support::id(55),
            policy: page.binding.policy_identity,
            authority: super::support::id(56),
            tests: vec![super::support::id(57)],
            known_loss: "detail omitted".to_string(),
            uncertainty: "unverified source".to_string(),
            generation: None,
        })
    };
    let bound = SubsetAuthority {
        policy: page.binding.policy_identity,
        authority: super::support::id(56),
    };
    assert_eq!(
        validate_subset(
            &candidate(&[&first, &second])?,
            ProposedRole::DerivedCandidate,
            &page,
            &[first.clone(), second.clone()],
            bound,
        ),
        Ok(())
    );
    assert_eq!(
        validate_subset(
            &candidate(&[&second, &first])?,
            ProposedRole::DerivedCandidate,
            &page,
            &[second, first],
            bound,
        ),
        Err(Failure::Children)
    );
    Ok(())
}

fn source_page() -> super::support::Fixture<neural_stream_memory_ir_query_core::query::Page> {
    let request = super::support::request()?;
    let plan = neural_stream_memory_ir_query_core::query::plan(
        request.query,
        super::support::query_policy(),
    )
    .map_err(|_| "query plan")?;
    neural_stream_memory_ir_query_core::query::scan(&plan, super::support::records()?)
        .map_err(|_| "source page")
}

fn page_rows(
    rows: &[(&str, u8)],
) -> super::support::Fixture<Vec<neural_stream_memory_ir_query_core::query::Record>> {
    rows.iter()
        .map(|(name, byte)| super::support::record(name, *byte))
        .collect()
}

fn covering(
    page: &neural_stream_memory_ir_query_core::query::Page,
    records: &[neural_stream_memory_ir_query_core::query::Record],
) -> super::support::Fixture<neural_stream_memory_ir_core::summary_zoom::Candidate> {
    use neural_stream_memory_ir_core::summary_zoom::{Candidate, RawLeaf};

    let leaves = records
        .iter()
        .enumerate()
        .map(|(index, record)| {
            Ok(RawLeaf {
                child: super::support::id(60 + u8::try_from(index).map_err(|_| "leaf index")?),
                source: record.content_identity,
                start_bytes: 0,
                end_bytes: 4,
                chronology: record.valid_time.from.ok_or("valid time")?,
            })
        })
        .collect::<super::support::Fixture<Vec<RawLeaf>>>()?;
    let from = leaves.iter().map(|leaf| leaf.chronology).min();
    let until = leaves.iter().map(|leaf| leaf.chronology).max();
    Ok(Candidate {
        epoch: page.binding.epoch,
        content: super::support::id(50),
        manifest: super::support::id(51),
        children: leaves.iter().map(|leaf| leaf.child).collect(),
        leaves,
        from: from.ok_or("from")?,
        until: until.ok_or("until")?,
        compiler_version: super::support::id(54),
        compiler_config: super::support::id(55),
        policy: page.binding.policy_identity,
        authority: super::support::id(56),
        tests: vec![super::support::id(57)],
        known_loss: "detail omitted".to_string(),
        uncertainty: "unverified source".to_string(),
        generation: None,
    })
}

// A full-page lineage accepts only the page the query producer emits: rows
// strictly ascending by content identity, then artifact ID, each artifact
// listed once. The producer's order with the same candidate shape passes.
#[test]
fn full_page_lineage_requires_the_canonical_page_order() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::{validate, Failure, ProposedRole};

    let canonical = source_page()?;
    let check = |rows: &[(&str, u8)]| -> super::support::Fixture<_> {
        let mut page = canonical.clone();
        page.records = page_rows(rows)?;
        page.eligible_items = u32::try_from(rows.len()).map_err(|_| "row count")?;
        Ok(validate(
            &covering(&page, &page.records)?,
            ProposedRole::DerivedCandidate,
            &page,
            page.binding.policy_identity,
            super::support::id(56),
        ))
    };
    // The producer orders by content identity first, then by artifact ID.
    for rows in [
        &[("source-a", 11), ("source-b", 12)][..],
        &[("source-b", 11), ("source-a", 12)][..],
        &[("source-a", 11), ("source-b", 11)][..],
    ] {
        assert_eq!(check(rows)?, Ok(()));
    }
    for rows in [
        // Reversed rows.
        &[("source-b", 12), ("source-a", 11)][..],
        // Equal content with artifact IDs reversed.
        &[("source-b", 11), ("source-a", 11)][..],
        // Rows out of order after the first pair.
        &[("source-a", 11), ("source-c", 13), ("source-b", 12)][..],
        // One row repeated exactly.
        &[("source-a", 11), ("source-a", 11)][..],
        // One artifact listed twice with different content, adjacent or not.
        &[("source-a", 11), ("source-a", 12)][..],
        &[("source-a", 11), ("source-b", 12), ("source-a", 13)][..],
    ] {
        assert_eq!(check(rows)?, Err(Failure::Children));
    }
    Ok(())
}

// A checked subset is selected from the page the query producer emits, so a
// reordered page, or one listing an artifact twice, is refused even when the
// offending rows are not selected. The producer's order with the same
// selection passes.
#[test]
fn subset_lineage_requires_the_canonical_page_order() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::{
        validate_subset, Failure, ProposedRole, SubsetAuthority,
    };

    let canonical = source_page()?;
    let bound = SubsetAuthority {
        policy: canonical.binding.policy_identity,
        authority: super::support::id(56),
    };
    let check = |rows: &[(&str, u8)], selected: &[(&str, u8)]| -> super::support::Fixture<_> {
        let mut page = canonical.clone();
        page.records = page_rows(rows)?;
        page.eligible_items = u32::try_from(rows.len()).map_err(|_| "row count")?;
        let selected = page_rows(selected)?;
        Ok(validate_subset(
            &covering(&page, &selected)?,
            ProposedRole::DerivedCandidate,
            &page,
            &selected,
            bound,
        ))
    };
    let first = &[("source-a", 11)][..];
    assert_eq!(
        check(
            &[("source-a", 11), ("source-b", 12), ("source-c", 13)],
            first
        )?,
        Ok(())
    );
    for (rows, selected) in [
        // Reversed rows, both selected in that order.
        (
            &[("source-b", 12), ("source-a", 11)][..],
            &[("source-b", 12), ("source-a", 11)][..],
        ),
        // Unselected rows out of order after the first pair.
        (
            &[("source-a", 11), ("source-c", 13), ("source-b", 12)][..],
            first,
        ),
        // An unselected row repeated exactly.
        (
            &[("source-a", 11), ("source-b", 12), ("source-b", 12)][..],
            first,
        ),
        // An unselected artifact listed twice with different content,
        // adjacent or not.
        (
            &[("source-a", 11), ("source-b", 12), ("source-b", 13)][..],
            first,
        ),
        (
            &[("source-b", 11), ("source-a", 12), ("source-b", 13)][..],
            &[("source-a", 12)][..],
        ),
    ] {
        assert_eq!(check(rows, selected)?, Err(Failure::Children));
    }
    Ok(())
}

// A lineage page must read as one scan of distinct records, as
// summary_zoom::complete requires of the pages it admits: its binding names no
// absent epoch, policy, filters or ordering identity, eligible items equal the
// returned records on the complete page, every record follows the page's prior
// boundary, which names both of its identities, its content identity not the
// absent one, or neither, and each exclusion names, once, an artifact the page
// does not return. Real first and continuation pages with exclusions pass.
#[test]
fn lineage_pages_must_be_internally_consistent() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::{
        validate, validate_subset, Failure, ProposedRole, SubsetAuthority,
    };
    use neural_stream_memory_ir_query_core::query::{
        plan, scan, Continuation, Exclusion, ExclusionReason, Page,
    };

    // Three scanned rows: source-a and source-b, and a Family exclusion.
    let request = super::support::request()?;
    let mut policy = super::support::query_policy();
    policy.max_scan_items = 3;
    let mut family = super::support::record("other-family", 13)?;
    family.family = neural_stream_memory_ir_contracts_core::contracts::ArtifactFamily::Evidence;
    let mut records = super::support::records()?;
    records.push(family);
    let first_plan = plan(request.query.clone(), policy).map_err(|_| "first plan")?;
    let first = scan(&first_plan, records.clone()).map_err(|_| "first page")?;
    let mut resumed = request.query;
    resumed.continuation = Some(Continuation {
        identity: super::support::id(70),
        epoch: first.binding.epoch,
        policy_identity: first.binding.policy_identity,
        filters_identity: first.binding.filters_identity,
        ordering_identity: first.binding.ordering_identity,
        last_content_identity: super::support::id(11),
        last_artifact_id: super::support::record("source-a", 11)?.artifact_id,
    });
    let next_plan = plan(resumed, policy).map_err(|_| "next plan")?;
    let next = scan(&next_plan, records).map_err(|_| "next page")?;
    assert_eq!(
        (
            first.records.len(),
            first.eligible_items,
            first.exclusions.len()
        ),
        (2, 2, 1)
    );
    assert_eq!(
        (
            next.records.len(),
            next.eligible_items,
            next.exclusions.len()
        ),
        (1, 1, 2)
    );

    // The candidate and the reviewed policy come from the real page, so a
    // forged binding identity is the page's only fault.
    let full = |page: &Page| -> super::support::Fixture<Result<(), Failure>> {
        Ok(validate(
            &covering(&first, &page.records)?,
            ProposedRole::DerivedCandidate,
            page,
            first.binding.policy_identity,
            super::support::id(56),
        ))
    };
    let bound = SubsetAuthority {
        policy: first.binding.policy_identity,
        authority: super::support::id(56),
    };
    let subset = |page: &Page| -> super::support::Fixture<Result<(), Failure>> {
        let selected = page.records.get(..1).ok_or("selected record")?;
        Ok(validate_subset(
            &covering(&first, selected)?,
            ProposedRole::DerivedCandidate,
            page,
            selected,
            bound,
        ))
    };
    assert_eq!(full(&first)?, Ok(()));
    assert_eq!(subset(&first)?, Ok(()));
    assert_eq!(full(&next)?, Ok(()));
    // A boundary naming both identities, before every record, is consistent.
    let mut bounded = first.clone();
    bounded.binding.boundary_content_identity = Some(super::support::id(10));
    bounded.binding.boundary_artifact_id =
        Some(super::support::record("source-0", 10)?.artifact_id);
    assert_eq!(full(&bounded)?, Ok(()));
    assert_eq!(subset(&bounded)?, Ok(()));

    let excluded = |name: &str, reason| -> super::support::Fixture<Exclusion> {
        Ok(Exclusion {
            artifact_id: super::support::record(name, 55)?.artifact_id,
            reason,
        })
    };
    let mut forged = Vec::new();
    for eligible_items in [3, 1] {
        let mut miscounted = first.clone();
        miscounted.eligible_items = eligible_items;
        forged.push(miscounted);
    }
    for exclusion in [
        first.exclusions[0].clone(),
        excluded("other-family", ExclusionReason::Time)?,
        excluded("source-a", ExclusionReason::Family)?,
        excluded("source-b", ExclusionReason::Family)?,
    ] {
        let mut doubled = first.clone();
        doubled.exclusions.push(exclusion);
        forged.push(doubled);
    }
    let mut content_only = first.clone();
    content_only.binding.boundary_content_identity = Some(super::support::id(10));
    forged.push(content_only);
    let mut artifact_only = first.clone();
    artifact_only.binding.boundary_artifact_id = bounded.binding.boundary_artifact_id.clone();
    forged.push(artifact_only);
    // Every record sorts after a boundary naming the absent content identity.
    let mut absent_boundary = bounded.clone();
    absent_boundary.binding.boundary_content_identity = Some(super::support::id(0));
    forged.push(absent_boundary);
    let mut absent_epoch = first.clone();
    absent_epoch.binding.epoch = super::support::epoch(0);
    forged.push(absent_epoch);
    let mut absent_policy = first.clone();
    absent_policy.binding.policy_identity = super::support::id(0);
    forged.push(absent_policy);
    let mut absent_filters = first.clone();
    absent_filters.binding.filters_identity = super::support::id(0);
    forged.push(absent_filters);
    let mut absent_ordering = first.clone();
    absent_ordering.binding.ordering_identity = super::support::id(0);
    forged.push(absent_ordering);
    // The continuation page also returning source-a, at its own boundary.
    let mut repeated = next.clone();
    repeated
        .records
        .insert(0, super::support::record("source-a", 11)?);
    repeated
        .exclusions
        .retain(|item| item.reason != ExclusionReason::PriorBoundary);
    repeated.eligible_items = 2;
    forged.push(repeated);
    for page in &forged {
        assert_eq!(full(page)?, Err(Failure::Children));
        assert_eq!(subset(page)?, Err(Failure::Children));
    }
    // A record before the boundary by content, though after it by artifact ID;
    // validate_subset already refuses the page's PriorBoundary exclusion.
    let mut earlier = next;
    earlier
        .records
        .insert(0, super::support::record("source-z", 10)?);
    earlier.eligible_items = 2;
    assert_eq!(full(&earlier)?, Err(Failure::Children));

    // A real continuation page returning a record with the boundary's content
    // identity and a later artifact ID passes.
    let mut same_content = super::support::record("source-a", 11)?;
    same_content.artifact_id = super::support::record("source-c", 11)?.artifact_id;
    let shared = scan(
        &next_plan,
        vec![super::support::record("source-a", 11)?, same_content],
    )
    .map_err(|_| "shared-content page")?;
    assert_eq!(
        shared
            .records
            .iter()
            .map(|record| record.artifact_id.as_str())
            .collect::<Vec<_>>(),
        ["source-c"]
    );
    assert_eq!(full(&shared)?, Ok(()));
    Ok(())
}

fn generated(
    mut candidate: neural_stream_memory_ir_core::summary_zoom::Candidate,
    artifacts: [&str; 2],
) -> neural_stream_memory_ir_core::summary_zoom::Candidate {
    use neural_stream_memory_ir_core::summary_zoom::generation::{
        Decoding, Framing, InputChild, Record, Template,
    };

    let raw = |leaf: u16| InputChild::Raw {
        artifact: artifacts[usize::from(leaf)].to_string(),
        leaf,
        recorded_minute: candidate.leaves[usize::from(leaf)].chronology,
        valid_minute: candidate.leaves[usize::from(leaf)].chronology,
    };
    let input_children = vec![raw(0), raw(1)];
    candidate.generation = Some(Record {
        repository_parent: super::support::epoch(30),
        input_manifest: super::support::id(31),
        input_manifest_bytes: b"manifest".to_vec(),
        input_children,
        raw_order: vec![0, 1],
        raw_artifacts: artifacts
            .iter()
            .map(|artifact| (*artifact).to_string())
            .collect(),
        template_identity: super::support::id(32),
        template: Template {
            framing: Framing::Verbatim,
            prefix: Vec::new(),
            separator: Vec::new(),
            suffix: Vec::new(),
        },
        input_identity: super::support::id(33),
        rendered_input: b"rendered".to_vec(),
        model_revision: super::support::id(34),
        decoding: Decoding {
            max_output_tokens: 1,
            temperature_ppm: 0,
            top_p_ppm: 0,
            top_k: 0,
            seed: 1,
        },
        output_identity: super::support::id(35),
        output: b"summary".to_vec(),
    });
    candidate
}

// Recorded generation evidence names exactly the page's, or the selected,
// source artifacts in query order: a roster naming other artifacts, or the
// same ones in another order, is a missing derivation binding. A candidate
// without generation evidence, or a length-prefixed record without a roster,
// has nothing to compare.
#[test]
fn generated_lineage_binds_its_raw_artifact_roster_to_the_records() -> super::support::TestResult {
    use neural_stream_memory_ir_core::summary_zoom::generation::Framing;
    use neural_stream_memory_ir_core::summary_zoom::{
        validate, validate_subset, Candidate, Failure, ProposedRole, SubsetAuthority,
    };

    let page = source_page()?;
    let bound = SubsetAuthority {
        policy: page.binding.policy_identity,
        authority: super::support::id(56),
    };
    let full = |candidate: &Candidate| {
        validate(
            candidate,
            ProposedRole::DerivedCandidate,
            &page,
            bound.policy,
            bound.authority,
        )
    };
    let whole = |candidate: &Candidate| {
        validate_subset(
            candidate,
            ProposedRole::DerivedCandidate,
            &page,
            &page.records,
            bound,
        )
    };
    let base = covering(&page, &page.records)?;
    let mut length_prefixed = generated(base.clone(), ["source-a", "source-b"]);
    if let Some(record) = length_prefixed.generation.as_mut() {
        record.template.framing = Framing::LengthPrefixed;
        record.input_children.clear();
        record.raw_order.clear();
        record.raw_artifacts.clear();
    }
    let bound_roster = generated(base.clone(), ["source-a", "source-b"]);
    for candidate in [&base, &length_prefixed, &bound_roster] {
        assert_eq!(full(candidate), Ok(()));
        assert_eq!(whole(candidate), Ok(()));
    }
    for roster in [
        ["forged-a", "forged-b"],
        ["source-b", "source-a"],
        ["source-a", "forged-b"],
    ] {
        let forged = generated(base.clone(), roster);
        assert_eq!(full(&forged), Err(Failure::MissingBinding));
        assert_eq!(whole(&forged), Err(Failure::MissingBinding));
    }

    // A subset roster names the selected records, not the whole page.
    let mut wide = page.clone();
    wide.records = page_rows(&[("source-a", 11), ("source-b", 12), ("source-c", 13)])?;
    wide.eligible_items = 3;
    let selected = page_rows(&[("source-a", 11), ("source-c", 13)])?;
    let picked = covering(&wide, &selected)?;
    let subset = |roster| {
        validate_subset(
            &generated(picked.clone(), roster),
            ProposedRole::DerivedCandidate,
            &wide,
            &selected,
            bound,
        )
    };
    assert_eq!(subset(["source-a", "source-c"]), Ok(()));
    assert_eq!(
        subset(["source-a", "source-b"]),
        Err(Failure::MissingBinding)
    );
    Ok(())
}

// Stored generation evidence must independently pass the generation validator.
#[test]
fn structure_validation_rejects_invalid_generation_evidence() {
    use neural_stream_memory_ir_core::summary_zoom::generation::{
        self, Decoding, Error, Framing, Record, Template,
    };
    use neural_stream_memory_ir_core::summary_zoom::{validate_structure, Failure};

    let mut record = Record {
        repository_parent: super::support::epoch(30),
        input_manifest: super::support::id(60),
        input_manifest_bytes: b"manifest".to_vec(),
        input_children: Vec::new(),
        raw_order: Vec::new(),
        raw_artifacts: Vec::new(),
        template_identity: super::support::id(61),
        template: Template {
            framing: Framing::LengthPrefixed,
            prefix: Vec::new(),
            separator: Vec::new(),
            suffix: Vec::new(),
        },
        input_identity: super::support::id(62),
        rendered_input: b"rendered".to_vec(),
        model_revision: super::support::id(63),
        decoding: Decoding {
            max_output_tokens: 1,
            temperature_ppm: 0,
            top_p_ppm: 0,
            top_k: 0,
            seed: 1,
        },
        output_identity: super::support::id(64),
        output: b"summary".to_vec(),
    };
    record.output.clear();
    let mut candidate = valid_structure_candidate();
    candidate.generation = Some(record.clone());

    assert_eq!(
        generation::validate(&candidate, &record),
        Err(Error::Bounds)
    );
    assert_eq!(validate_structure(&candidate), Err(Failure::MissingBinding));
}
