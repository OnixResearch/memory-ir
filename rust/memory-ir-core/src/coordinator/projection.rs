/// Policy-facing view kind.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ViewKind {
    /// Current task-scoped observed and inferred state.
    Belief,
    /// Ephemeral completed and pending session work.
    Progress,
    /// Bounded admitted episodes, failures, rules, and skills.
    Experience,
}

/// Whether a Belief entry is verified or remains a candidate claim.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Standing {
    /// Observed or verified state backed by a verified source.
    Verified,
    /// Inferred, asserted, or unverified state; never promoted by rendering.
    Candidate,
}

/// Explicit epistemic facts for one selected Belief artifact.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BeliefClaim {
    /// Content identity of the selected artifact.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Epistemic modality recorded by the repository.
    pub modality: neural_stream_memory_ir_contracts_core::EpistemicModality,
    /// Recorded confidence.
    pub confidence: neural_stream_memory_ir_contracts_core::Confidence,
    /// Verified source identity, when one exists.
    pub verified_source: Option<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

/// One bounded Belief entry with retained provenance.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BeliefEntry {
    /// Content identity of the underlying artifact.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Verified or candidate standing.
    pub standing: Standing,
    /// Recorded confidence.
    pub confidence: neural_stream_memory_ir_contracts_core::Confidence,
    /// Retained provenance identities.
    pub provenance: alloc::vec::Vec<neural_stream_memory_ir_contracts_core::ContentIdentity>,
}

/// Why an item was left out of a view.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExclusionReason {
    /// The whole view was ablated by the evaluation protocol.
    Ablated,
    /// The view item budget was exhausted.
    Budget,
    /// A Belief item had no explicit epistemic claim.
    MissingClaim,
    /// The item carried no provenance.
    MissingProvenance,
}

/// One explicit view exclusion.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ViewExclusion {
    /// View that excluded the item.
    pub view: ViewKind,
    /// Excluded item identity.
    pub content_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exclusion reason.
    pub reason: ExclusionReason,
}

/// Integer item bounds and an optional whole-view ablation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ViewBounds {
    /// Maximum Belief entries.
    pub belief_items: u16,
    /// Maximum Progress entries.
    pub progress_items: u16,
    /// Maximum Experience entries.
    pub experience_items: u16,
    /// View removed by an ablation arm.
    pub ablated: Option<ViewKind>,
}

/// Typed repository and session state supplied by the shell.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ViewSource {
    /// Session state identity the views describe.
    pub state_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Linker-derived non-canonical views.
    pub image: neural_stream_memory_ir_image_core::image::Views,
    /// Epistemic facts for Belief artifacts.
    pub claims: alloc::vec::Vec<BeliefClaim>,
}

/// Bounded policy-facing projections. They are not stores and grant nothing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PolicyViews {
    /// Session state identity the views describe.
    pub state_identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Belief entries.
    pub belief: alloc::vec::Vec<BeliefEntry>,
    /// Progress entries.
    pub progress: alloc::vec::Vec<neural_stream_memory_ir_image_core::image::ProgressItem>,
    /// Experience entries.
    pub experience: alloc::vec::Vec<neural_stream_memory_ir_image_core::image::Selected>,
    /// Every item this projection excluded, with its reason. Progress items the
    /// linker excluded earlier are counted in `linker_progress_excluded_items`.
    pub exclusions: alloc::vec::Vec<ViewExclusion>,
    /// Session Progress items the linker already excluded by its view budget.
    /// They never reach this projection, so `exclusions` cannot name them.
    pub linker_progress_excluded_items: u32,
    /// Always false: views are projections, not canonical stores.
    pub is_canonical: bool,
    /// Always false: views grant no authority.
    pub has_authority: bool,
}

/// Project bounded Belief, Progress, and Experience views with explicit exclusions.
///
/// Every source item is checked, even in an ablated view or past a view's
/// bound: an item or provenance identity equal to the all-zero digest is
/// [`Error::MissingIdentity`](super::Error::MissingIdentity), a provenance
/// identity listed more than once within one item is
/// [`Error::DuplicateProvenance`](super::Error::DuplicateProvenance), an
/// Experience item among Belief items or another use class among Experience
/// items is [`Error::MisplacedItem`](super::Error::MisplacedItem), and a
/// repeated Progress identity is
/// [`Error::DuplicateProgress`](super::Error::DuplicateProgress), so neither
/// the bound nor list order chooses which copy is kept. These are the only
/// checks on items: one without provenance is excluded as
/// [`ExclusionReason::MissingProvenance`] rather than refused, and a repeated
/// artifact identity, or a repeated Belief or Experience content identity, is
/// not refused.
///
/// Claims are keyed by content identity: a repeated claim must carry the same
/// facts, and two that differ are
/// [`Error::ConflictingClaim`](super::Error::ConflictingClaim) whatever their
/// order, so claim order never chooses a standing.
pub fn project_views(source: &ViewSource, bounds: ViewBounds) -> Result<PolicyViews, super::Error> {
    validate(source, bounds)?;
    let screen_provenance =
        |provenance: &[neural_stream_memory_ir_contracts_core::ContentIdentity]| {
            provenance
                .is_empty()
                .then_some(ExclusionReason::MissingProvenance)
        };
    let (selected_belief, mut exclusions) = partition(
        &source.image.belief,
        rule(bounds, ViewKind::Belief),
        |item| {
            let has_claim = source
                .claims
                .iter()
                .any(|claim| claim.content_identity == item.content_identity);
            let reason = screen_provenance(&item.provenance)
                .or((!has_claim).then_some(ExclusionReason::MissingClaim));
            (item.content_identity, reason)
        },
    );
    let (progress, progress_excluded) = partition(
        &source.image.progress,
        rule(bounds, ViewKind::Progress),
        |item| (item.identity, screen_provenance(&item.provenance)),
    );
    let (experience, experience_excluded) = partition(
        &source.image.experience,
        rule(bounds, ViewKind::Experience),
        |item| (item.content_identity, screen_provenance(&item.provenance)),
    );
    exclusions.extend(progress_excluded);
    exclusions.extend(experience_excluded);
    let belief: alloc::vec::Vec<BeliefEntry> = selected_belief
        .iter()
        .filter_map(|item| belief_entry(source, item))
        .collect();
    debug_assert_eq!(belief.len(), selected_belief.len());
    debug_assert!(experience.len() <= usize::from(bounds.experience_items));
    let views = PolicyViews {
        state_identity: source.state_identity,
        belief,
        progress,
        experience,
        exclusions,
        linker_progress_excluded_items: source.image.progress_excluded_items,
        is_canonical: false,
        has_authority: false,
    };
    debug_assert!(is_projection_shaped(&views));
    Ok(views)
}

pub(super) fn validate(source: &ViewSource, bounds: ViewBounds) -> Result<(), super::Error> {
    if source.state_identity.digest_bytes() == [0; 32] {
        return Err(super::Error::MissingIdentity);
    }
    let limits = [
        bounds.belief_items,
        bounds.progress_items,
        bounds.experience_items,
    ];
    if limits
        .iter()
        .any(|max_items| *max_items > super::MAX_VIEW_ITEMS)
    {
        return Err(super::Error::InvalidBounds);
    }
    if source.image.canonical || source.image.authority_source {
        return Err(super::Error::CanonicalSource);
    }
    let image = &source.image;
    let are_items_named = image
        .belief
        .iter()
        .chain(&image.experience)
        .all(|item| is_named(item.content_identity, &item.provenance))
        && image
            .progress
            .iter()
            .all(|item| is_named(item.identity, &item.provenance));
    if !are_items_named {
        return Err(super::Error::MissingIdentity);
    }
    let has_repeated_provenance = image
        .belief
        .iter()
        .chain(&image.experience)
        .any(|item| !is_provenance_distinct(&item.provenance))
        || image
            .progress
            .iter()
            .any(|item| !is_provenance_distinct(&item.provenance));
    if has_repeated_provenance {
        return Err(super::Error::DuplicateProvenance);
    }
    let is_misplaced =
        image.belief.iter().any(|item| {
            item.use_class == neural_stream_memory_ir_image_core::image::Use::Experience
        }) || image.experience.iter().any(|item| {
            item.use_class != neural_stream_memory_ir_image_core::image::Use::Experience
        });
    if is_misplaced {
        return Err(super::Error::MisplacedItem);
    }
    let mut progress = alloc::collections::BTreeSet::new();
    if !image
        .progress
        .iter()
        .all(|item| progress.insert(item.identity))
    {
        return Err(super::Error::DuplicateProgress);
    }
    let mut claims = alloc::collections::BTreeMap::new();
    let is_claim_set_consistent = source.claims.iter().all(|claim| {
        claims
            .insert(claim.content_identity, *claim)
            .is_none_or(|earlier| earlier == *claim)
    });
    if !is_claim_set_consistent {
        return Err(super::Error::ConflictingClaim);
    }
    debug_assert!(limits
        .iter()
        .all(|max_items| *max_items <= super::MAX_VIEW_ITEMS));
    debug_assert_ne!(source.state_identity.digest_bytes(), [0; 32]);
    Ok(())
}

/// Whether no provenance identity repeats within one item.
fn is_provenance_distinct(
    provenance: &[neural_stream_memory_ir_contracts_core::ContentIdentity],
) -> bool {
    let mut seen = alloc::collections::BTreeSet::new();
    provenance.iter().all(|value| seen.insert(*value))
}

/// Whether an item identity and every provenance identity it retains are present.
fn is_named(
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    provenance: &[neural_stream_memory_ir_contracts_core::ContentIdentity],
) -> bool {
    identity.digest_bytes() != [0; 32]
        && provenance
            .iter()
            .all(|value| value.digest_bytes() != [0; 32])
}

/// Whether an entry is named and retains present, distinct provenance.
fn is_retained(
    identity: neural_stream_memory_ir_contracts_core::ContentIdentity,
    provenance: &[neural_stream_memory_ir_contracts_core::ContentIdentity],
) -> bool {
    !provenance.is_empty() && is_named(identity, provenance) && is_provenance_distinct(provenance)
}

/// Whether views have the shape [`project_views`] gives every projection: each
/// view within [`MAX_VIEW_ITEMS`](super::MAX_VIEW_ITEMS) entries, every entry
/// named with present, distinct, non-empty provenance, every exclusion named,
/// only Experience items under Experience, and each Progress identity once.
pub(super) fn is_projection_shaped(views: &PolicyViews) -> bool {
    let max_items = usize::from(super::MAX_VIEW_ITEMS);
    let is_bounded = views.belief.len() <= max_items
        && views.progress.len() <= max_items
        && views.experience.len() <= max_items;
    if !is_bounded {
        return false;
    }
    let are_entries_retained = views
        .belief
        .iter()
        .all(|entry| is_retained(entry.content_identity, &entry.provenance))
        && views
            .progress
            .iter()
            .all(|item| is_retained(item.identity, &item.provenance))
        && views
            .experience
            .iter()
            .all(|item| is_retained(item.content_identity, &item.provenance));
    let are_exclusions_named = views
        .exclusions
        .iter()
        .all(|item| item.content_identity.digest_bytes() != [0; 32]);
    let is_experience_filed = views
        .experience
        .iter()
        .all(|item| item.use_class == neural_stream_memory_ir_image_core::image::Use::Experience);
    let is_progress_unique = views.progress.iter().enumerate().all(|(index, item)| {
        views
            .progress
            .iter()
            .take(index)
            .all(|earlier| earlier.identity != item.identity)
    });
    are_entries_retained && are_exclusions_named && is_experience_filed && is_progress_unique
}

/// Item bound and ablation state of one view.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct ViewRule {
    view: ViewKind,
    max_items: u16,
    is_ablated: bool,
}

pub(super) fn rule(bounds: ViewBounds, view: ViewKind) -> ViewRule {
    let max_items = [
        (ViewKind::Belief, bounds.belief_items),
        (ViewKind::Progress, bounds.progress_items),
        (ViewKind::Experience, bounds.experience_items),
    ]
    .into_iter()
    .find(|(kind, _)| *kind == view)
    .map_or(0, |(_, max_items)| max_items);
    ViewRule {
        view,
        max_items,
        is_ablated: bounds.ablated == Some(view),
    }
}

pub(super) fn partition<T: Clone>(
    items: &[T],
    rule: ViewRule,
    screen: impl Fn(
        &T,
    ) -> (
        neural_stream_memory_ir_contracts_core::ContentIdentity,
        Option<ExclusionReason>,
    ),
) -> (alloc::vec::Vec<T>, alloc::vec::Vec<ViewExclusion>) {
    let max_items = usize::from(rule.max_items);
    let mut kept = alloc::vec::Vec::with_capacity(max_items.min(items.len()));
    let mut excluded = alloc::vec::Vec::with_capacity(items.len());
    for item in items {
        let (content_identity, screened) = screen(item);
        let reason = if rule.is_ablated {
            Some(ExclusionReason::Ablated)
        } else if screened.is_some() {
            screened
        } else if kept.len() >= max_items {
            Some(ExclusionReason::Budget)
        } else {
            None
        };
        match reason {
            Some(reason) => excluded.push(ViewExclusion {
                view: rule.view,
                content_identity,
                reason,
            }),
            None => kept.push(item.clone()),
        }
    }
    debug_assert!(kept.len() <= max_items);
    debug_assert_eq!(kept.len().saturating_add(excluded.len()), items.len());
    (kept, excluded)
}

fn belief_entry(
    source: &ViewSource,
    item: &neural_stream_memory_ir_image_core::image::Selected,
) -> Option<BeliefEntry> {
    let claim = source
        .claims
        .iter()
        .find(|claim| claim.content_identity == item.content_identity)?;
    Some(BeliefEntry {
        content_identity: item.content_identity,
        standing: standing(claim),
        confidence: claim.confidence,
        provenance: item.provenance.clone(),
    })
}

/// Verified only for observed or verified modality with a verified source.
#[must_use]
pub fn standing(claim: &BeliefClaim) -> Standing {
    let is_verified_modality = matches!(
        claim.modality,
        neural_stream_memory_ir_contracts_core::EpistemicModality::Observed
            | neural_stream_memory_ir_contracts_core::EpistemicModality::Verified
    );
    let has_source = claim
        .verified_source
        .is_some_and(|source| source.digest_bytes() != [0; 32]);
    if is_verified_modality && has_source {
        Standing::Verified
    } else {
        Standing::Candidate
    }
}
