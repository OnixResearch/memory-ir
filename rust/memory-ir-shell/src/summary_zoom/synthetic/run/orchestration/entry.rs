use super::*;

pub(super) fn prior_observations(
    options: &Options,
    clock: &impl Fn() -> Result<u128, String>,
) -> Result<
    (
        Option<super::super::super::finalgate::Witness>,
        Option<super::super::super::finalgate::PartitionReport>,
    ),
    String,
> {
    let previous = final_witness(options, clock)?;
    let development = development_report(options, clock)?;
    Ok((previous, development))
}

fn final_witness(
    options: &Options,
    clock: &impl Fn() -> Result<u128, String>,
) -> Result<Option<super::super::super::finalgate::Witness>, String> {
    let previous = if options.partition == Partition::Final {
        if options.development_root.is_some() {
            return Err("final uses the independently witnessed development root".to_string());
        }
        let witness = options
            .final_witness
            .as_deref()
            .ok_or("final requires an independently witnessed selection gate")?;
        if witness
            != options
                .campaign_parent
                .join("selection-witness/selection-witness.json")
        {
            return Err("final witness path differs from supervised layout".to_string());
        }
        Some(super::super::super::finalgate::verify(witness, clock)?)
    } else {
        None
    };
    Ok(previous)
}

fn development_report(
    options: &Options,
    clock: &impl Fn() -> Result<u128, String>,
) -> Result<Option<super::super::super::finalgate::PartitionReport>, String> {
    match options.partition {
        Partition::Selection => selection_report(options, clock).map(Some),
        Partition::Development => development_without_witness(options).map_err(str::to_string),
        _ => Ok(None),
    }
}

const fn development_without_witness(
    options: &Options,
) -> Result<Option<super::super::super::finalgate::PartitionReport>, &'static str> {
    if options.final_witness.is_some() {
        return Err("development cannot consume a later witness");
    }
    if options.development_root.is_some() {
        return Err("development cannot consume a later witness");
    }
    Ok(None)
}

fn selection_report(
    options: &Options,
    clock: &impl Fn() -> Result<u128, String>,
) -> Result<super::super::super::finalgate::PartitionReport, String> {
    if options.final_witness.is_some() {
        return Err("selection cannot consume a final witness".to_string());
    }
    let root = options
        .development_root
        .as_deref()
        .ok_or("selection requires complete development observation")?;
    if root != options.campaign_parent.join("partition-development") {
        return Err("selection development path differs from supervised layout".to_string());
    }
    Ok(super::super::super::finalgate::report(root, Partition::Development, clock)?.0)
}

pub(super) fn startup_history(
    options: &Options,
    previous: Option<&super::super::super::finalgate::Witness>,
    development: Option<&super::super::super::finalgate::PartitionReport>,
) -> Result<(String, PathBuf, u128), String> {
    let source_commit = committed_source_revision()?;
    if previous.is_some_and(|witness| witness.source_commit != source_commit) {
        return Err("final source differs from witnessed selection".to_string());
    }
    let model_store = options
        .model_store
        .canonicalize()
        .map_err(|_| "private model store unavailable")?;
    if model_store != options.model_store {
        return Err("private model store path must be absolute and canonical".to_string());
    }
    let previous_startup = previous_startup(&model_store, previous, development)?;
    if previous_startup >= 720_000_000_000 {
        return Err("frozen campaign startup/import allowance exhausted".to_string());
    }
    Ok((source_commit, model_store, previous_startup))
}

fn previous_startup(
    model_store: &Path,
    previous: Option<&super::super::super::finalgate::Witness>,
    development: Option<&super::super::super::finalgate::PartitionReport>,
) -> Result<u128, String> {
    if let Some(witness) = previous {
        witness_startup(model_store, witness)
    } else if let Some(development) = development {
        selection_startup(model_store, development)
    } else {
        Ok(0)
    }
}

fn witness_startup(
    model_store: &Path,
    witness: &super::super::super::finalgate::Witness,
) -> Result<u128, String> {
    if model_store != witness.model_store {
        return Err("final model store or partition chronology differs from witness".to_string());
    }
    if witness.selection_completed_wall_unix_ns <= witness.development_completed_wall_unix_ns {
        return Err("final model store or partition chronology differs from witness".to_string());
    }
    witness
        .development_startup_ns
        .checked_add(witness.selection_startup_ns)
        .ok_or("startup accounting overflow".to_string())
}

fn selection_startup(
    model_store: &Path,
    development: &super::super::super::finalgate::PartitionReport,
) -> Result<u128, String> {
    if model_store != development.model_store {
        return Err("selection must reuse the observed development model store".to_string());
    }
    if development.completed_wall_unix_ns <= development.started_wall_unix_ns {
        return Err("selection must reuse the observed development model store".to_string());
    }
    Ok(development.startup_ns)
}

pub(super) fn frozen_cases(options: &Options) -> Result<(Vec<Case>, usize), String> {
    preflight(options.partition == Partition::Development)?;
    let cases =
        super::super::super::cases::load(&options.cohort, &options.protocol, options.partition)
            .map_err(|error| format!("frozen inputs invalid: {error}"))?;
    let mut stale_cases = cases
        .iter()
        .enumerate()
        .filter(|(_, case)| case.control.as_deref() == Some("stale_lineage"));
    let (stale_index, case) = stale_cases
        .next()
        .ok_or("v1.2 E0→E1 temporal host capability or frozen control absent")?;
    verify_frozen_stale(case, stale_cases.next().is_some())?;
    Ok((cases, stale_index))
}

fn verify_frozen_stale(case: &Case, has_duplicate: bool) -> Result<(), String> {
    verify_stale_chronology(case, has_duplicate)?;
    verify_stale_sources(case)?;
    if !super::super::super::authority::config(case, "E0")
        .is_ok_and(|config| Repository::temporal_capable(&config))
    {
        return Err("v1.2 E0→E1 temporal host capability or frozen control absent".to_string());
    }
    Ok(())
}

fn verify_stale_chronology(case: &Case, has_duplicate: bool) -> Result<(), String> {
    const MISSING: &str = "v1.2 E0→E1 temporal host capability or frozen control absent";
    if has_duplicate {
        return Err(MISSING.to_string());
    }
    if case.epoch != "E1" {
        return Err(MISSING.to_string());
    }
    if case.cutoff != 14 {
        return Err(MISSING.to_string());
    }
    if case.effective_minute != 15 {
        return Err(MISSING.to_string());
    }
    Ok(())
}

fn verify_stale_sources(case: &Case) -> Result<(), String> {
    const MISSING: &str = "v1.2 E0→E1 temporal host capability or frozen control absent";
    let predecessor = case.sources.get(2);
    let successor = case.sources.get(4);
    if !predecessor.is_some_and(|source| source.slot == 2 && source.recorded_minute == 3) {
        return Err(MISSING.to_string());
    }
    if !successor.is_some_and(|source| {
        source.slot == 4 && source.recorded_minute == 8 && source.replaces == [2]
    }) {
        return Err(MISSING.to_string());
    }
    Ok(())
}
