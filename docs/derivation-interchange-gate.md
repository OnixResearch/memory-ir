# Derivation-interchange gate check (issue #6)

Issue #6 is deferred by its own activation gate:

> Begin only after **at least two independent useful pilots** demonstrate
> compatible needs … each qualifying pilot needs a real consumer question and a
> keep/revise/stop decision supporting reuse.

This record checks that gate against the pilots named in the issue. It proposes
no contract, no shared engine, no crate dependency and no cross-repository
owner.

**Update.** The second check below found the gate met, so the study has since
started: `docs/derivation-interchange-study.md`.

## Candidate pilots at the first check

| Pilot | State | Decision record | Inspectable from this workstation |
|---|---|---|---|
| Memory IR #5, independent positive-fragment evaluator | closed, completed in this repository | `rust/memory-ir-derived-state-eval/README.md`, "Independent positive-rule cross-check": **keep, as a test-only cross-check** | yes: the evaluator, corpus, comparison and measurement are in the tree |
| Seaglass #1, bounded Datalog analysis | closed as completed; the closing comment cites `76e77201d` on its `master` | cited, not read | no: the GitHub mirror reachable here has `main` at `ba123c9` without that commit and no Datalog pilot document, so its fragment, snapshot fields, measurements and decision text are unverified here |
| Octet #4, typed multi-hop evidence queries | open at this check; closed as completed afterwards | the second check below | yes, after closure: `f34f4d30` in `~/git/octet` |

## Gate verdict

**Not met by verifiable evidence: one of the two required pilots has an
inspectable decision record.** The second pilot's issue is closed with a
completion comment, which is a keep decision in its own repository, but this
repository cannot read its fragment, its snapshot fields, its costs or its
decision text, and the study's first acceptance item asks for the two decision
records themselves plus real consumer examples.

## Decision

**Defer**, as the issue permits. No contract is proposed, nothing in this
repository depends on the outcome, and no owner is designated.

## What would activate the study

1. The second pilot's decision record becomes inspectable: its supported
   fragment and exclusions, its snapshot and result fields, its measured
   projection/evaluation/explanation costs, and its keep/revise/stop text.
2. One real consumer example from each pilot: a question asked, the snapshot it
   was asked against, and the bounded explanation returned.

## Hypothesis for that study (not a contract)

Both issues' own text already declares the same binding groups — snapshot or
source revision, rule revision, fact schema, evaluator semantics, stable fact
and occurrence identities, and explicit limits — and the same outcome split:
complete, incomplete, unsupported, unavailable, exhausted, error, with
explanation truncation kept distinct from an incomplete result and recorded
edges kept distinct from a positive derivation. That overlap is the hypothesis
the study would test against real consumer examples; it is not evidence that
one envelope fits both, and it confers no authority: a derivation authenticates
no premise, promotes no model claim and exposes no inaccessible source content.

The Memory IR side of any such comparison is fixed by this repository's own
pilot: a derivation names artifact identities and the exact premises its rule
used, never payload bytes (`tests/crosscheck/evaluator.rs`).

## Second check: the gate is met

Octet #4 closed after the check above, with a completion comment and a pilot
commit.

- The consumer question: how a changed source or policy revision reaches
  evidence records, dependent receipts and artifact/requirement claims through
  several explicitly typed relationships.
- The pilot: `f34f4d30` in `~/git/octet`, an opt-in experiment over the existing
  codebase index with a typed-edge reference traversal, a fixed-rule evaluator,
  one deterministic selected witness, relation availability and limit
  semantics, and 20 tests, plus the Cairn change
  `.cairn/changes/type-multihop-evidence-queries/`.
- The decision: **stop** on a Crepe/Datalog dependency. On the covered fixtures
  both evaluators perform the same edge examinations and derive the same
  occurrences and witness, while Datalog adds rule instrumentation and a second
  traversal. The typed traversal remains the implementation.
- The measured cost: 3 edge examinations, 3 derived occurrences, 4 witness
  nodes and 3 selected edges on the four-record chain, identical for both
  evaluators.

That is a second pilot whose decision record and real consumer example are both
inspectable from this workstation, in a repository independent of this one and
of the Seaglass pilot. Seaglass #1 remains unreadable here, and is not needed:
the required two are met.

The study this gate was holding back is `docs/derivation-interchange-study.md`.
Its outcome is keep-local: the vocabulary of snapshots and bounded explanations
is documented once, and no contract, shared engine, crate dependency or
cross-repository owner is proposed.
