# Derivation interchange study (issue #6)

Issue #6 asks whether precisely identified input snapshots and bounded
explanations that refer to facts and rule instances are worth a small
documented interchange contract, a shared engine, or nothing at all. This is
the study it authorises. It proposes no implementation in this repository and
changes no code, receipt, label or published output.

The study's outcome is in [Decision](#decision).

## Gate

Issue #6 begins only after two independent pilots each carry a real consumer
question and a keep/revise/stop decision supporting reuse. The earlier gate
check (`docs/derivation-interchange-gate.md`) found one. Two now qualify.

| Pilot | Consumer question | Decision | Inspectable |
|---|---|---|---|
| Memory IR #5, independent positive-fragment evaluator (`6b494733`) | Does an answer's derivation survive a second implementation of a declared fragment, so a mistake in the shared `rules::derive` cannot pass unnoticed? | **keep**, as a test-only cross-check; no production dependency and no new crate | yes: fragment, corpus, comparison, measurement and decision text are in this repository |
| Octet #4, typed multi-hop evidence queries (`f34f4d30`) | How does a changed source or policy revision reach evidence records, dependent receipts and artifact/requirement claims through several typed relationships? | **stop** on a Crepe/Datalog dependency; keep the typed traversal and the one-expansion query unchanged | yes: at `~/git/octet`, commit `f34f4d30`, with the Cairn change, the experiment and the closing comment on the issue |

The third pilot named by the issue, Seaglass #1, stays unverified here: the
mirror reachable from this workstation has no Datalog pilot document and the
commit its closing comment cites is absent. Two qualifying pilots meet the
gate, so the study proceeds without it; nothing below depends on Seaglass.

Both decisions are about *implementation* — one keeps a test-only second
evaluator, the other refuses a rule engine and keeps a traversal. Neither
recommends sharing code. The study therefore asks the narrower question the
issue poses: whether the *vocabulary* of snapshots and bounded explanations is
already shared closely enough to document once.

## What each pilot actually produces

### Memory IR #5

A fixture is a finite set of named artifacts, a list of checkpoints with events,
and tracked queries. `gold::recompute` derives every artifact, answer,
derivation DAG, support set and minimal witness from the fixture alone. The
cross-check adds a second evaluator for a frozen positive fragment:

- `FACT_SCHEMA = memory-ir.derived-state-fixture.v1`
- `RULE_REVISION = positive-fragment.v1`
- `SEMANTICS_REVISION = ground-instance-fixpoint.all-premise.v1`
- a frozen FNV-1a digest over the fragment's rules, exclusions and revisions:
  `16812492302219757987`

The fragment holds when every `DerivedFrom` premise holds, and an answer is
every holding artifact with the queried key. Support thresholds, resolutions,
`Contradicts`, `Supersedes`, an edge naming an undeclared artifact and a
retraction of a derived state are outside it and are reported as
`Unsupported { reason }`. The cross-check's own limits are
`max_instances = 4096`, `max_rounds = 256`, `max_explanation = 256`.

Measured over the eight compared corpus fixtures: 14 compared query rows, 26
fired ground instances, 26 derived facts, 26 explanation nodes, against 31
artifact-checkpoint pairs.

### Octet #4

A snapshot is built from an already-built evidence codebase index. It records
the index hash, the index schema and normalization versions, the index boundary
verbatim, per-locator `SourceRevision { artifact_locator, artifact_blake3 }`,
one `SnapshotOccurrence` per record occurrence (record ID, stable ID, family,
locator, revision), typed `SnapshotRelation`s each carrying
`RelationProvenance { field, value }`, relation availability, and a completeness
declaration. Seven relation kinds stay distinct, and only asserted support
`establishes_dependency`; the base model supplies no asserted-support facts, so
that family reports `Unavailable { reason }`.

A request names start identities, admitted relation kinds and six limits
(`depth = 8`, `facts = 1024`, `tuples = 512`, `work = 8192`,
`memory_bytes = 8 MiB`, `output = 256`). The report returns reached occurrences
with typed reasons, one selected witness (nodes, selected edges, classified
closures), gaps, availability, counters and per-rule instrumentation. The
fixed-rule evaluator is bound to one snapshot ID and index hash and refuses
another snapshot with `RuntimeError::StaleSnapshot` before reading facts.

Measured on the four-record parent-link chain: 3 edge examinations, 3 derived
occurrences, 4 witness nodes, 3 selected edges, 0 closures, the same for both
evaluators, which is why the Datalog dependency was stopped.

## Field and semantics comparison

The candidate fields from the issue, against both pilots. "Shared" means both
carry the concept and a mapping is mechanical; "domain-specific" means the
concept exists in both but its values or identity method cannot be unified;
"one-sided" means only one pilot carries it.

| Candidate field | Memory IR #5 | Octet #4 | Verdict |
|---|---|---|---|
| snapshot identity | fixture name and checkpoint name plus the frozen fragment digest | `snapshot_id` = `index_hash` (a digest over the canonical input) | shared shape: a digest over declared inputs; the methods differ and are not interchangeable |
| source revision | unavailable: the fixture is compiled into the test target, so its identity is the crate revision | per-locator `artifact_blake3` | domain-specific |
| scope / tenant | the fixture's artifact set, plus the query's key and artifact-family filter | the index's record set, plus start identities and admitted relation kinds | shared concept, disjoint selectors |
| epoch | absent | absent | shared absence: optional, and never invented |
| fact schema | `memory-ir.derived-state-fixture.v1` | `octet-evidence-codebase-index/v1` and `octet-evidence-codebase-normalization/v1` | shared field, per-domain value |
| rule revision | `positive-fragment.v1` | the two rule IDs `StartSeed` and `ReachExtension`, with no revision string | one-sided in this form: the envelope must allow `unavailable` |
| evaluator-semantics revision | `ground-instance-fixpoint.all-premise.v1` | implied by `RelationSemantics`; no revision string | same |
| stable fact identity | artifact name (`settled`) | `occurrence`, `record_id`, `stable_id` | domain-specific: occurrences exist only where duplicate stable IDs do |
| row occurrence | refused by fixture validation (a repeated introduction is an error) | first-class `occurrence`, with `DuplicateStableId` as an explicit gap | one-sided |
| relation kind | the planner's `DerivedFrom`, `Supports`, `Contradicts`, `Supersedes`, with `EdgeProvenance::Declared` or `Inferred` | seven `RelationKind`s, five `RelationSemantics`, `RelationProvenance { field, value }` | shared concept, disjoint vocabularies that must never be mapped onto one another |
| per-relation completeness | the fragment's exclusions, reported per fixture | `RelationAvailability::{Available { copies }, Unavailable { reason }}` | shared concept: "does this snapshot carry those facts at all" |
| completeness declaration | complete within the fragment; fixtures outside it are reported by exclusion | `DeclaredComplete`, `DeclaredPartial { reason }`, `Undeclared` | shared |
| gaps | none: a fixture either validates or is refused | an enumerated `SnapshotGap` set: missing index hash, undeclared or partial completeness, index issues, missing or conflicting source revisions, duplicate stable IDs, unknown or ambiguous endpoints, unknown starts | one-sided field; an empty list is a valid value |
| limits | `max_instances`, `max_rounds`, `max_explanation` | `depth`, `facts`, `tuples`, `work`, `memory_bytes`, `output` | shared concept: a named, finite resource map |
| answer | `Unknown`, `Value`, `Conflicting` over one key | a reached occurrence set with typed reasons | **irreducible** |
| derivation | `DerivationNode { artifact, value, inputs }`, plus every minimal support subset | one selected predecessor tree, plus classified closures | shared shape, different guarantee |
| counters | fired instances, derived facts | facts, tuples, work, output, memory | shared |
| boundary / non-claim | test-only; no admission, retention or publication authority | `INDEX_BOUNDARY` verbatim: identity and linkage only | shared, and mandatory |

### Irreducible differences

1. **Answer kind.** `Unknown` in Memory IR is a complete claim that nothing
   holds. In Octet a missing record is never proof of absence, so an empty
   reachable set is never a completeness claim. The envelope keeps the answer
   kind domain-specific and records whether absence is a claim.
2. **Occurrences.** Octet separates an occurrence from a stable ID because a
   duplicate stable ID is reachable input. Memory IR refuses duplicate artifact
   names, so it has no occurrence axis; the envelope makes `occurrence` optional
   with a stated reason rather than inventing index zero.
3. **"Outside the fragment" versus "a hole in the snapshot".** Memory IR reports
   semantics it does not implement as `Unsupported`; Octet reports an input that
   cannot be read as `gaps` and an incomplete snapshot. Inputs that look alike
   produce different outcomes, and collapsing them would either present a
   partial snapshot as supported or a supported question as broken data.
4. **What a witness is.** A fired ground instance keeps the exact premise list
   its rule used, so a Memory IR derivation is a proof over supplied premises.
   An Octet witness is one selected predecessor edge per reached occurrence plus
   classified closures: a traversal explanation, where a closure is not a
   premise. Both are bounded, neither is the other.
5. **Authority.** A Memory IR derivation supports a pinned fixture answer inside
   a test-only cross-check; an Octet report supports artifact identity and
   linkage only. Neither boundary may be dropped when an envelope is carried,
   because the claim each one authorises is different.

## The envelope

`derivation-interchange/1` is documented here and implemented nowhere. It is a
vocabulary for mapping, not a dependency, a crate or a wire format with a
producer.

```
envelope
  interchange      "derivation-interchange/1"
  snapshot
    snapshot_id    string
    source_revision { status: "recorded" | "unavailable", ... }
    scope          { kind: string, ... }        domain-specific selector
    epoch          { status: "recorded" | "absent", value?: string }
    revisions      { fact_schema, rules, semantics }   each recorded or unavailable
    inputs_digest  { algorithm, value } | { status: "unavailable", reason }
    completeness   { declared: "complete" | "partial", reason: string | null }
    relation_inventory [ { kind, semantics, availability } ]
    gaps           [ ... ]
  request
    question       { kind: string, ... }        domain-specific
    admitted_relations [ string ]
    limits         { string: integer }          named, finite
  result
    status         { analysis, snapshot, question, explanation, failure }
    outcome        derived label, see below
    answer         { kind: string, absence_is_a_claim: boolean, ... }
    derivation     { claims_minimal: false, nodes, selected, closures }
    minimal_support { computed_by, ... } | absent
    gaps, availability, counters
  boundary         string, non-empty
```

### Outcomes

The issue names six outcomes and requires result completeness to stay separate
from explanation truncation. One name cannot carry both, and Octet already
derives its status from two axes, so the axes are normative and `outcome` is
their documented product:

| Axis | Values |
|---|---|
| `analysis` | `finished`, `stopped_by_limit` |
| `snapshot` | `complete`, `incomplete` |
| `question` | `in_fragment`, `unsupported`, `unavailable` |
| `explanation` | `complete`, `truncated` |
| `failure` | `null`, or `{ kind: stale_binding \| binding_mismatch \| evaluator_error \| internal_error, detail }` |

`outcome` is derived in this precedence, first match wins:

| `outcome` | When |
|---|---|
| `error` | `failure` is not null; `failure.kind` says whether the snapshot or binding was refused |
| `unsupported` | `question` is `unsupported` |
| `unavailable` | `question` is `unavailable` |
| `exhausted` | `analysis` is `stopped_by_limit` |
| `incomplete` | `snapshot` is `incomplete` |
| `complete` | otherwise; `explanation` may still be `truncated` |

The axes remain authoritative: `complete` with `explanation.truncated` is a
finished answer with a shortened explanation, and it may never be read as an
unfinished analysis. A consumer that wants both properties checks both.

`unavailable` and `unsupported` are deliberately distinct. `unavailable` means
the snapshot carries no facts for a relation family: the honest answer to "can
this data even be asked". `unsupported` means the question needs semantics
outside the declared fragment. Mixing them would either present a partial
snapshot as supported or a supported question as broken data.

`error`, `unsupported` and `unavailable` carry **no answer and no derivation**.
The snapshot facts remain (relation inventory, gaps, versions), but nothing is
resolved, so there is no partial result a reader could mistake for an empty one.
Only a carried outcome — `complete`, `incomplete` or `exhausted` — names an
answer, and an `incomplete` or `exhausted` answer is explicitly not the whole
answer.

## Mapped example 1: Memory IR `derived-from-disable`

The fixture is `pack::DERIVED_FROM_DISABLE`. Its checkpoints are `opened`,
`chargeback` and `hold`; the query is `shipment`, key `order.shipment`, artifact
family `Episode`. Edges are `invoice -> settled`, `payment -> settled` and
`settled -> shipment`, all `DerivedFrom` and all `Declared`. The answers,
holders, derivation nodes, support sets and witnesses below were read back from
`gold::recompute` for this fixture, not inferred from its source.

### At `opened`: a value answer with joint premises

```json
{
  "interchange": "derivation-interchange/1",
  "snapshot": {
    "snapshot_id": "derived-from-disable@opened",
    "source_revision": {
      "status": "unavailable",
      "reason": "the fixture is compiled into the test target; its identity is the crate revision and the frozen fragment digest"
    },
    "scope": {
      "kind": "fixture-artifact-set",
      "artifacts": ["invoice", "payment", "settled", "shipment", "hold"],
      "queried_keys": ["order.shipment", "order.settled", "invoice.amount"]
    },
    "epoch": {"status": "absent"},
    "revisions": {
      "fact_schema": "memory-ir.derived-state-fixture.v1",
      "rules": "positive-fragment.v1",
      "semantics": "ground-instance-fixpoint.all-premise.v1"
    },
    "inputs_digest": {"algorithm": "fnv1a64", "value": "16812492302219757987"},
    "completeness": {"declared": "complete", "reason": null},
    "relation_inventory": [
      {
        "kind": "derived_from",
        "semantics": "joint positive premise; every input must hold",
        "availability": {"status": "available", "fact_count": 3}
      }
    ],
    "gaps": []
  },
  "request": {
    "question": {"kind": "value", "key": "order.shipment", "families": ["episode"]},
    "admitted_relations": ["derived_from"],
    "limits": {"max_instances": 4096, "max_rounds": 256, "max_explanation": 256}
  },
  "result": {
    "status": {
      "analysis": "finished",
      "snapshot": "complete",
      "question": "in_fragment",
      "explanation": "complete",
      "failure": null
    },
    "outcome": "complete",
    "answer": {"kind": "value", "value": "released", "absence_is_a_claim": true},
    "derivation": {
      "claims_minimal": false,
      "selected": "shipment",
      "nodes": [
        {"id": "invoice", "statement": {"artifact": "invoice", "value": "120"}, "premises": []},
        {"id": "payment", "statement": {"artifact": "payment", "value": "120"}, "premises": []},
        {"id": "settled", "statement": {"artifact": "settled", "value": "yes"}, "premises": ["invoice", "payment"]},
        {"id": "shipment", "statement": {"artifact": "shipment", "value": "released"}, "premises": ["settled"]}
      ],
      "closures": []
    },
    "minimal_support": {
      "computed_by": "exhaustive enumeration over the two support records",
      "supports": [["invoice", "payment"]]
    },
    "counters": {"derivation_nodes": 4, "premise_references": 3}
  },
  "boundary": "test-only cross-check of one declared fixture fragment; confers no admission, retention, publication or truth-verification authority"
}
```

`settled` has two premises and they are **joint**: the node is derived only when
both `invoice` and `payment` hold. `settled -> shipment` is a one-premise chain.
The support is the two records the derivation rests on, and its single minimal
witness is both of them: `settled` holds only with `invoice` and `payment`
together, so dropping either breaks the derivation. That witness is a separate
operation with its own bound, not a property of the derivation.

### At `chargeback`: a complete empty answer

`payment` is retracted, so `settled` no longer holds and `shipment` no longer
holds; `hold` is not introduced until the next checkpoint.

```json
{
  "result": {
    "status": {
      "analysis": "finished",
      "snapshot": "complete",
      "question": "in_fragment",
      "explanation": "complete",
      "failure": null
    },
    "outcome": "complete",
    "answer": {"kind": "unknown", "absence_is_a_claim": true},
    "derivation": {"claims_minimal": false, "selected": null, "nodes": [], "closures": []},
    "counters": {"derivation_nodes": 0, "premise_references": 0}
  }
}
```

`answer.kind` is `unknown` with `absence_is_a_claim: true`: the answer is that
nothing holds, which the fragment can establish because it declares the scope
complete. This is the one shape Octet can never produce, and the envelope keeps
that visible rather than mapping it onto an empty reached set.

### At `hold`: a record with no premises

`hold` is introduced with value `held` under the same key, so the answer is
`Value("held")` and its derivation is one node, `{"id": "hold", "premises": []}`:
a supplied fact the rule did not derive. An empty premise list is not an empty
derivation.

### What the mapping preserves

| Aspect | Where it is |
|---|---|
| identities | artifact names in `nodes[].id` and `premises`; the fragment digest and the three revision strings in `snapshot` |
| premise grouping | `nodes[].premises` is a joint list; `["invoice", "payment"]` are one conjunction, not alternatives |
| relation completeness | `relation_inventory[0].availability` with a fact count, and `completeness.declared` for the scope |
| scope | `scope.artifacts` and `scope.queried_keys`, plus the family filter in the question |
| authority | `boundary`, and `absence_is_a_claim` on the answer |
| answer semantics | `answer.kind = "value"` with the value exactly as the fixture states it |

## Mapped example 2: Octet parent-link chain

The pilot's fixture `chain_index()`: four records whose `parent_links` form a
chain `rail-1#rule -> rail-1 -> artifacts/evidence-log.json -> prov-1`. Revision
strings `hash-a`..`hash-d` are the fixture's stand-ins for artifact revisions.
The index hash is BLAKE3 of the compact JSON encoding of the four records, which
the fixture's `index()` helper computes; for this record set it is
`a7cb2434b663fa8f786a21d61adced00b616ead305bd2cd394f44c64e1fc2157`.

```json
{
  "interchange": "derivation-interchange/1",
  "snapshot": {
    "snapshot_id": "a7cb2434b663fa8f786a21d61adced00b616ead305bd2cd394f44c64e1fc2157",
    "source_revision": {
      "status": "recorded",
      "kind": "per-artifact-digest",
      "entries": [
        {"artifact_locator": "artifacts/rail-findings.jsonl", "artifact_blake3": "hash-a"},
        {"artifact_locator": "artifacts/rail-receipt.json", "artifact_blake3": "hash-b"},
        {"artifact_locator": "artifacts/evidence-log.json", "artifact_blake3": "hash-c"},
        {"artifact_locator": "artifacts/provenance.jsonl", "artifact_blake3": "hash-d"}
      ]
    },
    "scope": {
      "kind": "index-record-set",
      "index_schema": "octet-evidence-codebase-index/v1",
      "normalization": "octet-evidence-codebase-normalization/v1",
      "index_boundary": "Octet evidence codebase index proves artifact identity and linkage only; it does not claim whole-program correctness, semantic equivalence, complete dependency closure, distributed execution correctness, remote code mobility, standalone Valence release ownership, or formal proof unless a linked formal-proof receipt scopes that claim."
    },
    "epoch": {"status": "absent"},
    "revisions": {
      "fact_schema": "octet-evidence-codebase-index/v1",
      "rules": {"status": "unavailable", "reason": "the fixed-rule program is identified by its rule IDs StartSeed and ReachExtension, which carry no revision string"},
      "semantics": {"status": "unavailable", "reason": "the evaluator's semantics are carried by RelationSemantics on each edge, which carries no revision string"}
    },
    "inputs_digest": {
      "algorithm": "blake3",
      "value": "a7cb2434b663fa8f786a21d61adced00b616ead305bd2cd394f44c64e1fc2157",
      "covers": "the compact JSON encoding of the four records"
    },
    "completeness": {"declared": "complete", "reason": null},
    "relation_inventory": [
      {"kind": "parent_link", "semantics": "parent_link", "availability": {"status": "available", "fact_count": 3}},
      {"kind": "provenance_source", "semantics": "provenance_reference", "availability": {"status": "available", "fact_count": 0}},
      {"kind": "asserted_support", "semantics": "asserted_support", "availability": {"status": "unavailable", "reason": "evidence index records expose parent links, source references, shared labels, and content identity but no asserted dependency/support field; an asserted-support query is unavailable rather than inferred"}},
      {"kind": "shared_requirement", "semantics": "shared_label", "availability": {"status": "available", "fact_count": 0}},
      {"kind": "shared_policy", "semantics": "shared_label", "availability": {"status": "available", "fact_count": 0}},
      {"kind": "shared_lint", "semantics": "shared_label", "availability": {"status": "available", "fact_count": 0}},
      {"kind": "content_identity", "semantics": "content_identity", "availability": {"status": "available", "fact_count": 0}}
    ],
    "gaps": []
  },
  "request": {
    "question": {"kind": "reachable-set", "start_identities": ["rail-1#rule"]},
    "admitted_relations": ["parent_link"],
    "limits": {"depth": 8, "facts": 1024, "tuples": 512, "work": 8192, "memory_bytes": 8388608, "output": 256}
  },
  "result": {
    "status": {
      "analysis": "finished",
      "snapshot": "complete",
      "question": "in_fragment",
      "explanation": "complete",
      "failure": null
    },
    "outcome": "complete",
    "answer": {
      "kind": "reachable-set",
      "absence_is_a_claim": false,
      "occurrences": [
        {"occurrence": 0, "stable_id": "rail-1#rule", "depth": 0, "reason": {"kind": "origin"}},
        {"occurrence": 1, "stable_id": "rail-1", "depth": 1, "reason": {"kind": "typed", "relation": "parent_link", "semantics": "parent_link", "provenance": {"field": "parent_links", "value": "rail-1"}, "establishes_dependency": false, "proof_support": false}},
        {"occurrence": 2, "stable_id": "artifacts/evidence-log.json", "depth": 2, "reason": {"kind": "typed", "relation": "parent_link", "semantics": "parent_link", "provenance": {"field": "parent_links", "value": "artifacts/evidence-log.json"}, "establishes_dependency": false, "proof_support": false}},
        {"occurrence": 3, "stable_id": "prov-1", "depth": 3, "reason": {"kind": "typed", "relation": "parent_link", "semantics": "parent_link", "provenance": {"field": "parent_links", "value": "prov-1"}, "establishes_dependency": false, "proof_support": false}}
      ]
    },
    "derivation": {
      "claims_minimal": false,
      "selected": "one predecessor edge per reached occurrence",
      "nodes": [
        {"id": "0", "stable_id": "rail-1#rule", "depth": 0},
        {"id": "1", "stable_id": "rail-1", "depth": 1},
        {"id": "2", "stable_id": "artifacts/evidence-log.json", "depth": 2},
        {"id": "3", "stable_id": "prov-1", "depth": 3}
      ],
      "selected_edges": [
        {"from": 0, "to": 1, "relation": "parent_link", "semantics": "parent_link", "provenance": {"field": "parent_links", "value": "rail-1"}, "depth": 1},
        {"from": 1, "to": 2, "relation": "parent_link", "semantics": "parent_link", "provenance": {"field": "parent_links", "value": "artifacts/evidence-log.json"}, "depth": 2},
        {"from": 2, "to": 3, "relation": "parent_link", "semantics": "parent_link", "provenance": {"field": "parent_links", "value": "prov-1"}, "depth": 3}
      ],
      "closures": []
    },
    "counters": {"reached_occurrences": 4, "witness_nodes": 4, "selected_edges": 3, "closures": 0, "work_steps": 3, "tuples_derived": 3}
  },
  "boundary": "Octet evidence codebase index proves artifact identity and linkage only; it does not claim whole-program correctness, semantic equivalence, complete dependency closure, distributed execution correctness, remote code mobility, standalone Valence release ownership, or formal proof unless a linked formal-proof receipt scopes that claim."
}
```

### What the mapping preserves

| Aspect | Where it is |
|---|---|
| identities | `snapshot_id` and `inputs_digest` for the snapshot, `source_revision.entries` per artifact, and `occurrence` / `stable_id` per record |
| premise grouping | `selected_edges` is one predecessor per occurrence, so a diamond's second edge is a closure and never an alternative premise; `closures` is empty here |
| relation completeness | `relation_inventory` states which families the snapshot carries and which it does not, with the pilot's own reason text |
| scope | `scope.index_record_set` with both schema versions and the boundary verbatim, plus `admitted_relations` |
| authority | `boundary` twice (snapshot scope and envelope), and `absence_is_a_claim: false` |
| answer semantics | `answer.kind = "reachable-set"`: a set of occurrences with typed reasons, never a value answer |

## Contract examples for the awkward cases

Each case below is the smallest envelope fragment that must be possible, and the
exact name each pilot already uses. The fragments stay fragments here; the
committed whole envelopes are under `docs/derivation-interchange/examples/`, and
`scripts/check-derivation-interchange.sh` refuses an envelope that breaks any of
them.

### Duplicate occurrences

Two distinct records share a stable ID. Octet keeps both occurrences and
records the duplicate:

```json
{
  "snapshot": {
    "gaps": [{"kind": "duplicate_stable_id", "stable_id": "rail-1", "occurrences": [1, 5]}]
  },
  "result": {
    "status": {"analysis": "finished", "snapshot": "incomplete", "question": "in_fragment", "explanation": "complete", "failure": null},
    "outcome": "incomplete"
  }
}
```

Memory IR refuses a repeated artifact name as a validation error, so the
envelope carries no occurrences there: `"occurrence": {"status": "unavailable",
"reason": "duplicate artifact names are refused by fixture validation"}`.

### Stale source, rule or epoch binding

Memory IR refuses a binding naming another fixture, checkpoint, fact schema,
rule revision or semantics revision before comparing (`BindingMismatch`), and
reports it as `Error`. Octet refuses a runtime bound to another snapshot with
`RuntimeError::StaleSnapshot { expected_snapshot_id, actual_snapshot_id }`
before reading facts. One envelope shape covers both:

```json
{
  "result": {
    "status": {
      "analysis": "finished",
      "snapshot": "complete",
      "question": null,
      "explanation": "complete",
      "failure": {"kind": "stale_binding", "detail": {"expected": "derived-from-disable@opened", "actual": "derived-from-disable@chargeback"}}
    },
    "outcome": "error",
    "answer": null,
    "derivation": null
  }
}
```

`question` is null because no question was evaluated. `answer` and `derivation`
are null rather than empty: a refusal produces no partial result that a reader
could mistake for an empty one.

### Unknown reference

An edge names an artifact the snapshot does not contain. The two pilots do not
agree here, and must not be forced to:

| Pilot | Outcome | Name |
|---|---|---|
| Memory IR #5 | `unsupported` | the fragment excludes "an edge naming an undeclared artifact" and reports that exclusion |
| Octet #4 | `incomplete` | a `SnapshotGap` for the unknown endpoint, so the analysis is incomplete |

Both keep the reference visible. Neither drops the edge and returns a shorter
answer, which is the failure mode the issue warns about.

### Missing relation family

A query admits a relation kind the snapshot has no facts for:

```json
{
  "snapshot": {
    "relation_inventory": [
      {"kind": "asserted_support", "semantics": "asserted_support", "availability": {"status": "unavailable", "reason": "the index model has no asserted dependency/support field"}}
    ]
  },
  "result": {
    "status": {"analysis": "finished", "snapshot": "complete", "question": "unavailable", "explanation": "complete", "failure": null},
    "outcome": "unavailable"
  }
}
```

The rest of the report is still produced for the families that do have facts;
resolving nothing is not the same as having looked and found nothing.

### Complete empty result

`answer.kind` is `unknown` with `absence_is_a_claim: true`, as in
`chargeback` above. Octet cannot produce this shape, and the envelope does not
let it: its answer kind sets `absence_is_a_claim: false`, so an empty reached
set stays visibly non-assertive.

### Unfinished analysis

A limit stopped traversal:

```json
{
  "result": {
    "status": {"analysis": "stopped_by_limit", "snapshot": "complete", "question": "in_fragment", "explanation": "complete", "failure": null},
    "outcome": "exhausted",
    "limit": {"name": "tuples", "observed": 512, "limit_value": 512, "analysis_stopped": true}
  }
}
```

Memory IR reports `Exhausted { attempted }` for instance or round limits; Octet
reports `Truncation { analysis_stopped: true }` per exhausted dimension and sets
`Truncated` or `TruncatedAndIncompleteSnapshot`. Both leave reachability
explicitly unfinished, so no consumer can read the truncated set as the answer.

### Truncated explanation

The analysis finished and the explanation did not fit:

```json
{
  "result": {
    "status": {"analysis": "finished", "snapshot": "complete", "question": "in_fragment", "explanation": "truncated", "failure": null},
    "outcome": "complete",
    "derivation": {"claims_minimal": false, "truncated": true, "nodes": []}
  }
}
```

Memory IR reports `Complete { truncated_explanation: true }` when an answer's
explanation hits `max_explanation`; Octet sets `output_truncated` while the
status stays complete. The answer stays complete in both, and the empty `nodes`
list above is the point: never read a truncated explanation as an empty one
without the `truncated` flag.

## Derivation trace and the minimality boundary

The example-1 derivation traces every conclusion to supplied premises:

| Node | Stated | Premises supplied | Trace |
|---|---|---|---|
| `shipment` | `order.shipment = released` | `settled` | the golden DAG's only input for the `shipment` rule |
| `settled` | `order.settled = yes` | `invoice`, `payment` | both `DerivedFrom` sources, conjunctively |
| `invoice` | `invoice.amount = 120` | none | a record the history introduced and did not retract |
| `payment` | `payment.amount = 120` | none | a record the history introduced and did not retract |

Every premise is a node of the same derivation, at the same checkpoint, in the
same snapshot. Nothing outside that list is used. That is what a bounded
derivation may claim.

What it may **not** claim without a separately defined check:

- **Minimality.** The `minimal_support` block appears only because Memory IR's
  harness runs a separate exhaustive enumeration over a support of at most 12
  records. Octet's selected witness is a predecessor tree, not a minimal set, so
  it carries `claims_minimal: false` and no `minimal_support` at all.
- **Whole-query completeness.** Reaching 4 of 4 records in one chain says
  nothing about the index's other records; the Octet boundary states this and
  the envelope keeps it as a mandatory field.
- **Absence.** Only an answer kind that sets `absence_is_a_claim: true`, over a
  scope declared complete, may assert that nothing holds.

## Validation and authority

An envelope may be checked without trusting either side:

1. **Scope.** The answer may only name facts the snapshot's scope carries, and
   only relation kinds in `request.admitted_relations`.
2. **Version negotiation.** A reader compares `interchange` and each revision
   string; a revision it does not implement is a refusal (`error` with
   `failure.kind = binding_mismatch`), never a best-effort read.
3. **Reference validation.** Every `premises` entry, `selected_edges` endpoint
   and `closures` endpoint must resolve to a node or occurrence in the same
   envelope. An unresolvable reference is a malformed explanation, not a
   shorter one.
4. **Status agreement.** A derivation that is present while `answer` is null, or
   a `complete` outcome with `analysis = stopped_by_limit`, is internally
   inconsistent and is refused.
5. **Boundary.** A non-empty `boundary` is required. It is not decorative: it is
   the only field that says what the report does not authorise.

These checks are executable. `docs/derivation-interchange/examples/` holds nine
whole envelopes: the two mapped examples, the seven awkward cases, and the
refusal and unsupported shapes. `scripts/check-derivation-interchange.sh`
enforces the rules above with `jq`, `scripts/verify.sh` runs it with the bound
source evidence, and `scripts/test-verify.sh` proves it fails on a violated rule,
on an empty example set and on a missing `jq`. The fragments in the sections
above stay in the prose; the files are what a producer would have to emit, and a
consumer can run the same checker against its own output.

A derivation never authenticates its premises, promotes a model claim to a
verified observation, authorises execution, or exposes source contents that the
caller could not otherwise read. Both pilots already say so — Memory IR's
cross-check obtains no such authority by being test-only, and Octet's
`INDEX_BOUNDARY` denies the rest.

## Decision

**Keep-local implementation and ownership; adopt the envelope as a documented
vocabulary only.** No shared crate, no dependency, no cross-repository owner.

| Decision element | Value |
|---|---|
| Owner | `brittonr`, as the owner of this repository and both pilot repositories, for the vocabulary text only |
| Outcome | keep-local: each pilot keeps its own structures and evaluators; `derivation-interchange/1` is a mapping document |
| Compatibility and version policy | within `/1`, fields may be added and revision values may change; the six outcome names, the five status axes and the prohibition on inventing values require `/2`. A consumer that cannot supply a field writes `{"status": "unavailable", "reason": ...}`; a consumer that does not implement a revision refuses rather than degrades |
| Adoption cost today | zero: nothing in either repository changes, and no consumer reads the envelope |
| Adoption cost for a future consumer | it must supply the six binding groups (snapshot, source revision, scope, fact schema, rule revision, evaluator semantics), declare completeness, state relation availability, and carry its boundary; it may drop fields only with an explicit `unsupported` or `unavailable` outcome |
| Deferral | any shared implementation is deferred until a third consumer presents a question the vocabulary alone cannot answer; two pilots that both rejected shared engines do not justify one |

Reasons, from the evidence above:

1. Both pilots independently produced the same six binding groups and the same
   separation of finished analysis, incomplete snapshot, unsupported question,
   unavailable relation family, exhausted limit and error — that agreement is
   worth writing down once.
2. Both pilots independently rejected sharing an engine, and the one experiment
   that measured it (Octet #4) found no cost or correctness advantage. A shared
   crate would contradict its own pilot evidence.
3. The irreducible differences are exactly the fields the vocabulary keeps
   domain-specific — answer kind, occurrences, "outside the fragment" versus "a
   hole in the snapshot", witness guarantee, authority. Unifying those would
   destroy the distinctions each pilot spent effort establishing.
4. The adoption cost of a shared implementation is not repaid: neither pilot has
   a second consumer, and this repository's crate boundaries are `no_std + alloc`
   cores that a wire envelope would not touch.

## Non-claims

- No envelope is implemented, produced or consumed anywhere, and no test or
  benchmark was run for this study.
- The two example snapshots are transcriptions of structures that exist at
  `6b494733` (this repository) and `f34f4d30` (`~/git/octet`); the digests quoted
  are computed as stated from those fixtures, and the Octet revision strings
  `hash-a`..`hash-d` are the fixture's stand-ins, not artifact digests.
- The study makes no claim of statistical significance, no cost model, and no
  universal rule language: it maps two positive fragment evaluators and one
  typed traversal.
- Nothing here reopens #3, extends #5's equivalence claim, introduces truth
  maintenance, or defines negation, threshold or resolution semantics.
