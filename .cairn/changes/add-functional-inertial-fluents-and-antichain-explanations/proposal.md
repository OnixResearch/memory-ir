# Why

Cross-vault synthesis across `onix-insights-mneme/15-deloreis-dsl-functional-predicates-and-defeat.adoc`, `13-mneme-post-merge-audit-invariants.adoc`, `rsi-lab-mneme/09-weight-surgery-sft-delta-subtraction.adoc`, and `x-bookmarks-mneme` (`papers/arxiv-2611.05039.adoc` *ALBI* semantic anonymization; `papers/arxiv-2607.21204.adoc` *chrKanren*) identifies four high-leverage formal upgrades for `memory-ir`:

1. `rust/memory-ir-derived-state-eval/src/rules.rs` lacks explicit `Functional` (single-valued per epoch) and Kowalski–Sergot `Inertial` (persists over half-open `[start, end)` until terminated) predicate contracts and greatest-grounded-set withdrawal for cyclic derivations ($A \leftrightarrow B$).
2. Patch overrides lack non-destructive `PatchDefeat` edges with automatic reinstatement (the structural counterpart to surgical orthogonal delta subtraction in `rsi-lab/09`).
3. `diagnosis.rs` does not compress explanations into **minimal-support antichains** (`PosBool(X)` superset absorption) or separate `Dead(Defeated|Retracted|Expired)` from `Absent`.
4. Diagnosis tests lack ALBI-style **semantic-anonymization metamorphic tests** proving verdicts depend strictly on logical structure, never surface predicate names.

# What Changes

- Add `PredicateContract::{Functional, Inertial}`, greatest-grounded-set cyclic withdrawal, and non-destructive `PatchDefeat` + automatic reinstatement in `rust/memory-ir-core/src/patch.rs` and `rust/memory-ir-derived-state-eval/src/rules.rs`.
- Add minimal-support antichain compression and 3-way `Active` / `Dead(reason)` / `Absent` diffs in `rust/memory-ir-derived-state-eval/src/diagnosis.rs`.
- Add an ALBI semantic-anonymization metamorphic test suite in `rust/memory-ir-derived-state-eval/tests/diagnosis.rs`.
