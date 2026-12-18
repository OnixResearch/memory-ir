type Error = neural_stream_memory_ir_core::looped::Error;

/// Fail-closed admission rows for the design-pinned pilot cohort.
#[must_use]
pub fn pilot_rows() -> Vec<super::model::PilotRow> {
    let registry = super::sample::pilot_registry();
    let observations = super::sample::pilot_observations();
    debug_assert_eq!(registry.len(), observations.len());
    let rows: Vec<super::model::PilotRow> = super::sample::PILOT
        .iter()
        .zip(observations)
        .zip(&registry)
        .map(|((&(member, repository, revision), observed), &row)| {
            let admission =
                neural_stream_memory_ir_core::looped::admit_source(&registry, &observed)
                    .map_or_else(super::model::denial_label, |_| "admitted");
            super::model::PilotRow {
                member: super::model::member_label(member),
                repository,
                revision,
                admission,
                blockers: blockers(row, observed),
            }
        })
        .collect();
    debug_assert_eq!(rows.len(), super::sample::PILOT.len());
    debug_assert!(
        rows.iter()
            .all(|row| row.admission != "admitted" || row.blockers.is_empty())
    );
    rows
}

/// Every fail-closed reason, found by hypothetically closing one gap at a time.
fn blockers(
    mut row: neural_stream_memory_ir_core::looped::Registration,
    observed: neural_stream_memory_ir_core::looped::Observation,
) -> Vec<&'static str> {
    let mut found = Vec::with_capacity(3);
    for _ in 0..3 {
        let Err(error) = neural_stream_memory_ir_core::looped::admit_source(&[row], &observed)
        else {
            break;
        };
        found.push(super::model::denial_label(error));
        match error {
            Error::NoticeMissing => row.notice = observed.notice,
            // A review closes the gap only for observed code; absent code
            // stays unreviewed, so the search stops at its one reason.
            Error::CodeUnreviewed if observed.code.digest_bytes() != [0; 32] => {
                row.code =
                    neural_stream_memory_ir_core::looped::CodeReview::Reviewed(observed.code);
            }
            Error::RuntimeUnpinned => {
                row.runtime =
                    neural_stream_memory_ir_core::looped::RuntimePin::Pinned(observed.runtime);
            }
            Error::MutableRevision
            | Error::UnregisteredSource
            | Error::CodeUnreviewed
            | Error::FilesChanged
            | Error::CodeChanged
            | Error::RuntimeDrift
            | Error::DepthOutOfRange
            | Error::StepCountInvalid
            | Error::StepObservationMismatch
            | Error::TraceInconsistent
            | Error::WorkOverflow => break,
        }
    }
    debug_assert!(found.len() <= 3);
    debug_assert!(found.iter().all(|label| label.starts_with("denied:")));
    found
}

/// Positive and negative source controls over exact reviewed bytes with a
/// hypothetical runtime pin; the pilot registry itself remains unpinned.
#[must_use]
pub fn controls() -> Vec<super::Control> {
    let registry = super::sample::reviewed_registry();
    let reviewed = super::sample::pilot_observations()[0];
    let mut controls = revision_controls(&registry, reviewed);
    controls.extend(content_controls(&registry, reviewed));
    controls.push(control(
        "denied-source-never-loads",
        is_denied_before_load(),
    ));
    controls.push(control(
        "conditional-upper-bound-remains-unpinned",
        is_pilot_source_scope_admitted(),
    ));
    controls
}

/// Admission and revision-identity controls for one reviewed observation.
pub(super) fn revision_controls(
    registry: &[neural_stream_memory_ir_core::looped::Registration],
    reviewed: neural_stream_memory_ir_core::looped::Observation,
) -> Vec<super::Control> {
    let admit = |observed: neural_stream_memory_ir_core::looped::Observation| {
        neural_stream_memory_ir_core::looped::admit_source(registry, &observed)
    };
    let mut moving = reviewed;
    moving.revision = neural_stream_memory_ir_core::looped::RevisionPin::parse("main");
    let mut moved = reviewed;
    moved.revision = super::sample::pilot_observations()[1].revision;
    let mut files = reviewed;
    files.files = super::sample::id(99);
    debug_assert_eq!(registry.len(), 3);
    debug_assert_ne!(moved.revision, reviewed.revision);
    debug_assert_ne!(files.files, reviewed.files);
    vec![
        control("reviewed-pinned-source-admitted", admit(reviewed).is_ok()),
        control(
            "moving-revision-rejected",
            admit(moving) == Err(Error::MutableRevision),
        ),
        control(
            "unregistered-revision-rejected",
            admit(moved) == Err(Error::UnregisteredSource),
        ),
        control(
            "changed-file-bytes-rejected",
            admit(files) == Err(Error::FilesChanged),
        ),
    ]
}

/// Notice, code-review, and runtime-pin controls for one reviewed observation.
pub(super) fn content_controls(
    registry: &[neural_stream_memory_ir_core::looped::Registration],
    reviewed: neural_stream_memory_ir_core::looped::Observation,
) -> Vec<super::Control> {
    let admit = |observed: neural_stream_memory_ir_core::looped::Observation| {
        neural_stream_memory_ir_core::looped::admit_source(registry, &observed)
    };
    let mut notice = reviewed;
    notice.notice = None;
    let mut code = reviewed;
    code.code = super::sample::id(99);
    let mut runtime = reviewed;
    runtime.runtime = super::sample::id(99);
    let mut unreviewed_registry = registry.to_vec();
    unreviewed_registry[0].code = neural_stream_memory_ir_core::looped::CodeReview::Unreviewed;
    let unreviewed =
        neural_stream_memory_ir_core::looped::admit_source(&unreviewed_registry, &reviewed);
    let mut unpinned_registry = registry.to_vec();
    unpinned_registry[0].runtime = neural_stream_memory_ir_core::looped::RuntimePin::Unpinned;
    let unpinned =
        neural_stream_memory_ir_core::looped::admit_source(&unpinned_registry, &reviewed);
    debug_assert_eq!(unpinned_registry.len(), 3);
    debug_assert_ne!(code.code, reviewed.code);
    debug_assert_ne!(runtime.runtime, reviewed.runtime);
    vec![
        control(
            "missing-notice-rejected",
            admit(notice) == Err(Error::NoticeMissing),
        ),
        control(
            "unreviewed-code-rejected",
            unreviewed == Err(Error::CodeUnreviewed),
        ),
        control(
            "changed-code-rejected",
            admit(code) == Err(Error::CodeChanged),
        ),
        control(
            "runtime-drift-rejected",
            admit(runtime) == Err(Error::RuntimeDrift),
        ),
        control(
            "unpinned-runtime-rejected",
            unpinned == Err(Error::RuntimeUnpinned),
        ),
    ]
}

pub(super) fn is_pilot_source_scope_admitted() -> bool {
    let rows = pilot_rows();
    rows[..2]
        .iter()
        .all(|row| row.admission == "admitted" && row.blockers.is_empty())
        && rows[2].admission == "denied:runtime-unpinned"
        && rows[2].blockers == ["denied:runtime-unpinned"]
}

fn is_denied_before_load() -> bool {
    let settings =
        super::sample::settings(neural_stream_memory_ir_core::looped::ExitPolicy::FixedDepth);
    let trace = super::sample::trace(
        settings,
        4,
        neural_stream_memory_ir_core::looped::ExitEvidence::PostHocSelection,
    );
    let scripted = super::sample::observation(
        trace,
        crate::looped::Decoded::Candidate(Box::new(super::sample::proposal())),
    );
    let mut observed = super::sample::pilot_observations()[0];
    observed.revision = neural_stream_memory_ir_core::looped::RevisionPin::parse("main");
    debug_assert_eq!(
        observed.revision,
        neural_stream_memory_ir_core::looped::RevisionPin::Mutable
    );
    let mut runtime = super::fake::Runtime::new(scripted);
    debug_assert_eq!(runtime.calls(), 0);
    let wiring = crate::looped::Wiring {
        registry: super::sample::reviewed_registry(),
        observed,
        port: &mut runtime,
        settings,
        fallback: crate::patch::fixture::Proposer::new(crate::patch::fixture::sample::proposal()),
    };
    let selected = crate::looped::select(
        neural_stream_memory_ir_core::looped::Decision::Admitted,
        wiring,
    );
    let is_fallback = !selected.is_ouro();
    drop(selected);
    is_fallback && runtime.calls() == 0
}

const fn control(name: &'static str, is_passed: bool) -> super::Control {
    super::Control { name, is_passed }
}

#[cfg(test)]
mod tests {
    // A review closes the code gap only for observed code. With code observed,
    // the search goes on to the upper bound's unpinned runtime; with none, the
    // reason is listed once and the search stops, rather than repeating it on
    // every hypothetical pass.
    #[test]
    fn unobserved_code_is_one_unreviewed_blocker() {
        let mut observed = super::super::sample::pilot_observations()[2];
        let mut row = super::super::sample::pilot_registry()[2];
        row.code = neural_stream_memory_ir_core::looped::CodeReview::Unreviewed;
        assert_eq!(
            super::blockers(row, observed),
            ["denied:code-unreviewed", "denied:runtime-unpinned"]
        );
        observed.code =
            neural_stream_memory_ir_contracts_core::ContentIdentity::from_digest([0; 32]);
        assert_eq!(super::blockers(row, observed), ["denied:code-unreviewed"]);
    }
}
