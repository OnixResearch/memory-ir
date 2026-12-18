//! Replay comparison over two complete executions of one artifact set.

const TENSOR: &str =
    "NEURAL_SCALAR_TENSOR_V1\nbinary64-decimal\nshape=2\nweight,bias\n0.125\n-0.0625\n";

/// Frozen rows of one pilot section, or their answers, as the producer
/// writes them.
fn section(label: &str, rows: &[super::Retained], is_answer: bool) -> String {
    let mut text = String::new();
    for row in rows {
        let value = if row.positive_label { "1.0" } else { "0.0" };
        let (family, offset) = (row.family, row.offset.items());
        if is_answer {
            text.push_str(&format!("{label} {family} {offset} {value}\n"));
        } else {
            text.push_str(&format!(
                "{label} {family} {offset} {} {value}\n",
                row.scalar
            ));
        }
    }
    text
}

/// One complete synthetic artifact set in a fresh temporary directory.
fn artifacts() -> super::super::Artifacts {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let directory = std::env::temp_dir().join(format!(
        "memory-ir-materialization-replay-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let output = directory.join("output");
    std::fs::create_dir_all(&output).expect("test directory");
    let mut transcript =
        String::from("NEURAL_SCALAR_TRANSCRIPT_V1\ncompleted=1\nsteps=200\nsamples=32\nrate=0.4\n");
    for ordinal in 0..200 {
        transcript.push_str(&format!("{ordinal} 0.25 0.0\n"));
    }
    let corpus = neural_stream_memory_ir_core::materialization::evaluation::training_corpus();
    let mut pilot = String::from("NEURAL_SCALAR_PILOT_V1\n");
    pilot.push_str(&section("training", &corpus, false));
    let cohorts: Vec<(&str, Vec<super::CohortRow>)> = super::super::report::PARTITIONS
        .iter()
        .map(|(label, partition)| {
            let cohort = neural_stream_memory_ir_core::materialization::evaluation::frozen_cohort(
                *partition,
            )
            .expect("frozen cohort");
            (*label, cohort.rows().to_vec())
        })
        .collect();
    for (label, rows) in &cohorts {
        pilot.push_str(&section(label, rows, false));
    }
    pilot.push_str("NEAREST\n");
    for (label, rows) in &cohorts {
        pilot.push_str(&section(label, rows, true));
    }
    pilot.push_str(&format!(
        "tensor-bytes {}\ntranscript-bytes {}\n",
        TENSOR.len(),
        transcript.len()
    ));
    pilot.push_str("SCALAR_PILOT_WRITTEN execution_authentication=external promotion=denied\n");
    let artifacts = super::super::Artifacts {
        pilot: directory.join("pilot.txt"),
        tensor: directory.join("tensor.txt"),
        transcript: directory.join("transcript.txt"),
        output,
    };
    std::fs::write(&artifacts.pilot, pilot).expect("pilot");
    std::fs::write(&artifacts.tensor, TENSOR).expect("tensor");
    std::fs::write(&artifacts.transcript, transcript).expect("transcript");
    artifacts
}

#[test]
fn replay_compares_every_observed_row_and_both_runs_controls() {
    let artifacts = artifacts();
    let first = super::build(&artifacts).expect("first execution");
    let replayed = super::report(first.clone(), &first);
    assert!(replayed.replay.is_repeatable);
    assert!(replayed.all_passed);
    // A replay that observed other bytes or other rows is not identical,
    // even when every arm, benefit, base and training row matches.
    let mut changes = vec![first.clone(); 7];
    changes[0].dataset.identity = "0".repeat(64);
    changes[1].products[0].identity = "0".repeat(64);
    changes[2].interference.base_answers_unchanged = false;
    changes[3].privacy.unretained_answers = 1;
    changes[4].cost.arm_evaluations += 1;
    changes[5].fallback.authority_checks += 1;
    changes[6].verdict = if first.verdict == super::Verdict::AdapterRejected {
        super::Verdict::AdapterBenefit
    } else {
        super::Verdict::AdapterRejected
    };
    for (index, other) in changes.iter().enumerate() {
        let report = super::report(first.clone(), other);
        assert!(!report.replay.is_repeatable, "{index}");
        assert!(report.all_passed, "{index}");
    }
    // A corruption or control row that failed only in the replay fails the
    // campaign, although the report shows the first run's rows.
    for is_corruption in [true, false] {
        let mut failed = first.clone();
        if is_corruption {
            failed.corruption[0].is_passed = false;
        } else {
            failed.controls[0].is_passed = false;
        }
        let report = super::report(first.clone(), &failed);
        assert!(!report.replay.is_repeatable, "{is_corruption}");
        assert!(!report.all_passed, "{is_corruption}");
    }
    let directory = artifacts.output.parent().expect("test directory");
    std::fs::remove_dir_all(directory).expect("cleanup");
}
