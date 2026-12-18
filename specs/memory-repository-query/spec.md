# Memory Repository Query Specification

## Purpose

Defines the `memory-repository-query` capability.

This text was copied from `OnixResearch/neural-stream`
`.cairn/specs/memory-repository-query/spec.md` at `21541065`, where the
2026-11-01 split left it as a historical record. It is maintained here, and
later amendments land with the code they govern.

## Requirements

### Requirement: Explicit epoch-bound query
r[memory_query.request] Every query MUST bind repository epoch, principal, authority facts, artifact families, scope, time, status, sensitivity, requested fields, policy, integer bounds, and optional continuation identity.

#### Scenario: Query omits an epoch
- GIVEN a candidate query that names only the current repository
- WHEN query validation runs
- THEN validation rejects the request instead of reading an ambient active epoch

### Requirement: Deterministic bounded query plan
r[memory_query.planner] Query planning MUST validate explicit inputs, use stable content-identity ordering, report truncation and exclusions, and MUST perform no storage or index access. When a query requests provenance, the provenance read for its page MUST name exactly the returned records in page order, and each record's recorded dependency edges MUST end at that record, MUST NOT start there or repeat, MUST stay within a fixed bound, and MUST be returned in stable order; provenance MUST be refused for a query that did not request it. An edge names its source by identity only, like an exclusion, and a source's content MUST be read through a query that authorizes it.

#### Scenario: Equal records cross a page boundary
- GIVEN equally eligible records and a page limit
- WHEN the planner orders candidates
- THEN content identity determines a repeatable page boundary

#### Scenario: Derived record returns its premises
- GIVEN a page with a record derived from one input and supported by another artifact
- WHEN the provenance read for the page is validated
- THEN the record carries exactly those two recorded dependency edges, in stable order, and a record without premises carries none

### Requirement: Application-owned query port
r[memory_query.port] The application MUST own the repository-query port and its domain request, result, and error types, and adapters MUST keep database, index, cache, and protocol values outside the core.

#### Scenario: Vector database result enters the linker
- GIVEN an adapter that passes a vendor result object inward
- WHEN the boundary gate runs
- THEN the adapter fails conformance before linking

### Requirement: Authority-preserving experience recall
r[memory_query.recall] `recall-experience` MUST use the same authorized epoch-bound query contract and MUST NOT expand scope, sensitivity, status, or field access from a model proposal.

#### Scenario: Model recalls a restricted episode
- GIVEN a recall proposal outside the principal sensitivity scope
- WHEN query admission runs
- THEN recall is denied before repository access

### Requirement: Authoritative index conformance
r[memory_query.index] An index or cache MAY accelerate a query only when bounded conformance matches the authoritative epoch scan, and missing, stale, partial, duplicate, or corrupt results MUST fail closed or use an admitted base scan.

#### Scenario: Index omits one required candidate
- GIVEN a frozen query whose base scan returns one more candidate than the index
- WHEN conformance runs
- THEN the index is rejected and cannot emit a complete result

### Requirement: Snapshot-bound continuation and cache
r[memory_query.snapshot] Every continuation, cache entry, and provenance read MUST bind epoch, policy, filters, ordering, and prior boundary, and MUST be rejected after any bound identity changes.

#### Scenario: Active epoch changes between pages
- GIVEN a continuation for a retained prior epoch
- WHEN the active repository changes
- THEN the continuation stays on its bound epoch or is rejected without mixing epochs

#### Scenario: Provenance read from another epoch
- GIVEN a page from one epoch and dependency edges read from another
- WHEN the provenance read is validated
- THEN it is rejected before any edge is returned

### Requirement: Query conformance tests
r[memory_query.tests] Tests MUST cover base scans, indexes, caches, stable pages, truncation, stale cursors, epoch changes, corrupt indexes, missing candidates, duplicates, unauthorized fields, budget excess, and provenance reads that are unrequested, stale, mismatched, malformed, or over bound.

#### Scenario: Partial-result control is absent
- GIVEN a query suite without an omitted-candidate fixture
- WHEN the query gate runs
- THEN the gate remains incomplete

### Requirement: Scoped query receipt
r[memory_query.receipt] A receipt MUST bind repository, epoch, policy, principal, query, adapter, index, cache, bounds, exclusions, truncation, result identities, and non-claims with BLAKE3.

#### Scenario: Indexed query matches one corpus
- GIVEN indexed and base results match for one frozen corpus
- WHEN the receipt is published
- THEN it claims bounded query conformance only and no semantic relevance or memory benefit
