# Memory Repository Query Package Specification

## Purpose

Defines the `memory-repository-query-package` capability.

This text was copied from `OnixResearch/neural-stream`
`.cairn/specs/memory-repository-query-package/spec.md` at `21541065`, where the
2026-11-01 split left it as a historical record. It is maintained here, and
later amendments land with the code they govern.

## Requirements

### Requirement: One deterministic query package owner
r[query_extraction.boundary] After store extraction, query planning, authority and recall validation, scan/paging, provenance validation, and accelerator comparison with direct conformance MUST live only in an independent `no_std + alloc` query package inward to contracts, the store's exact epoch identity, and the planner's dependency edges. Pilot and shell callers MUST use the new owner directly, without a pilot query module, alias, re-export, or copied epoch type. The application domain's pure `Request`, `Plan`, `Record`, `Provenance`, and policy `Error` MUST stay query-core-owned; shell application `RepositoryPort`, `ScanObservation`, `Response`, and `OperationFailure`, repository/receipt ports, storage/index/cache access, and operation receipts MUST stay shell-owned. Adapters MUST keep vendor database, index, cache, and protocol values outside the query core.

#### Scenario: Authorized plan reaches shell-owned port
r[query_extraction.boundary.port]
- GIVEN a valid epoch-bound query request
- WHEN the shell executes the pure plan against its repository port
- THEN deterministic query policy lives in the new core and repository effects stay in the shell

### Requirement: Real query and negative-fact behavior preserved
r[query_extraction.behavior] The actual query fixture MUST be byte-identical under the same pre/post input; rejected unauthorized fields, stale continuations and index/cache disagreement MUST still fail closed. All seventeen existing summary-zoom negative fact mutations MUST remain real with their pre-read, atomicity and audit assertions through a typed helper.

#### Scenario: Fixture byte parity and denied creation
r[query_extraction.behavior.fixture]
- GIVEN pre-extraction query fixture bytes and seventeen prohibited descendant/node facts
- WHEN the migrated shell runs the same query and summary-zoom conformance
- THEN query output is byte-identical and each mutation denies creation without premature source read or atomic effect

### Requirement: Reviewed inward query edges
r[query_extraction.edges] Query core MUST depend inward only on contracts core, planner core, and store core with default features disabled; pilot MAY depend inward on query. FCIS and Onix MUST reject outward, reverse, Git, feature-forwarding, dev, and build edges.

#### Scenario: Query imports pilot or shell
r[query_extraction.edges.outward]
- GIVEN a query manifest with a pilot or shell dependency
- WHEN FCIS and Onix inspect it
- THEN both reject the new outward edge

### Requirement: Maintained query and regression gates
r[query_extraction.gates] Query core MUST pass independent format, direct tests, strict lint, `no_std` and wasm32 checks plus pinned deterministic-core Octet against an observed `src/query/model.rs` query-binding function-address baseline. The previously failing pilot deterministic-core and shell bounded-systems profiles MUST be rerun against current source.

#### Scenario: Missing query baseline
r[query_extraction.gates.baseline]
- GIVEN a standalone query package without a current observed baseline
- WHEN pinned Octet runs
- THEN the profile fails closed

### Requirement: Complete binding with denied release
r[query_extraction.binding] The source-bound pure-core closure MUST bind query package metadata, lock, baseline, source, and tests, and the query runner MUST stop referring to removed pilot query files. The query candidate MUST point to its standalone package and remain denied for sibling paths. Its owner-change-open hold MUST apply only while the extraction owner is active; archiving MUST clear only that owner-open hold, not the sibling-path denial, `publish = false`, or unobserved-reachability hold. Historical receipts MUST NOT be rewritten from uncommitted source.

#### Scenario: Narrow query core is not a release
r[query_extraction.binding.unreleased]
- GIVEN an active query extraction with contracts/planner/store sibling paths
- WHEN component admission reviews its package
- THEN admission denies ambient paths and unreviewed dependencies without claiming publication or an independent consumer

### Requirement: Director-held source review and rebind
r[query_extraction.review] The exact uncommitted query cutover and local proof MUST be handed to the director before committing or restamping evidence.

#### Scenario: Historical receipt stays frozen
r[query_extraction.review.handoff]
- GIVEN passing local query checks but historical committed-source receipts
- WHEN the director reviews exact file status
- THEN the query change stays active, previous receipts remain unchanged, and no release is inferred

### Requirement: Committed-source evidence rebind
r[query_extraction.rebind] A committed-source evidence rebind MUST require separate authorization and preserve historical receipts.

#### Scenario: No authorized rebind
r[query_extraction.rebind.awaiting_authorization]
- GIVEN only uncommitted local query source
- WHEN the query evidence runner requires committed inputs
- THEN no historical report or receipt is restamped

### Requirement: Source-bound closeout
r[query_extraction.closeout] The change MUST stay active until source-bound assurance passes; internal extraction MUST NOT complete stable publication.

#### Scenario: Local source gates without committed assurance
r[query_extraction.closeout.local_only]
- GIVEN passing query source gates but previous committed-source receipts
- WHEN the change lifecycle is evaluated
- THEN the extraction stays active and the publication gates remain separate
