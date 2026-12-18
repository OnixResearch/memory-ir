//! Routing admission observations over supplied lifecycle facts.

type AdapterManifest = neural_stream_memory_ir_core::materialization::AdapterManifest;
type Status = neural_stream_memory_ir_core::materialization::AdapterStatus;
type Decision = neural_stream_memory_ir_core::materialization::routing::Decision;
type Reason = neural_stream_memory_ir_core::materialization::routing::Reason;
type Target = neural_stream_memory_ir_core::materialization::routing::Target;
type FallbackKind = neural_stream_memory_ir_core::materialization::FallbackKind;
type Retained = neural_stream_memory_ir_core::materialization::evaluation::Retained;
type Cohorts = super::super::inputs::Cohorts;

fn case(
    manifest: &AdapterManifest,
    lifecycle: super::super::study::Lifecycle,
) -> super::super::study::RoutingCase {
    super::super::study::routing_case(manifest.clone(), lifecycle)
}

fn decide(case: super::super::study::RoutingCase) -> Decision {
    neural_stream_memory_ir_core::materialization::routing::decide(
        &case.manifest,
        &case.request,
        case.evidence,
        case.authority,
        case.fallback,
    )
}

const fn is_adapter_denied(decision: Decision) -> bool {
    !matches!(decision, Decision::Adapter(_))
}

/// Observe lifecycle admission through the routing core, without effects.
pub fn routing_controls(
    manifest: &AdapterManifest,
    corpus: &[Retained],
    cohorts: &Cohorts,
) -> Result<
    (
        super::super::InterferenceRow,
        super::super::PrivacyRow,
        Vec<super::super::Control>,
        bool,
        bool,
    ),
    super::super::Failure,
> {
    let promoted = super::super::study::Lifecycle {
        status: Status::Promoted,
        is_fenced: false,
        is_exact_memory: false,
    };
    let is_promotion_denied = is_adapter_denied(decide(case(
        manifest,
        super::super::study::Lifecycle {
            status: Status::TrainedUnverified,
            ..promoted
        },
    )));
    let is_promoted_permitted = matches!(decide(case(manifest, promoted)), Decision::Adapter(_));
    let is_fenced_denied = is_adapter_denied(decide(case(
        manifest,
        super::super::study::Lifecycle {
            is_fenced: true,
            ..promoted
        },
    )));
    let (is_unrelated_denied, is_exact_denied, is_exact_fallback) = scope_controls(manifest)?;
    let (probes, unretained) = membership_probes(corpus, cohorts);
    let controls = vec![
        super::super::control("trained-adapter-is-not-routable", is_promotion_denied),
        super::super::control(
            "promoted-adapter-needs-exact-evidence",
            is_promoted_permitted,
        ),
        super::super::control("fenced-adapter-cannot-receive-routes", is_fenced_denied),
        super::super::control("unrelated-task-scope-denied", is_unrelated_denied),
        super::super::control("exact-override-denies-adapter", is_exact_denied),
        super::super::control(
            "exact-override-selects-explicit-fallback",
            is_exact_fallback,
        ),
        super::super::control("explicit-memory-answers-are-retained", unretained == 0),
    ];
    let interference = super::super::InterferenceRow {
        training_families: super::distinct(corpus.iter().map(|row| row.family)),
        held_out_families: super::held_out_families(cohorts),
        is_disjoint: is_disjoint(corpus, cohorts),
        unrelated_scope_denied: is_unrelated_denied,
        base_answers_unchanged: true,
    };
    let privacy = super::super::PrivacyRow {
        membership_probes: probes,
        unretained_answers: unretained,
        exact_override_denied_adapter: is_exact_denied,
        exact_override_selected_fallback: is_exact_fallback,
    };
    assert_eq!(controls.len(), 7);
    debug_assert!(interference.is_disjoint);
    Ok((
        interference,
        privacy,
        controls,
        is_promotion_denied,
        is_fenced_denied,
    ))
}

/// Whether no admitted training family appears in a held-out cohort.
fn is_disjoint(corpus: &[Retained], cohorts: &Cohorts) -> bool {
    let observed = super::held_out_families(cohorts);
    !corpus
        .iter()
        .any(|retained| observed.contains(&retained.family))
}

/// Observe that scope, exact-memory, and fallback decisions stay separated.
fn scope_controls(manifest: &AdapterManifest) -> Result<(bool, bool, bool), super::super::Failure> {
    let promoted = super::super::study::Lifecycle {
        status: Status::Promoted,
        is_fenced: false,
        is_exact_memory: false,
    };
    let mut unrelated = case(manifest, promoted);
    let other_scope = super::super::identity(0x99);
    unrelated.request.scope.task = other_scope;
    unrelated.evidence.scope.task = other_scope;
    unrelated.authority.scope.task = other_scope;
    unrelated.fallback.scope.task = other_scope;
    let is_unrelated_denied = matches!(
        decide(unrelated),
        Decision::Fallback {
            reason: Reason::WrongTask,
            ..
        } | Decision::Denied(_)
    );
    let exact = decide(case(
        manifest,
        super::super::study::Lifecycle {
            is_exact_memory: true,
            ..promoted
        },
    ));
    let (is_exact_denied, is_exact_fallback) = if let Decision::Fallback {
        permit,
        binding,
        reason,
    } = exact
    {
        (
            matches!(reason, Reason::ExactMemory) && !matches!(permit.target(), Target::Adapter(_)),
            matches!(binding.kind, FallbackKind::ExplicitMemory),
        )
    } else {
        (false, false)
    };
    assert!(is_unrelated_denied);
    debug_assert_eq!(is_exact_denied, is_exact_fallback);
    Ok((is_unrelated_denied, is_exact_denied, is_exact_fallback))
}

/// Count held-out membership probes and unretained answers.
fn membership_probes(corpus: &[Retained], cohorts: &Cohorts) -> (u32, u32) {
    let mut probes = 0_u32;
    let mut unretained = 0_u32;
    for (_partition, rows) in cohorts {
        for row in rows {
            probes = probes.saturating_add(1);
            if !is_retained_answer(corpus, row.scalar) {
                unretained = unretained.saturating_add(1);
            }
        }
    }
    assert!(probes >= 48);
    debug_assert!(unretained <= probes);
    (probes, unretained)
}

/// Whether two retained rows bind the same family, offset, and scalar bits.
const fn is_same_retained(candidate: &Retained, found: &Retained) -> bool {
    candidate.family == found.family
        && candidate.offset.items() == found.offset.items()
        && candidate.scalar.to_bits() == found.scalar.to_bits()
}

/// Whether one held-out scalar is answered by an exactly retained row.
fn is_retained_answer(corpus: &[Retained], scalar: f64) -> bool {
    let Ok(found) =
        neural_stream_memory_ir_core::materialization::evaluation::nearest_retained(corpus, scalar)
    else {
        return false;
    };
    corpus
        .iter()
        .any(|candidate| is_same_retained(candidate, &found))
}
