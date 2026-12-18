# neural-stream-memory-ir-core

`neural-stream-memory-ir-core` is the alloc-only research-pilot functional core
for typed evidence-input admission, exact replay and duplicate control,
matched task-memory benefit selection, authority-bound protocol sessions,
idempotent delivery and effect plans, explicit actor locations,
epoch-fenced actor recovery, learned patch
validation, family-disjoint corpora, matched evaluation, role-separated
promotion planning, looped-model source admission, recurrent-work accounting,
escalation, and adapter decisions, runtime memory-coordination views, typed
action proposals, deterministic action admission, rollout epoch fences,
coordinator activation, correctness-first arm selection, progress-evidence and
memory-necessity classification, the integrated pilot composition identity,
observed predecessor chain, stage-specific effect admission, crash-recovery
classification, and matched four-arm selection, the deployment profile
(topology, trust map, identities, network paths, and effect ceilings),
identity-drift traffic admission, protected-effect authority under external
key custody and fail-closed revocation freshness, canary traffic admission and
verified-predecessor rollback, redacted observation export, incident-action
admission, indicator thresholds, and the operations coverage gate. The
independent sibling `../memory-ir-contracts-core/` owns typed artifact envelopes,
family payload contracts, compatibility policy, migration plans, and canonical
domain types including shared query/linker sensitivity.
`../memory-ir-planner-core/` owns pure graph invalidation plans.
`../memory-ir-policy-core/` owns content-bound conflict decisions and reopening;
this pilot does not depend on or re-export it. `../memory-ir-image-core/` owns
task-memory admission, dependency closure, bounded linking, and non-canonical
views, without pilot or query dependencies. `../memory-ir-store-core/` owns
immutable repository epochs, transitions, replay, rollback, and recovery
decisions, inward to contracts and the existing planner relation type.
`../memory-ir-query-core/` owns pure epoch-bound query planning, paging,
recall validation, provenance validation and accelerator conformance, inward
to contracts, the planner's dependency edges, and store.
This pilot keeps only the distinct `memory_benefit` matched-arm evaluator. It
depends inward on contracts, planner, image, store, and query cores;
`../memory-ir-shell/` composes these cores directly and owns JSON fixture
translation, repository and query ports, protected effects, and receipts.

The `summary_zoom` boundary joins the accepted query and task-image policies
for one explicit read. `prepare` rejects a missing or zero epoch, an epoch that
differs from the query epoch, and inconsistent principal, time, scope,
sensitivity, authority, or policy facts before any query plan exists.
`complete` requires the returned page to be bound to that plan and strictly
ordered by content identity and artifact id, and the task-image candidates to
match its records' metadata one to one in that order, then calls the
task-image linker. The result is an audit-only plan, not a principal-facing
disclosure or a coverage claim. It builds no summary and grants no authority.

The audit plan retains the authorized page records and selected dependency
edges for the bounded hierarchy. `summary_zoom::coverage::prepare` selects
metadata-eligible leaves in chronology and content-identity order using the
accepted task image, dependency closure, and integer context-token, leaf, and
work limits before the shell reads source bytes. `coverage::complete` then
accounts for each bounded page record as covered or explicitly excluded,
without rerunning selection; missing or denied bytes cannot become leaves.
Integer fanout and depth limits also bound the resulting groups.
Proposed grouping nodes contain exact child indices and descendant intervals,
not model text or persistent candidate identities. Independent-manifest
validation rejects omitted equal-time children and refuses a complete grouped
interval from a partial query. Audit exclusions retain exact artifact IDs;
the coarse principal visibility includes no hidden IDs, counts, positions,
or continuation. The pure plan does not read bytes, call a model, create a
candidate summary, persist content, or certify the unscanned interval.
`admission::decide_source` evaluates a real raw source's separately recorded
and current policy facts without relabeling it as a candidate node.
`coverage::bind_candidate` compares an already inspected canonical candidate's
policy, ordered exact descendant spans, and range extrema against a
structural group; it refuses partial work, any unknown-chronology exclusion,
and a known excluded member in that group. The original source epoch and
generation authority need not equal the read epoch and current decision;
the shell must independently recheck both epochs and fresh authority before
calling this pure structural comparison. A structural group's
chronological extrema do not certify a complete repository interval or turn
the group into truth. This core cannot authenticate a caller-supplied plan;
the shell must rebuild it from an authoritative query at binding time.

`summary_zoom::invalidation` checks each exact raw artifact/content version
against a complete graph supplied at the explicit read epoch. A predecessor
targeted by a repository `Supersedes` edge, a retracted or disabled version,
and a changed content identity all fail closed, even when historical bytes
remain retained. Its `affected` function delegates the changed artifact's
dependent closure to the accepted invalidation planner, combining repository
edges with verified source-to-candidate and candidate-to-cache lineage from
immutable manifests. Its `retracted_artifact` root must itself be disabled or
re-evaluated alongside the returned steps; only reachable ancestors and
cached-projection nodes are affected, not their sibling branches. Neither
graph observation nor disabling a physical cache is a core effect; graph
completeness and manifest witness are the shell adapter's responsibility.
Every candidate/cache version in a complete graph requires an incoming
lineage witness whose complete child set exactly matches its dependency
edges; readback also compares **all** direct candidate edges against the
independently verified original source page. A partially omitted candidate
child or cache dependency cannot silently yield an empty affected closure.
`summary_zoom::invalidation::retention::required_copies` uses that witnessed
dependent closure to inventory the original source, each affected candidate
payload and separate canonical manifest, and each cached projection. A
generated manifest includes the exact rendered source input and model output;
excluding it would leave source-derived bytes outside retention accounting.
An unrelated sibling is not part of the affected closure. This is a bounded
identity plan, not an observation that routes stopped or any bytes were deleted.

`summary_zoom::zoom::plan` pages the exact ordered leaves of a complete
content-bound candidate, with explicit positive item and span-byte limits and
an upfront full-source verification allowance of 4 MiB per descendant.
An optional prior boundary must identify the precise preceding leaf; the
planner selects bounded consecutive leaves without source reads. The shell
binds the cursor to principal, epoch, full filter values, ordering, policy,
node, and limits and separately obtains fresh authority on every page.
Neither a cursor nor the candidate's historical authority decision authorizes
a current read. The work allowance covers source-byte verification, not a
model, a durable source store, or a complete repository scan.

`summary_zoom::validate_structure` checks caller-supplied candidate-summary
lineage; `summary_zoom::validate` also checks the proposed role and a query
page. A `RawLeaf` binds a child identity to an immutable source content
identity, a half-open byte span, and a chronology key. A `Candidate` is an
untrusted model-derived candidate, never a verified claim or an observation.
It binds the repository epoch, canonical content and ordered-manifest
identities, ordered children and leaves, chronological coverage, compiler
version and configuration, policy, authority decision, sorted test references,
and declared information loss and uncertainty. Structure validation rejects
missing, zero, duplicate, misordered, or over-limit lineage facts, an empty or
reversed span, and coverage that differs from the leaves. `validate` also
rejects an observation or verified-claim role, requires the given policy and
authority decision, and requires a complete, untruncated page whose epoch,
source identities, and chronology keys match the leaves in order. The core
cannot see source bytes, so it does not check a span against the available
source; the shell does. It generates no text, hashes no bytes, reads no store,
and grants no truth or authority.

`summary_zoom::generation` holds the pure parts of bound summary generation.
`bounded_length` rejects an empty or over-64 child list, or a framed size over
`MAX_BYTES`, from the template and span lengths alone, before any source is
read. `render` frames exactly the supplied ordered child bytes with a declared
literal `Template`: the prefix, then each child as its little-endian 64-bit
length and bytes with the separator between children, then the suffix. A
`Record` holds the repository parent of the commit, the canonical ordered
input-manifest bytes, the template, the exact rendered input, the model
revision, the complete `Decoding` parameters with an explicit seed, and the
exact raw output, each with its identity. `validate` checks only structure:
nonempty children with one leaf each, nonempty bounded manifest, input, and
output bytes, a bounded template, nonzero identities and parent, a positive
output-token limit, and temperature and top-p of at most one million parts per
million. It hashes no bytes, calls no model, and reads no store; the shell
computes and checks every identity.

`summary_zoom::admission::decide` is an effect-free, fail-closed decision over
the exact candidate node and every ordered descendant. The shell must supply
independently observed epoch-recorded (or explicitly prospective node) and
fresh current facts, their reviewed source-use/purpose/retention policy
identities, the immutable epoch's record-time cutoff, and the authenticated
principal's scope, valid time, and sensitivity ceiling. Both observations must
admit authority, scope, derivation and exposure use/purpose, retention,
bitemporal validity, dependency status, and resolved conflict state. Unknown
use, open conflict, stale or revoked authority, and a node labeled less
sensitive than a descendant all deny the operation. The decision accumulates
exact identities and first reasons only for a restricted audit channel; its
principal visibility is a single `Unavailable` value with no target identities
or exclusion count. The allow path does not allocate an exclusions buffer.
This pure core neither authenticates observations nor reads or purges content;
`Withdrawn` is not proof of physical deletion. The accepted
`retention::decide` now requires an explicit authoritative completeness fact,
the source's observed primary copy, and an observed physical location for
every required source/summary/manifest/cache byte identity before a whole
purge plan can be marked inventory-complete. Each location binds its own
content identity so derivative deletion cannot silently target source bytes
instead; a cache-only operation remains cache eviction, not payload purge.
Even a complete plan is never an observed effect. The shell provides bounded
file-backed non-Git custody and guarded, observed private-copy unlink; neither
creates authoritative original-repository admission. There is no deployed
end-to-end production retention service, global physical-location inventory,
persisted hierarchy, deployed policy adapter, or benchmark claim.

`summary_zoom::storage::decide` accepts explicit per-byte source and derivative
rights, review and content identities, current status, effective sensitivity,
purge eligibility, and epoch-recorded/current retention. An unreviewed right,
unknown status, expired authority, revoked use, or derived sensitivity below
its sources denies storage; a purge-eligible source requires purge-eligible
derivatives. Only every-item synthetic or rights-cleared, public,
non-purge-eligible material under explicit export authority can become a
Git-tracked fixture. `GovernedOnly` is a plan, not an observed write.
`audit_allowed` separately admits metadata-only location inventory under
fresh identity-, review-, policy-, and decision-matched audit grants even after
withdrawal or purge. It never grants byte reads or a deletion-complete claim.
Review and rights facts are externally supplied, not authenticated by a
content digest or by a public sensitivity label.

The crate owns deterministic domain meaning only. It does not read files,
parse JSON, hash bytes, read clocks, call models, persist artifacts, execute
effects, or decide promotion. Shells must supply validated identities, time
facts, schema and repository policies, source authentication, admission and
repository authority, provenance, sensitivity, query filters, continuations,
bounds, adapter records, protocol identities, and authority facts explicitly.
The core emits accept, reject, quarantine, replay,
query, paging, delivery, effect, recovery, candidate patch, evaluation,
promotion, and persistence plans. It never executes them. Model notes remain
untrusted, and CandidateClaim cannot become VerifiedClaim through patch typing.
A learned patch neither creates nor changes a LatentEncoding: a latent store
comes only from its encoding pipeline.
Unknown payload versions and incompatible references fail closed.

This is the Neural Stream research pilot. Its local sibling dependencies are for
repository development only, not published dependency contracts. No
component is released or granted effect authority by this split.

```bash
cargo test --manifest-path rust/memory-ir-core/Cargo.toml --workspace --all-targets --all-features
cargo check --manifest-path rust/memory-ir-core/Cargo.toml --package neural-stream-memory-ir-core --lib
```
