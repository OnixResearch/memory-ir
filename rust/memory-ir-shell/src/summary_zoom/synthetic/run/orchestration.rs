#[path = "orchestration/entry.rs"]
mod entry;
use entry::*;
#[path = "orchestration/campaign.rs"]
pub(in crate::summary_zoom::synthetic::run) mod campaign;

use super::*;

/// Execute one complete 108-arm partition only after the source, witness, and
/// independent resource guards permit model import and exact private store.
/// Any partial failure preserves already observed per-call/per-arm adverse data.
pub fn execute_partition(options: Options) -> Result<Report, String> {
    attest_active_scope(&options, None)?;
    validate_campaign_paths(&options)?;
    let inputs = campaign_inputs(&options)?;
    let campaign_directory = open_campaign(&options, &inputs)?;
    let running = prepare_started(&options, inputs, &campaign_directory)?;
    let mut report = running.report;
    campaign::execute_rows(
        Campaign {
            options: &options,
            directory: &campaign_directory,
            report: &mut report,
            owned: Some(running.owned),
            started: running.started,
        },
        &running.cases,
    )?;
    finish_report(&mut report, &campaign_directory)?;
    Ok(report)
}

fn open_campaign(options: &Options, inputs: &CampaignInputs) -> Result<File, String> {
    let campaign_directory = open_supervised_partition_root(options)?;
    record_open_campaign(
        &campaign_directory,
        options.partition,
        &inputs.source_commit,
    )?;
    probe(&options.private_root, &inputs.cases[inputs.stale_index])?;
    Ok(campaign_directory)
}

struct StartedCampaign {
    cases: Vec<Case>,
    report: Report,
    owned: super::super::model::Resident,
    started: MonotonicStamp,
}

fn prepare_started(
    options: &Options,
    inputs: CampaignInputs,
    campaign_directory: &File,
) -> Result<StartedCampaign, String> {
    if committed_source_revision()? != inputs.source_commit {
        return Err("synthetic source revision changed before model import".to_string());
    }
    let started_wall_unix_ns =
        campaign_clock(inputs.development.as_ref(), inputs.previous.as_ref())?;
    let started = super::super::clock::monotonic_now()?;
    attest_active_scope(options, None)?;
    let (owned, startup_ns) = start_model(
        options,
        campaign_directory,
        &inputs.model_store,
        inputs.previous_startup,
        &started,
    )?;
    let report = initial_report(ReportOpening {
        partition: options.partition,
        source_commit: inputs.source_commit,
        model_store: inputs.model_store,
        startup_ns,
        started_wall_unix_ns,
    })?;
    Ok(StartedCampaign {
        cases: inputs.cases,
        report,
        owned,
        started,
    })
}

struct CampaignInputs {
    previous: Option<super::super::finalgate::Witness>,
    development: Option<super::super::finalgate::PartitionReport>,
    source_commit: String,
    model_store: PathBuf,
    previous_startup: u128,
    cases: Vec<Case>,
    stale_index: usize,
}

fn campaign_inputs(options: &Options) -> Result<CampaignInputs, String> {
    let (previous, development) = prior_observations(options, &super::super::clock::wall_unix_ns)?;
    let (source_commit, model_store, previous_startup) =
        startup_history(options, previous.as_ref(), development.as_ref())?;
    let (cases, stale_index) = frozen_cases(options)?;
    Ok(CampaignInputs {
        previous,
        development,
        source_commit,
        model_store,
        previous_startup,
        cases,
        stale_index,
    })
}

struct ReportOpening {
    partition: Partition,
    source_commit: String,
    model_store: PathBuf,
    startup_ns: u128,
    started_wall_unix_ns: u128,
}

fn initial_report(opening: ReportOpening) -> Result<Report, String> {
    Ok(Report {
        partition: partition_label(opening.partition)?,
        source_commit: opening.source_commit,
        observed_rows: 0,
        evidence_invalid: false,
        safety_regression: false,
        charged_tokens: 0,
        model_store: opening.model_store,
        startup_ns: opening.startup_ns,
        started_wall_unix_ns: opening.started_wall_unix_ns,
        completed_wall_unix_ns: 0,
        rows: Vec::with_capacity(108),
    })
}

fn campaign_clock(
    development: Option<&super::super::finalgate::PartitionReport>,
    previous: Option<&super::super::finalgate::Witness>,
) -> Result<u128, String> {
    let started_wall_unix_ns = super::super::clock::wall_unix_ns()?;
    if development.is_some_and(|prior| prior.completed_wall_unix_ns >= started_wall_unix_ns) {
        return Err("partition launched before previous observed partition completed".to_string());
    }
    if previous.is_some_and(|prior| prior.selection_completed_wall_unix_ns >= started_wall_unix_ns)
    {
        return Err("partition launched before previous observed partition completed".to_string());
    }
    Ok(started_wall_unix_ns)
}

fn start_model(
    options: &Options,
    campaign_directory: &File,
    model_store: &Path,
    previous_startup: u128,
    started: &MonotonicStamp,
) -> Result<(super::super::model::Resident, u128), String> {
    let owned_start = super::super::model::Resident::new(
        &options.python,
        &options.sidecar,
        model_store,
        options.partition != Partition::Development,
    );
    let startup_elapsed = super::super::clock::elapsed_since(*started)?;
    let model = match owned_start {
        Ok(model) => model,
        Err(error) => return failed_model_start(campaign_directory, startup_elapsed, error),
    };
    checked_startup(model, campaign_directory, startup_elapsed, previous_startup)
}

fn failed_model_start(
    campaign_directory: &File,
    elapsed: std::time::Duration,
    error: crate::summary_zoom::lineage::Error,
) -> Result<(super::super::model::Resident, u128), String> {
    record_failed_start(
        campaign_directory,
        elapsed,
        "pinned backend/ready deadline failed",
    )?;
    Err(format!(
        "private pinned model startup denied: {error:?}; failed-start audit retained"
    ))
}

fn checked_startup(
    model: super::super::model::Resident,
    campaign_directory: &File,
    elapsed: std::time::Duration,
    previous_startup: u128,
) -> Result<(super::super::model::Resident, u128), String> {
    let startup_ns = elapsed.as_nanos();
    if startup_ns
        .checked_add(previous_startup)
        .is_some_and(|total| total <= 720_000_000_000)
    {
        return Ok((model, startup_ns));
    }
    drop(model);
    record_failed_start(campaign_directory, elapsed, "startup exceeded 12 minutes")?;
    Err("model startup exceeded 12 minutes; private failed-start audit retained".to_string())
}

struct Campaign<'a> {
    options: &'a Options,
    directory: &'a File,
    report: &'a mut Report,
    owned: Option<super::super::model::Resident>,
    started: MonotonicStamp,
}

fn finish_report(report: &mut Report, campaign_directory: &File) -> Result<(), String> {
    if report.observed_rows != 108 {
        report.evidence_invalid = true;
    }
    if committed_source_revision()? != report.source_commit {
        return Err("synthetic source revision changed during campaign".to_string());
    }
    report.completed_wall_unix_ns = super::super::clock::wall_unix_ns()?;
    if report.completed_wall_unix_ns <= report.started_wall_unix_ns {
        return Err("physical campaign wall clock reversed".to_string());
    }
    let bytes = serde_json::to_vec(&report).map_err(|_| "private report encoding failed")?;
    super::super::audit::write_private(campaign_directory, "partition-summary.json", &bytes)
        .map_err(|_| "private report publication/readback failed")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_drift_denied_before_backend_attempt() {
        let root = std::env::temp_dir().join(format!(
            "summary-zoom-source-gate-{}-{}",
            std::process::id(),
            super::super::super::clock::wall_unix_ns().expect("test wall clock"),
        ));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&root)
            .expect("private test root");
        let directory = File::open(&root).expect("private test descriptor");
        let options = Options {
            cohort: PathBuf::new(),
            protocol: PathBuf::new(),
            campaign_parent: root.join("unwrapped-parent"),
            private_root: root.clone(),
            model_store: root.join("absent-model-store"),
            python: root.join("absent-python"),
            sidecar: root.join("absent-sidecar"),
            partition: Partition::Development,
            final_witness: None,
            development_root: None,
        };
        let inputs = CampaignInputs {
            previous: None,
            development: None,
            source_commit: "unreviewed-source".to_string(),
            model_store: options.model_store.clone(),
            previous_startup: 0,
            cases: Vec::new(),
            stale_index: 0,
        };
        let result = prepare_started(&options, inputs, &directory);
        let has_attempted_start = root.join("failed-start.json").exists();
        drop(directory);
        std::fs::remove_dir_all(&root).expect("remove only private test root");
        assert!(result.is_err());
        assert!(!has_attempted_start);
    }
}
