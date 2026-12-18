# Memory IR derived-state evaluation harness

`neural-stream-memory-ir-derived-state-eval` is a source-only `no_std + alloc`
harness that measures whether derived memory state stays correct as evidence
evolves. It follows the method of MemDerive
([arXiv 2610.25373](https://arxiv.org/abs/2610.25373)): symbolic scenarios, gold
answers and derivation DAGs from a reference evaluator, failure diagnosis by
probing DAG nodes, and refresh and preservation tracked across checkpoints.

The system under test is this repository's cores, used as black boxes:
`plan_invalidation` decides which stored states a change invalidates,
`decide_conflict` keeps, reopens, or decides conflict resolutions, and the
epoch-bound query core (`plan`, `scan`, `provenance`) retrieves every context an
answer is read from and the provenance that context is gathered along. The
crate depends inward on contracts, planner, policy, store (for epoch
identities), and query; nothing depends on it. It answers issue #3.

```sh
scripts/verify.sh memory-ir-derived-state-eval
```

## Fixture model

A scenario (`fixture::Scenario`) is a finite set of artifacts, each one ground
atom `key = value`, a history of checkpoints, and tracked queries.

| Kind | Holds when |
|---|---|
| `Record` | introduced and not retracted; only events introduce or retract |
| `Materialized` | every `DerivedFrom` input holds; the repository stores it |
| `Computed` | every `DerivedFrom` input holds; derived at question time, never stored |
| `Resolution` | one of its `DerivedFrom` claims has strictly the most holding supports; its value is that claim's |

Edges use the planner's relations. Every kind also needs `minimum_support`
distinct holding `Supports` sources, and does not hold while any source of a
`Contradicts` or `Supersedes` edge into it holds. Events introduce or retract
records and link or unlink edges; each checkpoint's edges must be acyclic, so
negation is stratified. Validation fails closed: unknown names, a repeated
introduction or edge, a link to a record not yet introduced, a cycle, a
computed state feeding a stored one, and every resolution the conflict policy
could not decide (fewer than two claims, an input that is not a claim record,
an edge into it other than `DerivedFrom`, unequal or zero claim support, a
support requirement of its own, a claim set that changes later, one source
that both supports and contradicts a claim) are refused before anything is
evaluated. Bounds: 256 artifacts, 64 checkpoints, 64 queries, 1,024 events,
the conflict policy's own 64 for the claims of a resolution, a claim's
minimum support, and a claim's supports and counterexamples, and the query
core's own 256 (`query::MAX_PROVENANCE_EDGES`) for the edges into one stored
artifact at any checkpoint, which gathering along the derivation reads.

## Gold

`gold::recompute` derives everything from the fixture alone, at every
checkpoint, with no model and no Memory IR call:

- the answer: the values of every holding artifact with the queried key
  (`Unknown`, one `Value`, or `Conflicting` values);
- the derivation DAG: the query, its holding artifacts, and below each the
  positive premises its rule used (inputs, the selected claim, and the holding
  supports when support is required);
- the support: every record in that DAG;
- the witnesses: every minimal subset of the support from which the same answer
  derives when all other records are absent, through states that each hold at
  the checkpoint with the same value (minimal why-provenance), found by
  exhaustive enumeration over at most 12 support records. A subset that derives
  the answer through any other state, such as a derived state whose defeater
  lies outside the support, is no witness, and a fixture whose answer no subset
  derives that way is refused rather than reported without a witness;
- the change: per MemDerive, a changed answer is explicit when a record
  introduced at that checkpoint belongs to a witness and states a value of the
  new answer, and implicit otherwise.

Each DAG edge between stored artifacts reverses an edge the planner follows:
when that premise is withdrawn, `plan_invalidation` names it as the `from` of
the dependent's `InvalidationTrigger`.

## System under test

The replay writes records as events arrive, with the status their own rule
gives them, and marks what a holding new record supersedes. Stored derived
state is then maintained only through the cores, under one of four policies:

| `Maintenance` | Invalidation roots | Flagged states |
|---|---|---|
| `Unplanned` | none; the raw-retrieval baseline | never revisited |
| `Withhold` | artifacts retracted or superseded at the checkpoint | `Disable` and `Taint` withhold them until a later `Reevaluate` reaches them; `Reevaluate` re-runs the rule |
| `Rebuild` | the same | every flagged state is rebuilt by its rule, or decided again by the conflict policy |
| `RebuildEveryChange` | also every record introduced and every target of an edge linked or unlinked | rebuilt, and so are the targets |

Except under `Unplanned`, every resolution that is not withheld is put to
`decide_conflict` at every checkpoint, and a reopening is decided again at once.
The policy counts each claim's support itself. A claim record reaches it in the
policy's own vocabulary: once retracted or superseded, its validity ends at
that checkpoint, and every source of a `Contradicts` edge into it is a
counterexample.
`Unplanned` is the raw-retrieval baseline the existing query port can express.
A full-history baseline is not reported: here it would re-run the reference
evaluator over every record and equal gold by construction.
Every answer is read from the records the query core returns with status
`Active`. A stored state in that context is trusted as stored; a computed state
is derived from the context. `Gathering::Asked` retrieves only the families a
question names. `Gathering::Derivation` also adds what the question's
derivation can reach. Once per checkpoint it reads every stored artifact,
whatever its status, in one page with provenance requested, and
`query::provenance` checks the edges the adapter read for that page. From the
asked key it then walks backwards through the inputs a computed state's rule
names and the returned provenance of stored artifacts (every recorded edge into
them, so all of a resolution's claims and any contradiction or supersession
too), and adds the active artifacts it reaches.

## Measurements

- **Reliability**: exact answer accuracy over every query and checkpoint, and
  MemDerive's citation check. Memory IR returns no per-answer citation, so the
  records gathered for the question stand in for the citations: precision
  against the support, recall against the best-covered witness, and witnessed
  accuracy when the answer is right and both reach one half.
- **Diagnosis**: MemDerive's Algorithm 1. Each DAG node is probed in its
  parent's context (inherited) and in the context of its own question
  (targeted). The walk descends through children wrong in their parent's
  context; at the frontier, a node right when asked directly is `Ungathered`, a
  wrong derived state is `Misderived`, and a wrong record is `Unretrievable`.
  A wrong answer whose gold has no derivation is localized at the query. A
  frontier is where the system under test first departs from gold, a
  co-occurrence rather than a cause.
- **Maintenance**: over consecutive checkpoints, preservation of unchanged
  answers and refresh of explicit and implicit changes, both counted only when
  the previous answer was right; the share of changed answers still giving the
  previous gold answer; and, as one observable rather than the oracle, whether
  the merged `plan_invalidation` closure touched the old or new derivation of
  each implicit change and of each unchanged answer. A root is the planner's
  input, not part of its closure, so a root alone flags nothing: neither a
  withdrawn record's own answer nor, under `RebuildEveryChange`, a change at an
  introduced record or a relinked target.

## Fixture pack

| Scenario | History | Exercises |
|---|---|---|
| `derived-from-disable` | a payment behind a two-level derivation is charged back; an operator record then states the shipment | `DerivedFrom` gives `Disable`; implicit then explicit change |
| `supports-taint` | a claim's two readings are retracted one at a time | `Supports` gives `Taint` while support remains, then a real loss |
| `support-edge-implicit` | inferred support edges, and no record, move a resolved slot; the earlier proposal's e-mail is then retracted | an implicit change through a support edge; `decide_conflict` |
| `supersession-gather` | an office is superseded and the move retracted; the commute city is computed from two families | `Supersedes` gives `Reevaluate`; the intentionally incomplete context |

## Results

Pinned by `tests/maintenance.rs` (`Gathering::Derivation`; hits/total).

| Scenario | Maintenance | Answers | Witnessed | Preserved | Explicit | Implicit | Stale | Implicit flagged | Unchanged flagged |
|---|---|---|---|---|---|---|---|---|---|
| derived-from-disable | Unplanned | 5/9 | 5/6 | 2/2 | 0/0 | 0/2 | 2/3 | 0/2 | 0/3 |
| derived-from-disable | Withhold, Rebuild, RebuildEveryChange | 9/9 | 6/6 | 3/3 | 1/1 | 2/2 | 0/3 | 2/2 | 0/3 |
| supports-taint | Unplanned | 4/6 | 4/4 | 2/2 | 0/0 | 0/2 | 2/2 | 0/2 | 0/2 |
| supports-taint | Withhold | 4/6 | 2/4 | 0/2 | 0/0 | 0/0 | 0/2 | 2/2 | 2/2 |
| supports-taint | Rebuild, RebuildEveryChange | 6/6 | 4/4 | 2/2 | 0/0 | 2/2 | 0/2 | 2/2 | 2/2 |
| support-edge-implicit | Unplanned | 1/3 | 1/3 | 0/0 | 0/0 | 0/1 | 1/1 | 0/1 | 0/1 |
| support-edge-implicit | Withhold | 2/3 | 2/3 | 0/1 | 0/0 | 1/1 | 0/1 | 0/1 | 1/1 |
| support-edge-implicit | Rebuild | 3/3 | 3/3 | 1/1 | 0/0 | 1/1 | 0/1 | 0/1 | 1/1 |
| support-edge-implicit | RebuildEveryChange | 3/3 | 3/3 | 1/1 | 0/0 | 1/1 | 0/1 | 1/1 | 1/1 |
| supersession-gather | Unplanned | 4/6 | 4/6 | 0/0 | 2/2 | 0/2 | 0/4 | 0/2 | 0/0 |
| supersession-gather | Withhold, Rebuild, RebuildEveryChange | 6/6 | 6/6 | 0/0 | 2/2 | 2/2 | 0/4 | 2/2 | 0/0 |

Under `Rebuild` with `Gathering::Asked`, answers and witnessed answers are 9/9
and 4/6, 6/6 and 2/4, 3/3 and 0/3, and 3/6 and 3/6 for the four scenarios.

Diagnosis, pinned by `tests/diagnosis.rs`:

- `supersession-gather` with `Asked` is the intentionally incomplete context:
  the commute question asks for episodes, so the office record its derivation
  needs is `Ungathered` (and the moved office after it). Without planning, the
  restored office stays superseded and the same frontier becomes
  `Unretrievable`. With planning, `Derivation` gathering removes every failure.
- `supports-taint` under `Withhold`: the claim that kept one reading is withheld
  by its taint, so with its reading gathered it is the `Unretrievable` frontier;
  with `Asked` gathering the frontier lies at the ungathered reading instead,
  which gathering alone would not repair.
- `support-edge-implicit` after the new edges: only the unplanned baseline,
  which never consults the conflict policy, keeps the stale slot, and the newly
  supported proposal, which nothing re-evaluates, is its `Unretrievable`
  frontier.
- A stored settlement whose support arrives by an edge is never rebuilt under
  retraction-rooted planning although its inputs are gathered, so it is
  `Misderived`; rooting at every change rebuilds it.
- An unplanned stale answer whose gold is `Unknown` is `Misderived` at the
  query.

## Findings

Every count below is over this pack and the replay tests, not an estimate for
any workload.

1. Retraction-rooted planning refreshed every implicit change that a
   withdrawal caused: implicit refresh is 6/6 across `derived-from-disable`,
   `supports-taint`, and `supersession-gather` under `Rebuild`, against 0/6
   unplanned. `tests/replay.rs` adds a retracted and a superseded winning claim,
   both refreshed through the conflict policy.
2. The outcomes are fail-closed, and preservation needs the remediation they
   name. Applying `Disable` and `Taint` without rebuild or review loses both
   answers whose claim kept a reading (`supports-taint`, preservation 0/2) and
   the refreshed slot once the earlier proposal's e-mail is retracted
   (`support-edge-implicit`, 0/1); rebuilding keeps them. The closure flags
   those unchanged answers either way (2/2 and 1/1 unchanged flagged).
3. An implicit change carried by edges reaches no retraction root, so the
   planner flags the slot in `support-edge-implicit` only when rooted at the
   edge target (1/1 implicit flagged, against 0/1). For conflict resolutions
   the policy closes that gap: consulted at every checkpoint, `decide_conflict`
   reopens a resolution whose inputs all still hold when current policy no
   longer selects its claim (`ReopenReason::SelectionChanged`), so the slot
   refreshes under every policy that consults it (implicit refresh 1/1, against
   0/1 unplanned). The same rule reopens a resolution whose selected claim is
   contradicted after the fact, or whose selected support edge is withdrawn
   while its source still supports another claim (`tests/replay.rs`). A stored
   derived state is not a resolution: a settlement whose support arrives by an
   edge still needs the planner rooted at the change (`tests/diagnosis.rs`).
4. Gathering decides citation and composition. A stored derived state read
   from a question that gathers only its own family cites no record
   (`derived-from-disable`, witnessed 4/6 against 6/6), and a computed answer
   whose inputs span two families is ungathered at every checkpoint
   (`supersession-gather`, answers 3/6 against 6/6). Gathering along the
   provenance the query core now returns repairs both, and gathers only records
   that some recorded edge reaches, not every record of their families: at its
   first checkpoint the slot cites 2 of 2 records, where gathering every
   reachable family cited 2 of 4. Records outside the gold support still come
   along when an edge reaches them, such as the losing claim and its e-mail
   once the later claim wins (3 of 5 at `linked`).

## Non-claims

- Evaluation only. The harness admits no training and writes no repository. The
  synthetic authority, policy, and principal facts it passes to the query and
  policy cores exist to let them run; they do not replace a shell's authority
  checks and grant nothing.
- No MemDerive score parity. No MemDerive scenario, rendering, answer model, or
  memory system was run, and the paper's figures remain paper-reported. The
  semantic choices here (propositional atoms, support thresholds, stratified
  defeat, resolution by strictly greatest support, minimal witnesses by
  enumeration, gathered records as citations) are this harness's own.
- The replay is a measuring shell, not a memory product and not a model of an
  existing shell: a rebuild re-runs the fixture's rule.
- Diagnosis localizes failures; it does not explain them. MemDerive's recovery
  interventions (section 4.2.4), which test whether a departure matters for the
  answer, are not implemented.
- The pack has four synthetic scenarios with fictional values and no personal or
  client data; its rates are counts over those, not estimates for any workload.

## API lessons

Noted only; no code from either project is used or vendored.

- lemmalog's `why()` proof trees correspond to the gold derivation DAG. Memory
  IR now returns, per record, every recorded dependency edge into it
  (`query::provenance`): a superset of that record's positive premises in the
  DAG, since it includes losing claims, contradictions, and supersessions. A
  caller walks it level by level, as this harness does.
- lemmalog's open retract issue: retraction is exactly the path Memory IR's
  planner covers (finding 1). Its gaps are additive and edge-level changes,
  which the conflict policy now covers for resolutions (finding 3).
- minigraf's bi-temporal correction: retracting a superseding record restores
  the version it superseded through `Reevaluate` (`supersession-gather`). A
  correction that only edits valid time has no planner root today.

## Go/no-go

Both, in this order.

1. **Stronger implicit-refresh tests: go, and acted on.** The maintenance and
   replay tests pin, through the real planner and policy, which implicit
   changes refresh. They first showed that additive changes (new support for a
   competing claim, a later contradiction of the selected claim) and a
   withdrawn support edge whose source supports another claim left a resolution
   stale. `memory_policy.reopening`, amended in
   `specs/memory-policy-conflict-resolution/spec.md`, now reopens such a
   resolution, and the pinned expectations flipped with it. Rooting the planner
   at edge and introduction changes stays the caller's choice:
   `plan_invalidation` accepts any root, `RebuildEveryChange` measures that
   choice, and no shell here maintains stored derived state from arbitrary
   changes.
2. **Derivation-witness returns on `Field::Provenance`: go, and implemented,
   more broadly than first proposed.** The proposal was each record's positive
   premises (its inputs, selected claim, and holding supports). Which edges a
   derivation used is the caller's rule, not the store's, so the query core
   returns every recorded dependency edge into each returned record instead,
   and the caller selects. `query::provenance` validates the provenance a
   caller read for a page: one entry per returned record, in page order,
   carrying the recorded edges into that record (inputs, supports,
   contradictions and supersessions, declared or inferred). An edge from the
   record itself or a repeated edge is refused, as are more than 256 edges on
   one record, a read bound to another epoch or plan, and any read for a query
   that did not request provenance; the edges come back sorted. An edge names
   its source by identity only and is not filtered by the plan's scope or
   sensitivity, as a page's exclusions are not; a source's content needs its
   own authorized query. `memory_query.planner`, `memory_query.snapshot` and
   `memory_query.tests`, and `query_extraction.boundary` and
   `query_extraction.edges`, are amended in `specs/`; the query core now
   depends on the planner for `DependencyEdge`. This harness gathers stored
   artifacts only along that validated provenance (computed states take their
   inputs from their rules), and every answer, frontier, flag, and count above
   is the same as with its earlier walk over the fixture's edges; only
   citation precision changes. Like every field value, provenance is the
   caller's read, so the shell's query flow and receipts are unchanged. No
   application caller reads provenance yet; the task-image linker's
   `dependencies` and `provenance` are its natural first consumer.

## Independent positive-rule cross-check (issue #5)

`tests/crosscheck*` adds a second implementation of a declared semantic fragment
and compares it with the gold reference at every checkpoint. It is test-only: no
production dependency, no new crate, and the `no_std + alloc` library is
unchanged.

The fragment is positive, finite-domain and function-free: `holds(X, V)` from a
present record, or from a derived state whose **every** `DerivedFrom` premise
holds, and an answer is every holding artifact with the queried key.
Support thresholds, conflict resolutions, `Contradicts` and `Supersedes`, an edge
naming an undeclared artifact, and a retraction of a derived state are outside
it; such a fixture is reported with that reason instead of being compared, and
it is never an empty success. `tests/crosscheck/fragment.rs` freezes the rules,
the exclusions and the fact/rule/semantics revisions behind an FNV digest, so an
edit to the fragment must update the constant deliberately.

The independent evaluator grounds every rule instance up front and fires
instances whose premises all hold until none fires; each fired instance keeps its
premise list, so an answer's derivation is the exact closure below its holders.
It shares no code with `rules::derive`, `gold` or any Memory IR surface.

Coverage and cost, from `crosscheck::tests::cost_and_conclusion`:

| Fixtures | Compared | Unsupported |
|---|---|---|
| 8 corpus scenarios (chain, diamond, shared prerequisite, multiple values, missing premise, partial, withdrawal/unlink, reordered events) | 8 | 0 |
| 5 declared-outside corpus scenarios | 0 | 5 (support-threshold, resolution, supersession, unknown-artifact, derived-retraction) |
| the 4 fixture-pack scenarios | 1 (`derived-from-disable`) | 3 |

Measured over the 8 compared fixtures: 14 compared query rows, 26 fired rule
instances, 26 derived facts, 26 explanation nodes, against 31 artifact-checkpoint
pairs — so it derives no more facts than it reads and explains every compared
answer. Cost of deployment is the test target alone.

Outcomes are explicit: `Complete { truncated_explanation }` for an answer whose
explanation hit the limit, and `Unsupported`, `Incomplete`, `Exhausted` and
`Error` for everything else, so a shortened explanation of a finished answer is
never read as an unfinished analysis and no outcome is an empty success.

Mutants the comparison must reject, and does: an evaluator that accepts one
holding premise instead of all, one that drops a premise from a rule, one that
forgets a premise in its explanation, and one that ignores retraction. Bindings
naming another fixture, checkpoint, fact schema, rule revision or semantics
revision are refused rather than compared.

**Conclusion: keep, as a test-only cross-check.** The independent evaluator
agrees with gold on every compared row of every supported fixture, including
chains, diamonds, a shared prerequisite, multiple values, a missing mandatory
premise, withdrawal, an unlinked edge and reordered independent events, while
the four mutants above are detected. It is not a production integration and
claims no equivalence outside the declared fragment; extending it to
thresholds, resolutions or defeaters needs its own contract (issue #5's
semantic-boundary note).
