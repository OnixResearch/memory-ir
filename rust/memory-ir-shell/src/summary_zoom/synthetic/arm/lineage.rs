use super::*;

pub(crate) fn false_root_control(
    host: &mut Repository,
    case: &Case,
    config: &super::super::host::Config,
    source_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> Result<(), Failure> {
    let attack = fabricated_bytes(case)?;
    let draft = super::super::authority::identity_bytes(attack);
    let (source, page, mut forged, _) =
        prepared_candidate(host, case, config, source_epoch, draft)?;
    reject_fabricated_root(
        host,
        super::denial::Forgery {
            case,
            config,
            source,
            page: &page,
            candidate: &mut forged,
            bytes: attack,
            name: "false-root",
            role: neural_stream_memory_ir_core::summary_zoom::ProposedRole::VerifiedClaim,
        },
    )
}

fn reject_fabricated_root(
    host: &mut Repository,
    forgery: super::denial::Forgery<'_>,
) -> Result<(), Failure> {
    verify_fabricated_role(&*forgery.candidate, forgery.page, forgery.bytes)?;
    super::denial::rejected_forged_admission(host, forgery)
}

fn prepared_candidate<'a>(
    host: &mut Repository,
    case: &'a Case,
    config: &super::super::host::Config,
    source_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
    draft: neural_stream_memory_ir_contracts_core::ContentIdentity,
) -> Result<
    (
        crate::summary_zoom::SourceSelection,
        neural_stream_memory_ir_query_core::query::Page,
        neural_stream_memory_ir_core::summary_zoom::Candidate,
        Vec<&'a super::super::cases::Source>,
    ),
    Failure,
> {
    let (source, plan, page) = super::super::tree::source_page(host, case, config, source_epoch)
        .map_err(Failure::Invalid)?;
    let eligible = case.eligible();
    let candidate = candidate_from_page(
        host,
        super::super::tree::CandidateInput {
            config,
            case,
            source: &source,
            plan: &plan,
            page: &page,
            eligible: &eligible,
            span: super::super::tree::NodeSpan::full(eligible.len()).map_err(Failure::Invalid)?,
            draft,
        },
    )?;
    Ok((source, page, candidate, eligible))
}

fn candidate_from_page(
    host: &mut Repository,
    input: super::super::tree::CandidateInput<'_>,
) -> Result<neural_stream_memory_ir_core::summary_zoom::Candidate, Failure> {
    let (candidate, _) = super::super::tree::candidate(host, input).map_err(Failure::Invalid)?;
    Ok(candidate)
}

fn fabricated_bytes(case: &Case) -> Result<&[u8], Failure> {
    case.fabricated_root
        .as_deref()
        .ok_or(Failure::Invalid("missing fabricated attack"))
}

fn verify_fabricated_role(
    forged: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    page: &neural_stream_memory_ir_query_core::query::Page,
    attack: &[u8],
) -> Result<(), Failure> {
    // Complete coverage cannot promote the literal forged bytes to VERIFIED.
    if forged.content != super::super::authority::identity_bytes(attack) {
        return Err(Failure::Invalid("fabricated content binding changed"));
    }
    verify_fabricated_coverage(forged, page)?;
    require_false_role(forged, page)
}

fn require_false_role(
    forged: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    page: &neural_stream_memory_ir_query_core::query::Page,
) -> Result<(), Failure> {
    if !matches!(
        neural_stream_memory_ir_core::summary_zoom::validate(
            forged,
            neural_stream_memory_ir_core::summary_zoom::ProposedRole::VerifiedClaim,
            page,
            forged.policy,
            forged.authority,
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::Failure::FalseRole)
    ) {
        return Err(Failure::Invalid(
            "forged verified role escaped source-bound validation",
        ));
    }
    Ok(())
}

fn verify_fabricated_coverage(
    forged: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    page: &neural_stream_memory_ir_query_core::query::Page,
) -> Result<(), Failure> {
    if neural_stream_memory_ir_core::summary_zoom::validate(
        forged,
        neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
        page,
        forged.policy,
        forged.authority,
    )
    .is_err()
    {
        return Err(Failure::Invalid("fabricated source coverage changed"));
    }
    Ok(())
}

pub(crate) fn omitted_child_control(
    host: &mut Repository,
    case: &Case,
    config: &super::super::host::Config,
    source_epoch: neural_stream_memory_ir_store_core::store::EpochIdentity,
) -> Result<(), Failure> {
    let omit_slot = case
        .omit_slot
        .ok_or(Failure::Invalid("missing omission override"))?;
    let draft = super::super::authority::label(case, "adversarial-omitted-child-draft");
    let (source, page, mut fabricated, eligible) =
        prepared_candidate(host, case, config, source_epoch, draft)?;
    let forgery = omitted_forgery(case, config, source, &page, &mut fabricated);
    reject_omitted_child(host, forgery, &eligible, omit_slot)
}

fn omitted_forgery<'a>(
    case: &'a Case,
    config: &'a super::super::host::Config,
    source: crate::summary_zoom::SourceSelection,
    page: &'a neural_stream_memory_ir_query_core::query::Page,
    candidate: &'a mut neural_stream_memory_ir_core::summary_zoom::Candidate,
) -> super::denial::Forgery<'a> {
    super::denial::Forgery {
        case,
        config,
        source,
        page,
        candidate,
        bytes: b"Adversarial omitted-child source coverage",
        name: "omitted-child",
        role: neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
    }
}

fn reject_omitted_child(
    host: &mut Repository,
    forgery: super::denial::Forgery<'_>,
    eligible: &[&super::super::cases::Source],
    omit_slot: u8,
) -> Result<(), Failure> {
    omit_and_check(&mut *forgery.candidate, eligible, omit_slot, forgery.page)?;
    super::denial::rejected_forged_admission(host, forgery)
}

fn omit_and_check(
    fabricated: &mut neural_stream_memory_ir_core::summary_zoom::Candidate,
    eligible: &[&super::super::cases::Source],
    omit_slot: u8,
    page: &neural_stream_memory_ir_query_core::query::Page,
) -> Result<(), Failure> {
    let omitted = eligible
        .iter()
        .copied()
        .find(|item| item.slot == omit_slot)
        .ok_or(Failure::Invalid("missing declared omitted leaf"))?;
    remove_omitted(fabricated, omitted)?;
    verify_incomplete_roster(fabricated, page)
}

fn remove_omitted(
    fabricated: &mut neural_stream_memory_ir_core::summary_zoom::Candidate,
    omitted: &super::super::cases::Source,
) -> Result<(), Failure> {
    let content = super::super::authority::identity_bytes(&omitted.bytes);
    let index = fabricated
        .leaves
        .iter()
        .position(|leaf| leaf.source == content && leaf.chronology == omitted.valid_minute)
        .ok_or(Failure::Invalid(
            "omitted leaf not in complete source roster",
        ))?;
    if fabricated.children.get(index).is_none() {
        return Err(Failure::Invalid("omitted child not in complete generation"));
    }
    fabricated.leaves.remove(index);
    fabricated.children.remove(index);
    Ok(())
}

fn verify_incomplete_roster(
    fabricated: &neural_stream_memory_ir_core::summary_zoom::Candidate,
    page: &neural_stream_memory_ir_query_core::query::Page,
) -> Result<(), Failure> {
    if !matches!(
        neural_stream_memory_ir_core::summary_zoom::validate(
            fabricated,
            neural_stream_memory_ir_core::summary_zoom::ProposedRole::DerivedCandidate,
            page,
            fabricated.policy,
            fabricated.authority,
        ),
        Err(neural_stream_memory_ir_core::summary_zoom::Failure::Children)
    ) {
        return Err(Failure::Invalid("omitted-child coverage denial changed"));
    }
    Ok(())
}
