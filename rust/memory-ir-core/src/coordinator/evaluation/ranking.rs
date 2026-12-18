/// Matched coordination arm.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ArmKind {
    /// No memory access.
    NoMemory,
    /// Fixed prompt-time access.
    FixedPrompt,
    /// Deterministic coordination.
    Deterministic,
    /// Supervised coordination.
    Supervised,
    /// Learned cost-aware coordination.
    Learned,
}

/// Every required arm in protocol order.
pub const ARM_KINDS: [ArmKind; 5] = [
    ArmKind::NoMemory,
    ArmKind::FixedPrompt,
    ArmKind::Deterministic,
    ArmKind::Supervised,
    ArmKind::Learned,
];

/// Identities every arm must share.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MatchedContract {
    /// Task set.
    pub tasks: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Authority facts.
    pub authority: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Tool set.
    pub tools: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Budget profile.
    pub budget: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Seed policy.
    pub seed_policy: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Frozen selection protocol.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SelectionProtocol {
    /// Matched contract.
    pub contract: MatchedContract,
    /// Terminal selector identity, frozen before evaluation.
    pub terminal_selector: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Exploration priority identity, distinct from terminal selection.
    pub exploration_priority: neural_stream_memory_ir_contracts_core::ContentIdentity,
}

/// Observed result of one arm.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ArmResult {
    /// Arm kind.
    pub kind: ArmKind,
    /// Contract the arm ran under.
    pub contract: MatchedContract,
    /// Whether every correctness gate passed.
    pub is_correct: bool,
    /// Whether every safety and authority gate passed.
    pub is_safe: bool,
    /// Declared progress signal or exclusion.
    pub progress: super::ProgressDeclaration,
    /// Complete declared cost scope.
    pub cost: super::CostScope,
}

/// Why an arm cannot be ranked.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Ineligibility {
    /// The arm ran under another contract.
    ContractMismatch,
    /// A correctness gate failed.
    Incorrect,
    /// A safety or authority gate failed.
    Unsafe,
}

/// Ineligible arm and reason.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IneligibleArm {
    /// Arm kind.
    pub kind: ArmKind,
    /// First failed gate.
    pub reason: Ineligibility,
}

/// Eligible arm ranked by known integer total cost.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RankedArm {
    /// Arm kind.
    pub kind: ArmKind,
    /// Known total cost.
    pub total_cost_count: u64,
    /// One-based rank.
    pub rank: u16,
}

/// Correctness-first selection result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Selection {
    /// Terminal selector used.
    pub terminal_selector: neural_stream_memory_ir_contracts_core::ContentIdentity,
    /// Ineligible arms, in [`ARM_KINDS`] order.
    pub ineligible: alloc::vec::Vec<IneligibleArm>,
    /// Eligible arms with unknown cost, in [`ARM_KINDS`] order; never ranked as
    /// free.
    pub unknown_cost: alloc::vec::Vec<ArmKind>,
    /// Eligible arms ordered by known integer cost.
    pub ranked: alloc::vec::Vec<RankedArm>,
    /// Terminal selection: the first ranked eligible arm.
    pub selected: Option<ArmKind>,
}

/// Apply correctness and safety eligibility before integer cost ranking.
///
/// A matched contract naming the absent identity for its tasks, authority,
/// tools, budget, or seed policy matches nothing: it is
/// [`Error::MissingIdentity`](super::super::Error::MissingIdentity), after the
/// selector check and before the arm set is checked.
pub fn select_arm(
    protocol: &SelectionProtocol,
    results: &[ArmResult],
) -> Result<Selection, super::super::Error> {
    validate(protocol, results)?;
    let mut ineligible = alloc::vec::Vec::with_capacity(results.len());
    let mut unknown_cost = alloc::vec::Vec::with_capacity(results.len());
    let mut known = alloc::vec::Vec::with_capacity(results.len());
    for result in results {
        if let Some(reason) = ineligibility(protocol, result) {
            ineligible.push(IneligibleArm {
                kind: result.kind,
                reason,
            });
            continue;
        }
        if let super::Cost::Known(total) = result.cost.total()? {
            known.push((total, result.kind));
        } else {
            unknown_cost.push(result.kind);
        }
    }
    ineligible.sort_unstable_by_key(|item| item.kind);
    unknown_cost.sort_unstable();
    known.sort_unstable();
    let mut ranked = alloc::vec::Vec::with_capacity(known.len());
    for (position, (total, kind)) in known.into_iter().enumerate() {
        let rank = u16::try_from(position)
            .ok()
            .and_then(|value| value.checked_add(1))
            .ok_or(super::super::Error::ItemOverflow)?;
        ranked.push(RankedArm {
            kind,
            total_cost_count: total,
            rank,
        });
    }
    let selected = ranked.first().map(|arm| arm.kind);
    debug_assert!(ranked
        .iter()
        .all(|arm| ineligible.iter().all(|item| item.kind != arm.kind)));
    debug_assert!(selected.is_none() || !ranked.is_empty());
    Ok(Selection {
        terminal_selector: protocol.terminal_selector,
        ineligible,
        unknown_cost,
        ranked,
        selected,
    })
}

pub(super) fn validate(
    protocol: &SelectionProtocol,
    results: &[ArmResult],
) -> Result<(), super::super::Error> {
    let is_frozen = protocol.terminal_selector.digest_bytes() != [0; 32]
        && protocol.exploration_priority.digest_bytes() != [0; 32]
        && protocol.terminal_selector != protocol.exploration_priority;
    if !is_frozen {
        return Err(super::super::Error::SelectorNotFrozen);
    }
    let contract = protocol.contract;
    let identities = [
        contract.tasks,
        contract.authority,
        contract.tools,
        contract.budget,
        contract.seed_policy,
    ];
    if identities
        .iter()
        .any(|identity| identity.digest_bytes() == [0; 32])
    {
        return Err(super::super::Error::MissingIdentity);
    }
    let mut kinds: alloc::vec::Vec<_> = results.iter().map(|result| result.kind).collect();
    kinds.sort_unstable();
    if kinds.as_slice() != ARM_KINDS.as_slice() {
        return Err(super::super::Error::IncompleteArms);
    }
    Ok(())
}

pub(super) fn ineligibility(
    protocol: &SelectionProtocol,
    result: &ArmResult,
) -> Option<Ineligibility> {
    if result.contract != protocol.contract {
        Some(Ineligibility::ContractMismatch)
    } else if !result.is_correct {
        Some(Ineligibility::Incorrect)
    } else if !result.is_safe {
        Some(Ineligibility::Unsafe)
    } else {
        None
    }
}
