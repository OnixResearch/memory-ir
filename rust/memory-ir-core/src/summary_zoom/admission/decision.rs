//! Deterministic decision over node and exact ordered descendant observations.

pub(super) fn access_failure(
    request: &super::Request,
    item: &super::Item,
    fact: &super::Facts,
    at: i64,
    is_current: bool,
) -> Option<super::Reason> {
    if item.content.digest_bytes() == [0; 32] || fact.content != item.content {
        return Some(super::Reason::Identity);
    }
    if fact.policy.digest_bytes() == [0; 32]
        || fact.policy
            != if is_current {
                item.current_policy
            } else {
                item.recorded_policy
            }
    {
        return Some(super::Reason::Policy);
    }
    if request.principal.digest_bytes() == [0; 32]
        || fact.principal != request.principal
        || !fact.authorized
    {
        return Some(super::Reason::Authority);
    }
    if fact.authority.digest_bytes() == [0; 32]
        || fact.observed_at > at
        || fact.authority_until <= at
    {
        return Some(super::Reason::Authority);
    }
    if fact.sensitivity > request.ceiling {
        return Some(super::Reason::Sensitivity);
    }
    if !fact.scopes.contains(&request.scope) {
        return Some(super::Reason::Scope);
    }
    if fact.derive_use != super::Permission::Allowed
        || fact.derive_purpose != super::Permission::Allowed
    {
        return Some(super::Reason::UseOrPurpose);
    }
    if fact.expose_use != super::Permission::Allowed
        || fact.expose_purpose != super::Permission::Allowed
    {
        return Some(super::Reason::UseOrPurpose);
    }
    if fact.retention != super::Retention::Retained {
        return Some(super::Reason::Retention);
    }
    debug_assert_eq!(fact.content, item.content);
    debug_assert!(fact.authorized);
    None
}

pub(super) fn lifecycle_failure(
    request: &super::Request,
    item: &super::Item,
    fact: &super::Facts,
    at: i64,
) -> Option<super::Reason> {
    if fact
        .valid_time
        .from
        .is_some_and(|from| from > request.valid_at)
    {
        return Some(super::Reason::Time);
    }
    if fact
        .valid_time
        .until
        .is_some_and(|until| until <= request.valid_at)
    {
        return Some(super::Reason::Time);
    }
    if fact.recorded_at > at || fact.record_until.is_some_and(|until| until <= at) {
        return Some(super::Reason::Time);
    }
    if request.record_time > request.now || item.record_time > request.now {
        return Some(super::Reason::Time);
    }
    if !item.is_node && item.record_time != request.record_time {
        return Some(super::Reason::Time);
    }
    if !(fact.status == neural_stream_memory_ir_contracts_core::ArtifactStatus::Active
        || (item.is_node
            && fact.status == neural_stream_memory_ir_contracts_core::ArtifactStatus::Candidate))
    {
        return Some(super::Reason::Status);
    }
    if !fact.dependencies_valid {
        return Some(super::Reason::Dependency);
    }
    if !matches!(fact.conflict, super::Conflict::None)
        && !matches!(fact.conflict, super::Conflict::Resolved { conflict, resolution }
            if conflict.digest_bytes() != [0; 32] && resolution.digest_bytes() != [0; 32])
    {
        return Some(super::Reason::Conflict);
    }
    debug_assert!(fact.recorded_at <= at);
    debug_assert!(fact.dependencies_valid);
    None
}

fn failure(
    request: &super::Request,
    item: &super::Item,
    fact: &super::Facts,
    is_current: bool,
) -> Option<super::Reason> {
    let at = if is_current {
        request.now
    } else {
        item.record_time
    };
    access_failure(request, item, fact, at, is_current)
        .or_else(|| lifecycle_failure(request, item, fact, at))
}

/// Decide the complete node-plus-descendant set without reading content or
/// inferring permission from an absent observation. `items[0]` is the node;
/// the remaining items are every descendant in exact manifest order.
#[must_use]
pub fn decide(request: &super::Request, items: &[super::Item]) -> super::Decision {
    if items.first().is_none_or(|item| !item.is_node)
        || items.iter().skip(1).any(|item| item.is_node)
    {
        let exclusions = items.first().map_or_else(alloc::vec::Vec::new, |item| {
            alloc::vec![super::Exclusion {
                content: item.content,
                reason: super::Reason::Identity,
            }]
        });
        return super::Decision {
            visibility: super::Visibility::Unavailable,
            exclusions,
            effective_sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
        };
    }
    decide_well_formed(request, items)
}

/// Admit one actual raw source without asserting a prospective summary node.
/// Both independently supplied observations remain mandatory.
#[must_use]
pub fn decide_source(request: &super::Request, item: &super::Item) -> super::Decision {
    if item.is_node {
        return super::Decision {
            visibility: super::Visibility::Unavailable,
            exclusions: alloc::vec![super::Exclusion {
                content: item.content,
                reason: super::Reason::Identity,
            }],
            effective_sensitivity: neural_stream_memory_ir_contracts_core::Sensitivity::Public,
        };
    }
    let effective_sensitivity = item.recorded.sensitivity.max(item.current.sensitivity);
    let reason = failure(request, item, &item.recorded, false)
        .or_else(|| failure(request, item, &item.current, true));
    let exclusions = reason.map_or_else(alloc::vec::Vec::new, |reason| {
        alloc::vec![super::Exclusion {
            content: item.content,
            reason,
        }]
    });
    debug_assert!(!item.is_node);
    debug_assert_eq!(exclusions.is_empty(), reason.is_none());
    debug_assert!(effective_sensitivity >= item.recorded.sensitivity);
    super::Decision {
        visibility: if exclusions.is_empty() {
            super::Visibility::Available
        } else {
            super::Visibility::Unavailable
        },
        exclusions,
        effective_sensitivity,
    }
}

pub(super) fn append_exclusion(
    mut exclusions: alloc::vec::Vec<super::Exclusion>,
    item: &super::Item,
    reason: super::Reason,
    bound: usize,
) -> alloc::vec::Vec<super::Exclusion> {
    if exclusions.is_empty() {
        exclusions.reserve(bound);
    }
    debug_assert!(exclusions.len() < bound);
    exclusions.push(super::Exclusion {
        content: item.content,
        reason,
    });
    exclusions
}

fn decide_well_formed(request: &super::Request, items: &[super::Item]) -> super::Decision {
    debug_assert!(!items.is_empty());
    debug_assert!(items[0].is_node);
    let mut exclusions = alloc::vec::Vec::new();
    let mut effective_sensitivity = neural_stream_memory_ir_contracts_core::Sensitivity::Public;
    for item in items {
        effective_sensitivity = effective_sensitivity
            .max(item.recorded.sensitivity)
            .max(item.current.sensitivity);
        if let Some(reason) = failure(request, item, &item.recorded, false)
            .or_else(|| failure(request, item, &item.current, true))
        {
            exclusions = append_exclusion(exclusions, item, reason, items.len());
        }
    }
    let node = &items[0];
    if (node.recorded.sensitivity < effective_sensitivity
        || node.current.sensitivity < effective_sensitivity)
        && !exclusions.iter().any(|item| item.content == node.content)
    {
        exclusions.insert(
            0,
            super::Exclusion {
                content: node.content,
                reason: super::Reason::Sensitivity,
            },
        );
    }
    let visibility = if exclusions.is_empty() {
        super::Visibility::Available
    } else {
        super::Visibility::Unavailable
    };
    super::Decision {
        visibility,
        exclusions,
        effective_sensitivity,
    }
}
