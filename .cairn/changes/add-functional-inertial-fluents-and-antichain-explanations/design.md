# Design: Functional/Inertial Fluents, Non-Destructive Defeat, & Antichain Diagnosis

## 1. Fluent Contracts & Greatest-Grounded-Set Withdrawal (`patch.rs`, `rules.rs`)
- Add `PredicateContract::{Functional, Inertial}` over half-open `[start, end)` epochs.
- Replace least-fixpoint withdrawal on cyclic supports ($A \leftrightarrow B$) with greatest-grounded-set reachability so withdrawing a root cleanly collapses self-supporting cycles.
- Model overrides as explicit `PatchDefeat` edges: defeating a patch retracts its consequences while preserving orthogonal patches; defeating the defeater automatically reinstates the original conclusion.

## 2. Minimal-Support Antichains & 3-Way Diffs (`diagnosis.rs`)
- Apply bounded DNF superset absorption to emit minimal independent support cut-sets (`minimal_supports`) alongside `Active`, `Dead(Defeated | Retracted | Expired)`, and `Absent` classifications.

## 3. ALBI Semantic-Anonymization Metamorphic Suite (`tests/diagnosis.rs`)
- Alpha-rename all entity/predicate identifiers consistently and assert exact isomorphism of `Frontier`, `FailureClass`, and `minimal_supports`.

## Verification Plan
- `cargo test --workspace` asserting cyclic collapse, double-defeat reinstatement, antichain minimality (no set is a strict subset of another), and semantic-anonymization invariance.
