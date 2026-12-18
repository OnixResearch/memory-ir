pub(super) fn derive(
    input: &super::model::Request,
    selected: &[super::model::Selected],
    policy: super::model::Policy,
) -> Result<super::model::Views, super::issue::Error> {
    if !policy.derive_views {
        return Ok(super::model::Views {
            belief: alloc::vec::Vec::new(),
            progress: alloc::vec::Vec::new(),
            experience: alloc::vec::Vec::new(),
            progress_excluded_items: item_count(input.task.progress.len())?,
            canonical: false,
            authority_source: false,
        });
    }
    let belief = selected
        .iter()
        .filter(|item| item.use_class != super::model::Use::Experience)
        .cloned()
        .collect();
    let experience = selected
        .iter()
        .filter(|item| item.use_class == super::model::Use::Experience)
        .cloned()
        .collect();
    let mut pending: alloc::vec::Vec<_> = input.task.progress.iter().collect();
    pending.sort_unstable_by_key(|item| item.identity);
    let progress: alloc::vec::Vec<_> = pending
        .into_iter()
        .take(usize::from(input.budget.progress_items))
        .map(|item| {
            let mut copy = item.clone();
            copy.provenance.sort_unstable();
            copy
        })
        .collect();
    let excluded = input.task.progress.len().saturating_sub(progress.len());
    debug_assert!(progress.len() <= usize::from(input.budget.progress_items));
    debug_assert!(progress
        .windows(2)
        .all(|pair| pair[0].identity < pair[1].identity));
    debug_assert!(progress
        .iter()
        .all(|item| item.provenance.windows(2).all(|pair| pair[0] < pair[1])));
    debug_assert_eq!(
        progress.len().saturating_add(excluded),
        input.task.progress.len()
    );
    Ok(super::model::Views {
        belief,
        progress,
        experience,
        progress_excluded_items: item_count(excluded)?,
        canonical: false,
        authority_source: false,
    })
}

pub(super) fn item_count(value: usize) -> Result<u32, super::issue::Error> {
    u32::try_from(value).map_err(|_| super::issue::Error::InvalidBounds)
}
