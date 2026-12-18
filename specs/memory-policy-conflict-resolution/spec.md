# Memory Policy Conflict Resolution Specification

## Purpose

Defines the `memory-policy-conflict-resolution` capability.

This text was copied from `OnixResearch/neural-stream`
`.cairn/specs/memory-policy-conflict-resolution/spec.md` at `21541065`, where
the 2026-11-01 split left it as a historical record. It is maintained here, and
later amendments land with the code they govern.

## Requirements

### Requirement: Content-bound memory policy
r[memory_policy.contract] Every memory decision MUST use a validated content-bound policy that defines source scopes, temporal rules, conflict grouping, support treatment, resolver capabilities, abstention, reopening, and stable ordering. A request that names the all-zero absent identity as its policy identity names no policy and MUST be rejected.

#### Scenario: Policy identity is absent
- GIVEN a conflict-resolution request without an exact policy identity
- WHEN the decision core runs
- THEN the request is rejected before a resolution is planned

#### Scenario: Policy is bound to the absent identity
- GIVEN a validated policy and a request that both name the all-zero identity
- WHEN the decision core runs
- THEN the request is rejected as one without a policy identity

### Requirement: Explicit conflict states
r[memory_policy.states] Conflict policy MUST represent open, resolved, abstained, and reopened states as explicit transitions and MUST preserve the claims and evidence behind every state.

#### Scenario: Resolution selects one claim
- GIVEN two retained incompatible claims and sufficient admitted support for one
- WHEN an authorized resolution succeeds
- THEN a new resolution artifact identifies both claims and the selected policy basis

### Requirement: Separate decision dimensions
r[memory_policy.separation] Authority, confidence, salience, support, and counterexamples MUST remain separate values, and no value MAY substitute for another during resolution.

#### Scenario: Highly salient claim lacks support
- GIVEN a claim with maximum salience and insufficient support
- WHEN conflict resolution runs
- THEN salience cannot cause the claim to win

### Requirement: Authority-bound resolution
r[memory_policy.authority] Resolution MUST require current resolver authority, exact conflict and evidence identities, and policy-permitted support, and a model recommendation MUST NOT grant resolver authority. A decision MUST be rejected when a conflict, claim, evidence, transition, event, authority-decision, or prior-transition identity it binds is the all-zero absent identity, so that absent evidence never counts as support. Every claim that lists one evidence identity, as support or as a counterexample, MUST report the same admission, retraction, and validity facts for it, and a request whose claims disagree MUST be rejected, so that no decision depends on the order of its claims. Evidence MUST be an artifact other than the claim it bears on, the conflict, and the conflict's own transitions (the prior state's transition artifact and the resolution a reopened prior state excluded), and a request in which a claim lists its own identity, the conflict identity, or one of those transition identities as support or as a counterexample MUST be rejected, whatever facts that entry reports, so that no claim supports or vetoes itself.

#### Scenario: Model selects its preferred claim
- GIVEN a model recommendation with no resolver capability
- WHEN the recommendation enters the resolution operation
- THEN it remains advisory and the conflict stays unresolved

#### Scenario: Absent evidence completes the minimum support
- GIVEN a claim one of whose two support artifacts is the all-zero absent identity, under a policy that requires two
- WHEN conflict resolution runs
- THEN the request is rejected instead of resolving for that claim

#### Scenario: Claims disagree about one evidence artifact
- GIVEN a resolved conflict whose two claims both list one evidence artifact, retracted in one claim and current in the other
- WHEN reopening is decided with the claims in either order
- THEN the request is rejected instead of reopening only when the retracting claim comes first

#### Scenario: A claim cites itself as support
- GIVEN a claim with one admitted support artifact, under a policy that requires two
- WHEN the claim also lists its own identity, or the conflict identity, as support
- THEN the request is rejected instead of resolving for that claim

#### Scenario: A claim cites the conflict's own reopening as support
- GIVEN a reopened conflict whose claim has one admitted support artifact, under a policy that requires two
- WHEN the claim also lists the reopening, or the resolution it excluded, as support
- THEN the request is rejected instead of resolving for that claim

### Requirement: Deterministic reopening
r[memory_policy.reopening] Evidence retraction, support invalidation, temporal expiry, or incompatible policy drift MUST reopen or re-evaluate affected resolutions deterministically. A resolution whose recorded evidence, selected claim, policy, and validity all still hold MUST also reopen before further use when current policy, applied to the current claims, no longer selects its claim, as when a counterexample now vetoes it or another claim's valid support now matches or exceeds its own; that changed selection MUST be reported as the reason only when no other reason applies.

#### Scenario: Selected support is retracted
- GIVEN a resolved conflict whose selected claim depends on one support artifact
- WHEN that support artifact is retracted
- THEN the resolution becomes reopened or pending re-evaluation before further use

#### Scenario: Competing claim gains support
- GIVEN a resolved conflict whose selected claim keeps all of its admitted support
- WHEN another claim's valid support grows to match or exceed it
- THEN the resolution reopens for a changed selection before further use

#### Scenario: Counterexample arrives after resolution
- GIVEN a resolved conflict under a policy in which one valid counterexample vetoes a claim
- WHEN a current counterexample to the selected claim arrives
- THEN the resolution reopens for a changed selection before further use

### Requirement: Reviewed policy export
r[memory_policy.export] Human-authored policy MUST use reviewed Nickel input and deterministic export, and the consumer MUST revalidate generated policy before domain use.

#### Scenario: Generated policy bypasses validation
- GIVEN syntactically valid exported policy with an invalid temporal bound
- WHEN the consumer loads it
- THEN Rust validation rejects the policy before any decision

### Requirement: Resolution conformance tests
r[memory_policy.tests] Tests MUST cover resolution, abstention, equal support, counterexamples, missing authority, expired authority, evidence retraction, policy drift, deterministic ties, and reopening, including reopening on a changed selection, absent identities, evidence facts that disagree across claims, and evidence that names its own claim, the conflict, or the conflict's own transitions.

#### Scenario: Abstention fixture is absent
- GIVEN a suite without an insufficient-evidence case
- WHEN the policy gate runs
- THEN the gate remains incomplete

### Requirement: Scoped policy receipt
r[memory_policy.receipt] A receipt MUST bind source policy, exported identity, claims, evidence, authority facts, transitions, tests, results, and non-claims with BLAKE3.

#### Scenario: Conflict resolves under one policy
- GIVEN one conflict passes all frozen checks
- WHEN the receipt is published
- THEN it claims only the observed policy transition and no outside-world truth
