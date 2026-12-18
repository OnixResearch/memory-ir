# Repository Guidelines

## Project overview

Source-only extraction of the `OnixResearch/neural-stream` Memory IR: seven
`no_std + alloc` functional cores, the imperative shell, a source-only case
service, and a `no_std + alloc` derived-state evaluation harness over the cores.
Nothing here has publication, admission, or campaign authority; the
shell's evidence runners and the campaign receipts remain upstream. Licensing is
split between `LICENSE` (owner-authored, AGPL-3.0-only), `LICENSE-PENDING.md`
and `NOTICE.md`; no public release is approved.

## Layout

`rust/<crate>` is an independent cargo workspace with its own `Cargo.lock`.
There is no root `Cargo.toml`, so no command runs "the whole repository" without
`scripts/verify.sh`.

| Path | Role |
|---|---|
| `rust/memory-ir-contracts-core` | envelope types, payload families, migration and compatibility policy |
| `rust/memory-ir-planner-core` | dependency-graph invalidation closure |
| `rust/memory-ir-policy-core` | content-bound conflict policy and reopening |
| `rust/memory-ir-image-core` | task-memory linker and non-required views |
| `rust/memory-ir-store-core` | versioned transition, replay, rollback, recovery |
| `rust/memory-ir-query-core` | epoch-bound query, paging, recall, accelerator conformance |
| `rust/memory-ir-core` | admission, retention, recovery, choreography, coordinator, materialization, latent memory store, patch, pilot, looped adapter, successor, summary zoom, matched benefit |
| `rust/memory-ir-derived-state-eval` | evaluation only: MemDerive-style fixture pack, gold answers, derivation DAGs and witnesses, failure diagnosis, maintenance metrics; drives planner, policy and query as black boxes (its README holds the non-claims and the go/no-go note) |
| `rust/memory-ir-shell` | ports, adapters, effects, receipts (needs the absent sibling `concatenative-skill-core`, private git sources and upstream files; `MEMORY_IR_UPSTREAM_DIR` supplies them, see the README) |
| `rust/memory-ir-case-service` | creator-issued synthetic episode service (needs vendored `blake3`) |
| `scripts/verify.sh` | offline, locked test runner for the cores and the evaluation harness; it also runs `scripts/verify-evidence.sh` and `scripts/check-derivation-interchange.sh` |
| `docs/derivation-interchange/` | the issue #6 study and the nine examples its checker enforces |
| `specs/<capability>/spec.md` | requirement text this repository maintains (see Traceability IDs) |

## Development commands

```bash
# All cores, and the evaluation harness, that depend only on this repository,
# one process per crate.
scripts/verify.sh
scripts/verify.sh --all            # include shell and case service, report failures
scripts/verify.sh memory-ir-core   # one crate
scripts/verify.sh --list

# Case service, when the reviewed vendor closure holds blake3-1.8.2. The script
# patches the pin in for the run and restores that crate's Cargo.lock, including
# from an exit trap when the run is interrupted.
MEMORY_IR_VENDOR_DIR=/path/to/vendor scripts/verify.sh --all

# Shell, from a neural-stream checkout. The script copies this checkout's rust/
# and the upstream files the shell needs into target/memory-ir-shell-upstream and
# verifies the shell there, skipping the 23 tests in
# scripts/shell-host-bound-tests.txt; see the README.
MEMORY_IR_UPSTREAM_DIR=/path/to/neural-stream scripts/verify.sh memory-ir-shell
# Opt in to 19 of those 23 (scripts/shell-cohort-tests.txt: FINAL arm matrix,
# forged omitted-child, stale and poison controls). The script also commits the
# frozen summary-zoom D cohort in a git repository at that tree's root. About
# three more minutes, nearly all of it the FINAL arm-matrix test.
MEMORY_IR_SHELL_COHORT=1 MEMORY_IR_UPSTREAM_DIR=/path/to/neural-stream scripts/verify.sh memory-ir-shell

# One crate, the same invocation the script uses.
cd rust/memory-ir-core && cargo test --offline --locked --workspace --all-targets --all-features
# Its doctests, which --all-targets leaves out; the script runs them as well.
cd rust/memory-ir-core && cargo test --offline --locked --workspace --doc --all-features

# Hygiene for a touched crate.
cd rust/memory-ir-core && cargo fmt --check
cd rust/memory-ir-core && cargo clippy --offline --all-targets -- -D warnings
```

`CARGO_TARGET_DIR` selects the build directory; the default is `target/` at the
repository root, which is git-ignored. Builds must stay `--offline --locked`;
changing a dependency pin is a reviewed change.

Before anything runs, `scripts/verify.sh` clears the caller's `GIT_DIR`,
`GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_OBJECT_DIRECTORY`,
`GIT_ALTERNATE_OBJECT_DIRECTORIES`, `GIT_COMMON_DIR`, `GIT_NAMESPACE`,
`GIT_CONFIG` and every `GIT_CONFIG_*`: the shell's tests run git, and one that
inherited `GIT_DIR` committed onto the caller's repository. A bare `cargo test`
clears nothing, so unset them before running the shell's tests by hand.

Every crate whose tests pass then runs its doctests with
`cargo test --offline --locked --workspace --doc --all-features` (`doctests ok`),
in the same environment as its tests. `--all-targets` leaves doctests out and
`cargo doc` does not run them, yet a `compile_fail` doctest is the only check on
several privacy and typestate guarantees. A crate without a library target
reports `doctests skipped (no library target)` instead of failing.

For every local crate (the cores and the evaluation harness) whose tests pass,
`scripts/verify.sh` also runs
`cargo check --offline --locked --target wasm32-unknown-unknown --lib`. That is
the check that proves the `no_std + alloc` claim; it is skipped with a printed
note when the toolchain has no wasm32 standard library.

The runner first exercises its own failure classes with
`scripts/test-verify.sh` (no crate is built), then checks each buildable crate with
`cargo fmt --check`, and
after its other checks `cargo clippy -- -D warnings` runs, so formatting drift and
lint warnings are reported by the runner rather than left to a manual step.

Every crate whose tests pass is then documented with

`RUSTDOCFLAGS="-D warnings" cargo doc --offline --no-deps`: `#![deny(missing_docs)]`
catches an undocumented item at compile time, but only rustdoc catches a broken
intra-doc link.

Each core also carries `dylint.toml` and `[workspace.metadata.octet]`, but the
Octet tool itself is not part of this repository, so `scripts/verify.sh` cannot
run that gate here and does not claim to. `cargo fmt --check` and `cargo clippy -- -D warnings` both run inside
`scripts/verify.sh`.

## Conventions that are load-bearing

- **Cores are pure.** No clocks, I/O, hashing, ambient state, or effects. The
  caller supplies every fact, including `Option<i64>` current time and
  `ContentIdentity` digests. A decision or plan never proves an effect occurred.
- **Expiry is exclusive.** `now >= valid_until` means expired, everywhere.
- **All-zero digest means absent.** Every acceptance path must reject the
  sentinel `ContentIdentity::from_digest([0; 32])`: policy, store, query, image,
  artifact envelopes, and coordinator checks all do.
- **No vacuous proof.** Emptiness must fail closed: required copy inventories,
  witnesses, corruption controls, and copy enumerations all refuse empty input,
  and a completeness claim needs an independent "enumeration complete" fact
  rather than the entries that happened to be supplied.
- **`debug_assert!` describes the accepted set.** Never assert something a
  release build would still accept from caller input; validation must reject
  first, then the assert documents that rejection.
- **Deterministic ordering.** Sort by content identity, then artifact identity;
  use `BTreeMap`/`BTreeSet`, never hash maps.
- **Closed error sets.** `#![deny(missing_docs)]`, `#![forbid(unsafe_code)]`,
  documented single-purpose enums.
- **Traceability IDs.** `// r[impl ...]` marks a requirement, `// r[verify ...]`
  marks the test for it. Requirement IDs live upstream, in `OnixResearch/neural-stream`
  `.cairn/specs/`, which has kept them as a historical record since the 2026-11-01
  split; reuse one or add none, never invent a new ID. To change a capability's
  requirements, copy its spec verbatim into `specs/<capability>/spec.md`, then
  amend it there in the same commit as the code it governs. So far
  `parametric-memory-materialization`, `memory-policy-conflict-resolution`,
  `memory-repository-query`, `memory-repository-query-package` and
  `memory-artifact-payloads` live here.
- **Bound source receipts.** Some crates commit
  `octet-function-addresses.json`, whose `source_identity` is BLAKE3 of the
  source file it records. Editing a bound file makes the receipt false. The
  generator that wrote these (Octet canonicalizer v1) is superseded by v2, so
  the receipt cannot be regenerated here: prefer leaving a bound file untouched,
  or remove the receipt in a commit that says why. `scripts/verify-evidence.sh`
  rechecks every receipt and runs as part of `scripts/verify.sh`.

## Tests

Integration tests live under `rust/<crate>/tests/`, either as flat files
(`tests/invalidation.rs`) or nested (`tests/<subsystem>/conformance.rs`). A flat
file is auto-discovered. A nested file only runs when something includes it:
either the crate's `Cargo.toml` registers it as a `[[test]]` target, or an
auto-discovered top-level file wires it with `mod`/`#[path]`
(`memory-ir-core/tests/materialization.rs` is the large example). Fixtures come
from a sibling `support.rs` and use small integer identities (`identity(3)`),
never hashing. When a behaviour is pinned, assert the exact decision or plan
field, not just that a call succeeded.

`memory-ir-case-service` compiles `memory-ir-shell/src/query` by `#[path]`, so
`#[cfg(test)]` items in that module run there — that is how the query flow's
tests execute in this checkout; the shell gate (`MEMORY_IR_UPSTREAM_DIR`) runs
them in the shell too.
`cargo fmt` in the case service does not reach that file: format it with
`rustfmt --edition 2024 rust/memory-ir-shell/src/query/*.rs`.

## Cross-Repo Rising-Tide Mandate

- **Never work around upstream bugs locally — fix them upstream:** Whenever an experiment, workflow, or integration uncovers a bug, missing primitive, performance bottleneck, or ergonomic gap in any of our repositories (`OnixResearch/*`, `onixcomputer/*`, `brittonr/*` — including `lattice`, `kiln`, `mneme`, `cairn`, `vein`, `octet`, `noble-lang`, `onix-core`, `OnixOS`, `rsi-lab`, and all `*-lab` repos), spawn a dedicated swarm worker (with a narrow Kiln claim) to fix it upstream in that repository with regression tests and merge to `main`, then immediately update the consuming repository and verify end-to-end.
- **No silent local workarounds:** Do not leave permanent monkey-patches or copy-pasted fallbacks in one repo for defects that belong in another owned repo; every improvement compounds across the entire ecosystem (*rising tides raise all ships*).

## Lattice-First Orchestration Mandate

- **Orchestrate multi-step & multi-lab workflows in Lattice (`*.ncl`), not Python or Bash glue:** Whenever a workflow chains two or more stages, invokes multiple `OnixResearch/*-lab` or fleet binaries, fans out parallel checks/arms, or branches on pass/fail/promotion gates, author and run it as a typed **Lattice Nickel DAG (`*.ncl`)** via `lattice` (calling compiled Rust CLIs directly from Lattice nodes, using native `Condition`, `Merge(All)`, and `Merge(First)` edges) rather than writing sequential Python or Bash orchestrator scripts.
- **Keep leaf helpers thin and atomic:** Python or shell scripts are strictly for single-node atomic compute/adapters (e.g., thin JSON formatting, GPU worker kernels, or single-stage unit logic), never for multi-stage pipeline orchestration, ad-hoc retry loops, or stringing together multiple lab tools.
- **Fix Lattice upstream when orchestration hits a gap:** If a workflow cannot be expressed cleanly in Lattice (e.g., missing node policy, timeout/resume behavior, or conditional merge edge case), apply the **Cross-Repo Rising-Tide Mandate** — fix it upstream in `OnixResearch/lattice` with regression tests and merge to `main` instead of falling back to Python/Bash orchestration.
