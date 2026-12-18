# Memory Artifact Payloads Specification

## Purpose

Defines the `memory-artifact-payloads` capability.

This text was copied from `OnixResearch/neural-stream`
`.cairn/specs/memory-artifact-payloads/spec.md` at `6485440e`, where the
2026-11-01 split left it as a historical record. It is maintained here, and later
amendments land with the code they govern.

## Requirements

### Requirement: Explicit artifact families
r[memory_payloads.families] The domain MUST define explicit payload types for evidence, episodes, candidate claims, verified claims, conflicts, hypotheses, rules, skills, training requests, training sets, parametric patches, task images, and activations. It MUST also define one for learned latent encodings, the manifest reference of a learned latent memory store: persistent encodings of admitted sources, made by trained encoder and retriever weights and read through query-time rows by a frozen reader model, rows that stay opaque to the IR.

#### Scenario: Candidate claim is decoded as verified
- GIVEN bytes that declare a candidate claim payload
- WHEN an adapter requests a verified claim value
- THEN decoding fails with the expected and observed artifact families

### Requirement: Family-specific invariants
r[memory_payloads.invariants] Each payload family MUST validate its required domain fields in a deterministic alloc-only core and MUST NOT contain transport, storage, provider, SDK, tensor-runtime, or framework values. Each family MUST be validated by its own rules, never by another family's. A latent encoding MUST bind the identity of the store manifest it represents and at least one evidence reference to an admitted source it encodes, of any family except activations and latent encodings: a store encodes persistent sources, not transient activation state or another store's encoding.

#### Scenario: Rule omits its declared inputs
- GIVEN a symbolic rule without an input contract
- WHEN payload validation runs
- THEN the core rejects the rule before repository admission

#### Scenario: Latent encoding omits its store manifest
- GIVEN a latent encoding that binds the sources it encodes but no store manifest identity
- WHEN payload validation runs
- THEN the core rejects the latent encoding before repository admission

### Requirement: Typed content-bound references
r[memory_payloads.references] Every payload reference MUST bind the expected artifact family and content identity, and compiler, policy, evidence, predecessor, and test references MUST remain distinct roles.

#### Scenario: Skill test points to an episode
- GIVEN a skill whose test reference resolves to an episode family
- WHEN reference validation runs
- THEN validation rejects the family mismatch

### Requirement: Explicit version compatibility
r[memory_payloads.versioning] Every payload MUST bind a schema version, and policy MUST define deterministic read, write, migrate, and reject decisions for each supported source and target version.

#### Scenario: Reader sees an unknown version
- GIVEN a payload version absent from the compatibility policy
- WHEN admission runs
- THEN admission rejects the payload without guessing a compatible shape

### Requirement: Non-destructive migration plan
r[memory_payloads.migration] Migration MUST create a new content identity linked to the immutable predecessor, MUST preserve rollback lineage, and MUST NOT rewrite historical bytes or execute persistence in the core.

#### Scenario: Migration changes semantic meaning
- GIVEN a source payload and a requested target version with no admitted semantic mapping
- WHEN migration planning runs
- THEN the planner rejects the migration and emits no write plan

### Requirement: Canonical Kamacite interchange
r[memory_payloads.interchange] Shell adapters MUST use admitted Kamacite nominal identities and canonical packed Preserves bytes for interchange, and JSON MUST remain a non-canonical inspection projection.

#### Scenario: JSON order changes
- GIVEN two JSON inspections with different object-key order
- WHEN identities are compared
- THEN neither JSON byte sequence replaces the canonical Preserves identity

### Requirement: Positive and negative conformance tests
r[memory_payloads.tests] Tests MUST cover every family, required field, reference role, supported version, unknown version, valid migration, rejected migration, canonical projection, and JSON non-authority case.

#### Scenario: Negative family fixture is removed
- GIVEN a conformance suite without a family-mismatch fixture
- WHEN the payload gate runs
- THEN the gate remains incomplete

### Requirement: Scoped payload receipt
r[memory_payloads.receipt] A receipt MUST bind payload policy, schema versions, fixtures, migration plans, interchange identities, results, and non-claims with BLAKE3.

#### Scenario: All payload fixtures pass
- GIVEN every frozen payload fixture passes
- WHEN the receipt is published
- THEN it claims payload conformance only and no truth, usefulness, persistence, or promotion result
