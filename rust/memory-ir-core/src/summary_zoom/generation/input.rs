//! Ordered actual input children and exact raw descendant coverage.

/// Refuse missing, duplicated, reordered, or invented coverage before model
/// inference, independently of whether candidate text later parses as JSON.
/// Two admitted summary children never share a content or manifest identity,
/// and no summary child carries the candidate's own.
pub fn validate_inputs(
    candidate: &super::super::Candidate,
    template: &super::Template,
    raw_order: &[u16],
    raw_artifacts: &[alloc::string::String],
    inputs: &[super::InputChild],
) -> Result<(), super::Error> {
    if matches!(template.framing, super::Framing::Verbatim)
        && (inputs.is_empty()
            || raw_order.len() != candidate.leaves.len()
            || raw_artifacts.len() != candidate.leaves.len())
    {
        return Err(super::Error::Input);
    }
    if inputs.is_empty() {
        return if raw_order.is_empty() && raw_artifacts.is_empty() {
            Ok(())
        } else {
            Err(super::Error::Input)
        };
    }
    if !matches!(template.framing, super::Framing::Verbatim) || inputs.len() != 2 {
        return Err(super::Error::Input);
    }
    debug_assert_eq!(raw_order.len(), candidate.leaves.len());
    debug_assert_eq!(raw_artifacts.len(), candidate.leaves.len());
    validate_raw_roster(candidate, raw_order, raw_artifacts)?;
    validate_child_coverage(candidate, raw_order, raw_artifacts, inputs)
}

// The length checks in validate_inputs precede every indexed artifact lookup.
fn validate_raw_roster(
    candidate: &super::super::Candidate,
    raw_order: &[u16],
    raw_artifacts: &[alloc::string::String],
) -> Result<(), super::Error> {
    debug_assert_eq!(raw_order.len(), candidate.leaves.len());
    debug_assert_eq!(raw_artifacts.len(), candidate.leaves.len());
    for (position, &leaf) in raw_order.iter().enumerate() {
        let index = usize::from(leaf);
        if index >= candidate.leaves.len() {
            return Err(super::Error::Input);
        }
        debug_assert!(index < raw_artifacts.len());
        if raw_order[..position].contains(&leaf) {
            return Err(super::Error::Input);
        }
        if raw_artifacts[index].is_empty() || raw_artifacts[..index].contains(&raw_artifacts[index])
        {
            return Err(super::Error::Input);
        }
    }
    Ok(())
}

fn child_range(
    candidate: &super::super::Candidate,
    raw_order: &[u16],
    raw_artifacts: &[alloc::string::String],
    child: &super::InputChild,
) -> Result<(usize, usize), super::Error> {
    match child {
        super::InputChild::Raw {
            artifact,
            leaf,
            valid_minute,
            ..
        } => {
            let leaf_index = usize::from(*leaf);
            let index = usize::from(*raw_order.get(leaf_index).ok_or(super::Error::Input)?);
            let bound = candidate.leaves.get(index).ok_or(super::Error::Input)?;
            let raw_artifact = raw_artifacts.get(index).ok_or(super::Error::Input)?;
            if bound.chronology != *valid_minute || raw_artifact != artifact {
                return Err(super::Error::Input);
            }
            debug_assert!(index < candidate.leaves.len());
            debug_assert!(index < raw_artifacts.len());
            Ok((leaf_index, leaf_index))
        }
        super::InputChild::Summary {
            node_epoch,
            content,
            manifest,
            first_leaf,
            last_leaf,
            ..
        } => {
            if node_epoch.content_identity().digest_bytes() == [0; 32]
                || content.digest_bytes() == [0; 32]
                || manifest.digest_bytes() == [0; 32]
            {
                return Err(super::Error::Input);
            }
            if *content == candidate.content || *manifest == candidate.manifest {
                return Err(super::Error::Input);
            }
            Ok((usize::from(*first_leaf), usize::from(*last_leaf)))
        }
    }
}

fn validate_child_coverage(
    candidate: &super::super::Candidate,
    raw_order: &[u16],
    raw_artifacts: &[alloc::string::String],
    inputs: &[super::InputChild],
) -> Result<(), super::Error> {
    let [first_child, second_child] = inputs else {
        return Err(super::Error::Input);
    };
    let mut next_leaf = 0_usize;
    for child in inputs {
        let (first, last) = child_range(candidate, raw_order, raw_artifacts, child)?;
        if child.artifact().is_empty()
            || !child
                .artifact()
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'/'))
        {
            return Err(super::Error::Input);
        }
        if first != next_leaf || first > last || last >= candidate.leaves.len() {
            return Err(super::Error::Input);
        }
        debug_assert_eq!(first, next_leaf);
        debug_assert!(last < candidate.leaves.len());
        next_leaf = last.saturating_add(1);
    }
    if next_leaf != candidate.leaves.len() || first_child.artifact() == second_child.artifact() {
        return Err(super::Error::Input);
    }
    let is_repeated_summary = matches!(
        (first_child, second_child),
        (
            super::InputChild::Summary {
                content: first_content,
                manifest: first_manifest,
                ..
            },
            super::InputChild::Summary {
                content: second_content,
                manifest: second_manifest,
                ..
            },
        ) if first_content == second_content || first_manifest == second_manifest
    );
    if is_repeated_summary {
        return Err(super::Error::Input);
    }
    Ok(())
}
