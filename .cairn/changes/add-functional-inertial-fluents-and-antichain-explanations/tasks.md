# Tasks

## Phase 1 — Fluents, Cyclic Withdrawal, & Patch Defeat
- [ ] Add `PredicateContract::{Functional, Inertial}`, greatest-grounded-set withdrawal, and `PatchDefeat` + reinstatement in `rust/memory-ir-core/src/patch.rs` and `rust/memory-ir-derived-state-eval/src/rules.rs`.

## Phase 2 — Antichains, 3-Way Diffs, & Verification
- [ ] Add minimal-support antichain absorption and `Active`/`Dead`/`Absent` classification in `rust/memory-ir-derived-state-eval/src/diagnosis.rs`.
- [ ] Add ALBI semantic-anonymization metamorphic tests and regression tests in `rust/memory-ir-derived-state-eval/tests/diagnosis.rs`; pass `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`.
