type Verdict = neural_stream_memory_ir_core::coordinator::ProgressVerdict;
type Rejection = neural_stream_memory_ir_core::coordinator::ProgressRejection;
type Source = neural_stream_memory_ir_core::coordinator::MeasurementSource;

const fn signal() -> neural_stream_memory_ir_core::coordinator::ProgressDeclaration {
    neural_stream_memory_ir_core::coordinator::ProgressDeclaration::Signal(
        neural_stream_memory_ir_core::coordinator::ProgressSignal {
            history: crate::support::id(60),
            metric: crate::support::id(61),
            before_model: crate::support::id(62),
            after_model: crate::support::id(63),
            observation_path: crate::support::id(64),
            budget_count: 8,
            noise_margin_ppm: 10_000,
        },
    )
}

const fn measurement(
    model: u8,
    score_ppm: u32,
) -> neural_stream_memory_ir_core::coordinator::Measurement {
    neural_stream_memory_ir_core::coordinator::Measurement {
        history: crate::support::id(60),
        metric: crate::support::id(61),
        model: crate::support::id(model),
        observation_path: crate::support::id(64),
        source: Source::External,
        score_ppm,
        surprise_ppm: 0,
        measurement_count: 4,
    }
}

struct Scores {
    before_ppm: u32,
    after_ppm: u32,
}

fn assess(scores: Scores) -> Verdict {
    neural_stream_memory_ir_core::coordinator::assess_progress(
        &signal(),
        &neural_stream_memory_ir_core::coordinator::Comparison {
            before: measurement(62, scores.before_ppm),
            after: measurement(63, scores.after_ppm),
        },
    )
}

#[test]
fn measured_improvement_and_unchanged_replay_are_distinguished() {
    assert_eq!(
        assess(Scores {
            before_ppm: 700_000,
            after_ppm: 760_000,
        }),
        Verdict::Improved { gain_ppm: 60_000 }
    );
    assert_eq!(
        assess(Scores {
            before_ppm: 700_000,
            after_ppm: 700_000,
        }),
        Verdict::NoChange
    );
}

#[test]
fn persistent_noise_stays_surprising_without_gain() {
    let mut comparison = neural_stream_memory_ir_core::coordinator::Comparison {
        before: measurement(62, 700_000),
        after: measurement(63, 704_000),
    };
    comparison.before.surprise_ppm = 900_000;
    comparison.after.surprise_ppm = 950_000;
    let verdict =
        neural_stream_memory_ir_core::coordinator::assess_progress(&signal(), &comparison);
    assert_eq!(verdict, Verdict::Rejected(Rejection::NoImprovement));
    assert_eq!(
        assess(Scores {
            before_ppm: 700_000,
            after_ppm: 650_000,
        }),
        Verdict::Rejected(Rejection::NoImprovement)
    );
}

#[test]
fn changed_histories_self_reports_and_exclusions_earn_no_gain() {
    let assess_with = |comparison| {
        neural_stream_memory_ir_core::coordinator::assess_progress(&signal(), &comparison)
    };
    let base = neural_stream_memory_ir_core::coordinator::Comparison {
        before: measurement(62, 700_000),
        after: measurement(63, 900_000),
    };
    let mut changed = base;
    changed.after.history = crate::support::id(65);
    assert_eq!(
        assess_with(changed),
        Verdict::Rejected(Rejection::ChangedHistory)
    );
    let mut metric = base;
    metric.before.metric = crate::support::id(66);
    assert_eq!(
        assess_with(metric),
        Verdict::Rejected(Rejection::ChangedMetric)
    );
    let mut reported = base;
    reported.after.source = Source::ModelReport;
    assert_eq!(
        assess_with(reported),
        Verdict::Rejected(Rejection::UnsupportedReport)
    );
    let mut expensive = base;
    expensive.after.measurement_count = 5;
    assert_eq!(
        assess_with(expensive),
        Verdict::Rejected(Rejection::OverBudget)
    );
    // The budget covers both measurements together, whichever one is larger.
    let mut expensive_before = base;
    expensive_before.before.measurement_count = 5;
    assert_eq!(
        assess_with(expensive_before),
        Verdict::Rejected(Rejection::OverBudget)
    );
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::assess_progress(
            &neural_stream_memory_ir_core::coordinator::ProgressDeclaration::Excluded,
            &base
        ),
        Verdict::Rejected(Rejection::Excluded)
    );
}

// A gain that lands exactly on the declared noise margin is still noise.
#[test]
fn a_gain_at_the_noise_margin_is_not_progress() {
    assert_eq!(
        assess(Scores {
            before_ppm: 700_000,
            after_ppm: 710_000,
        }),
        Verdict::Rejected(Rejection::NoImprovement)
    );
}

// A progress claim is bound to the declared models and observation path; a
// measurement taken elsewhere cannot stand in for the declared comparison.
#[test]
fn progress_requires_the_declared_models_and_observation_path() {
    let mut substituted_path = super::progress::measurement(62, 700_000);
    substituted_path.observation_path = crate::support::id(65);
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::assess_progress(
            &signal(),
            &neural_stream_memory_ir_core::coordinator::Comparison {
                before: substituted_path,
                after: super::progress::measurement(63, 760_000),
            },
        ),
        Verdict::Rejected(Rejection::ObservationMismatch)
    );
    let mut substituted_model = super::progress::measurement(64, 700_000);
    substituted_model.model = crate::support::id(64);
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::assess_progress(
            &signal(),
            &neural_stream_memory_ir_core::coordinator::Comparison {
                before: substituted_model,
                after: super::progress::measurement(63, 760_000),
            },
        ),
        Verdict::Rejected(Rejection::ModelMismatch)
    );
    let mut substituted_after_model = super::progress::measurement(63, 760_000);
    substituted_after_model.model = crate::support::id(64);
    assert_eq!(
        neural_stream_memory_ir_core::coordinator::assess_progress(
            &signal(),
            &neural_stream_memory_ir_core::coordinator::Comparison {
                before: super::progress::measurement(62, 700_000),
                after: substituted_after_model,
            },
        ),
        Verdict::Rejected(Rejection::ModelMismatch)
    );
}

// The absent digest declares nothing: a signal whose history, metric, before
// or after model, or observation path is absent matches no measurement, even
// measurements that name the same absent identity.
#[test]
fn a_signal_declaring_an_absent_identity_earns_no_progress() {
    use neural_stream_memory_ir_core::coordinator::{
        assess_progress, Comparison, ProgressDeclaration,
    };

    let ProgressDeclaration::Signal(bound) = signal() else {
        unreachable!("the fixture declares a signal");
    };
    let base = Comparison {
        before: measurement(62, 700_000),
        after: measurement(63, 760_000),
    };
    let absent = crate::support::id(0);
    let mut history = (bound, base);
    history.0.history = absent;
    history.1.before.history = absent;
    history.1.after.history = absent;
    let mut metric = (bound, base);
    metric.0.metric = absent;
    metric.1.before.metric = absent;
    metric.1.after.metric = absent;
    let mut before_model = (bound, base);
    before_model.0.before_model = absent;
    before_model.1.before.model = absent;
    let mut after_model = (bound, base);
    after_model.0.after_model = absent;
    after_model.1.after.model = absent;
    let mut path = (bound, base);
    path.0.observation_path = absent;
    path.1.before.observation_path = absent;
    path.1.after.observation_path = absent;
    let cases = [
        (history, Rejection::ChangedHistory),
        (metric, Rejection::ChangedMetric),
        (before_model, Rejection::ModelMismatch),
        (after_model, Rejection::ModelMismatch),
        (path, Rejection::ObservationMismatch),
    ];
    for ((declared, comparison), rejection) in cases {
        assert_eq!(
            assess_progress(&ProgressDeclaration::Signal(declared), &comparison),
            Verdict::Rejected(rejection)
        );
    }
    assert_eq!(
        assess_progress(&ProgressDeclaration::Signal(bound), &base),
        Verdict::Improved { gain_ppm: 60_000 }
    );
}

// Scores and the noise margin are parts per million: a value above one million
// is no score, so it earns no verdict, before any other check; one million
// itself stays valid.
#[test]
fn ppm_values_above_one_million_earn_no_progress_verdict() {
    use neural_stream_memory_ir_core::coordinator::{
        assess_progress, Comparison, ProgressDeclaration,
    };

    let out_of_range = Verdict::Rejected(Rejection::ScoreOutOfRange);
    assert_eq!(
        assess(Scores {
            before_ppm: 700_000,
            after_ppm: 1_100_000,
        }),
        out_of_range
    );
    assert_eq!(
        assess(Scores {
            before_ppm: 0,
            after_ppm: u32::MAX,
        }),
        out_of_range
    );
    assert_eq!(
        assess(Scores {
            before_ppm: 1_000_001,
            after_ppm: 1_000_000,
        }),
        out_of_range
    );
    assert_eq!(
        assess(Scores {
            before_ppm: 0,
            after_ppm: 1_000_000,
        }),
        Verdict::Improved {
            gain_ppm: 1_000_000
        }
    );
    let ProgressDeclaration::Signal(bound) = signal() else {
        unreachable!("the fixture declares a signal");
    };
    let comparison = Comparison {
        before: measurement(62, 0),
        after: measurement(63, 1_000_000),
    };
    let mut noisy = bound;
    noisy.noise_margin_ppm = 1_000_001;
    assert_eq!(
        assess_progress(&ProgressDeclaration::Signal(noisy), &comparison),
        out_of_range
    );
    noisy.noise_margin_ppm = 1_000_000;
    assert_eq!(
        assess_progress(&ProgressDeclaration::Signal(noisy), &comparison),
        Verdict::Rejected(Rejection::NoImprovement)
    );
    let mut reported = comparison;
    reported.after.score_ppm = 1_000_001;
    reported.after.source = Source::ModelReport;
    assert_eq!(assess_progress(&signal(), &reported), out_of_range);
}

// No vacuous proof: a measurement that consumed nothing observed nothing, so a
// comparison with either side empty earns no verdict, not even no change, and
// a zero budget does not make an empty pair valid.
#[test]
fn empty_measurements_earn_no_progress_verdict() {
    use neural_stream_memory_ir_core::coordinator::{
        assess_progress, Comparison, ProgressDeclaration,
    };

    let base = Comparison {
        before: measurement(62, 700_000),
        after: measurement(63, 760_000),
    };
    let empty = Verdict::Rejected(Rejection::EmptyMeasurement);
    let mut after = base;
    after.after.measurement_count = 0;
    assert_eq!(assess_progress(&signal(), &after), empty);
    let mut before = base;
    before.before.measurement_count = 0;
    assert_eq!(assess_progress(&signal(), &before), empty);
    let mut both = base;
    both.before.measurement_count = 0;
    both.after.measurement_count = 0;
    assert_eq!(assess_progress(&signal(), &both), empty);
    let ProgressDeclaration::Signal(mut unbudgeted) = signal() else {
        unreachable!("the fixture declares a signal");
    };
    unbudgeted.budget_count = 0;
    assert_eq!(
        assess_progress(&ProgressDeclaration::Signal(unbudgeted), &both),
        empty
    );
    let mut unchanged = both;
    unchanged.after.score_ppm = unchanged.before.score_ppm;
    assert_eq!(assess_progress(&signal(), &unchanged), empty);
    let mut single = base;
    single.before.measurement_count = 1;
    single.after.measurement_count = 1;
    assert_eq!(
        assess_progress(&signal(), &single),
        Verdict::Improved { gain_ppm: 60_000 }
    );
}
