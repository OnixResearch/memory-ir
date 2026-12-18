/// Classification supplied by the external trace adapter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Disclosure {
    /// Public operation counters, not task outcomes.
    PublicCounter,
    /// Credential-bearing content.
    Credential,
    /// Hidden task or result content.
    Hidden,
}

/// Linked source span. Raw payloads never enter a proposer view.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Span {
    /// Immutable evidence identity.
    pub evidence: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// External disclosure classification.
    pub disclosure: Disclosure,
    /// Raw input bytes to discard from the candidate view.
    pub raw: alloc::vec::Vec<u8>,
    /// Public parent work counter, not a score.
    pub parent_count: u32,
    /// Public candidate work counter, not a score.
    pub candidate_count: u32,
}

/// Bounded difference row. No arbitrary text or bytes can be represented.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TraceView {
    /// Retained source linkage after redaction.
    pub evidence: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Public counters, absent for protected spans.
    pub counters: Option<(u32, u32)>,
}

/// Scoped advisory failure summary, never an admission input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Risk {
    /// Exact evaluated cohort.
    pub cohort: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// All retained branches in this cohort.
    pub samples: u32,
    /// Rejected branches. This does not authorize future rejection.
    pub rejections: u32,
}

/// Bounded role-authorized redaction with exact evidence linkage.
///
/// Spans must name distinct evidence in ascending order, as other evidence
/// lists do, so one identity cannot be both disclosed and hidden and the
/// bounded prefix depends only on the spans supplied.
// r[impl memory_compiler_successor.traces]
pub fn trace_view(
    spans: &[Span],
    is_role_authorized: bool,
    limit_items: neural_stream_memory_ir_contracts_core::ItemCount,
) -> Result<alloc::vec::Vec<TraceView>, crate::successor::Error> {
    const MAX_ITEMS: usize = 16;
    const MAX_RAW_BYTES: usize = 1024;
    let end_index =
        usize::try_from(limit_items.items()).map_err(|_| crate::successor::Error::InvalidCount)?;
    if !is_role_authorized {
        return Err(crate::successor::Error::AccessDenied);
    }
    if spans.len() > MAX_ITEMS || end_index == 0 || end_index > MAX_ITEMS {
        return Err(crate::successor::Error::InvalidCount);
    }
    let mut views = alloc::vec::Vec::with_capacity(spans.len().min(end_index));
    for span in spans {
        crate::successor::validation::required(span.evidence)?;
        if span.raw.len() > MAX_RAW_BYTES {
            return Err(crate::successor::Error::InvalidCount);
        }
        if views.len() == end_index {
            continue;
        }
        let counters = if matches!(span.disclosure, Disclosure::PublicCounter) {
            Some((span.parent_count, span.candidate_count))
        } else {
            None
        };
        views.push(TraceView {
            evidence: span.evidence,
            counters,
        });
    }
    // As for other evidence lists, every span is validated before their order.
    if spans
        .windows(2)
        .any(|pair| pair[0].evidence >= pair[1].evidence)
    {
        return Err(crate::successor::Error::InvalidReferences);
    }
    debug_assert!(views.len() <= end_index);
    debug_assert!(views.len() <= spans.len());
    Ok(views)
}

/// Derive a cohort-bound advisory rejection count from retained branches.
pub fn surface_risk(
    cohort: neural_stream_memory_ir_contracts_core::ContentIdentity,
    branches: &[super::Branch],
    family: super::Family,
) -> Result<Risk, crate::successor::Error> {
    crate::successor::validation::required(cohort)?;
    if branches.len() > 8 {
        return Err(crate::successor::Error::InvalidCount);
    }
    let mut risk = Risk {
        cohort,
        samples: 0,
        rejections: 0,
    };
    for branch in branches {
        if branch.family != family {
            continue;
        }
        risk.samples = risk.samples.saturating_add(1);
        if branch.score.is_none() {
            risk.rejections = risk.rejections.saturating_add(1);
        }
    }
    debug_assert!(risk.rejections <= risk.samples);
    debug_assert!(risk.samples <= 8);
    Ok(risk)
}
