# neural-stream memory IR

The typed Memory IR of `OnixResearch/neural-stream`: seven `no_std` functional
cores, the imperative shell with its ports and adapters, the source-only case
service, and a `no_std` derived-state evaluation harness over the cores.

| Crate | Role |
|---|---|
| `rust/memory-ir-contracts-core` | artifact envelopes, payload contracts, shared query/linker sensitivity |
| `rust/memory-ir-planner-core` | deterministic dependency-graph invalidation planning |
| `rust/memory-ir-policy-core` | content-bound conflict policy and reopening |
| `rust/memory-ir-image-core` | task-memory linker and non-canonical views |
| `rust/memory-ir-store-core` | versioned repository transition and recovery policy |
| `rust/memory-ir-query-core` | epoch-bound query and recall policy |
| `rust/memory-ir-core` | admission, retention, recovery, choreography, coordinator, materialization, patch, pilot, looped adapter, successor, summary zoom, matched benefit |
| `rust/memory-ir-derived-state-eval` | derived-state evaluation harness: symbolic fixture pack, gold answers and witnesses, diagnosis and maintenance metrics over planner, policy and query (see its README) |
| `rust/memory-ir-shell` | ports and adapters, effect execution, receipts |
| `rust/memory-ir-case-service` | source-only case service, not a released component |

The seven cores are `no_std + alloc`; planner, policy and image depend inward on
contracts, store on contracts and planner, query on contracts, planner and store,
pilot on contracts, planner, image, store and query, and the combined core crate
on those same five. The evaluation harness is `no_std + alloc` too and depends on
contracts, planner, policy, store and query; nothing depends on it. Any other
inward edge is unreviewed.

## Provenance

Extracted from the upstream commit `25cc67c1d100972f478a0a89bc02d89e2bd3daef` with `git filter-repo`, keeping only
the `rust/memory-ir-*` paths. **History and authorship are preserved**: this
repository lands on 260 commits of upstream ancestry rather than a snapshot, and
every later local commit sits on top of that chain.

Extraction is not release. No crate here has a publication, admission or campaign
authority; the shell's evidence runners and the campaign that produced their
receipts remain upstream.

## Licensing

Owner-controlled authored work is `AGPL-3.0-only` (`LICENSE`). Third-party,
externally generated and unproven material remains separately scoped by
`LICENSE-PENDING.md`. See `NOTICE.md`. No public release is approved.

## Building

Each crate is its own cargo workspace with its own `Cargo.lock`; there is no
root `Cargo.toml`. Every dependency pin is committed, so a build is `--offline`
and `--locked` with a pinned toolchain:

```bash
cd rust/memory-ir-contracts-core && cargo test --offline --locked --workspace --all-targets --all-features
```

## Verification

`scripts/verify.sh` runs that same `--offline --locked` test invocation for every
core workspace and the evaluation harness, one process per crate, against one
shared git-ignored `target/` directory (`CARGO_TARGET_DIR` overrides it; a
relative value is resolved against the repository root so every crate shares
it):

Before any crate runs, `scripts/test-verify.sh` exercises the runner's own
failure classes in a throwaway copy of the scripts: `--list` (also without cargo
on PATH), an unknown crate, a non-numeric and an unsatisfiable free-space
threshold, an unclassified crate directory, a listed crate whose directory is
missing, a real copied receipt whose verified record count must be reported,
that same receipt with tampered bytes, an escaped path or a missing bind, an
interrupted vendored run restoring `Cargo.lock`, also when a second signal hits
the restore, the fmt/clippy skip lines for a toolchain without those components,
a `compile_fail` doctest that compiles while the tests pass, a crate without a
library target, an empty evidence inventory, and the shell's scratch tree from a
stub upstream checkout: its default summary line unchanged, and in cohort mode
the skip and run counts, a refused stray cohort name, a missing upstream cohort,
and the same cohort commit under a hostile git configuration and on a rerun. It
also checks that no cargo step, for a core or for the shell, sees a caller's git
variables (below). Only a dependency-free stub crate is built, and
`MEMORY_IR_SKIP_SELF_TEST=1` suppresses the step (the self-test uses that on its
copied runner). The self-test clears every `GIT_*` variable it inherits, so its
own git reads see only the scratch repositories.

Before anything else, the runner clears the caller's git repository and
configuration variables: `GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`,
`GIT_OBJECT_DIRECTORY`, `GIT_ALTERNATE_OBJECT_DIRECTORIES`, `GIT_COMMON_DIR`,
`GIT_NAMESPACE`, `GIT_CONFIG` and every `GIT_CONFIG_*`. Git exports such
variables to its hooks and `git -c` hands its settings on, and the shell's tests
run git: one that inherited `GIT_DIR` committed onto the caller's repository.
The self-test, every cargo step and the tests cargo runs see none of them.

Each crate is checked with `cargo fmt --check` before its tests, so a formatting
drift is reported as `FAILED (rustfmt drift)` instead of accumulating unnoticed;
a toolchain without rustfmt reports `fmt skipped (no rustfmt)`, mirroring the
wasm32 line, rather than failing every crate.

A crate whose tests pass then runs its doctests with
`cargo test --offline --locked --workspace --doc --all-features`, in the same
environment and with the same vendored patch as its tests (`doctests ok`, or
`FAILED (doctests)`). The test invocation's `--all-targets` leaves doctests out
and `cargo doc` does not run them, yet a `compile_fail` doctest is the only check
that a private field or an affine type stays that way. A crate without a library
target reports `doctests skipped (no library target)`.

A crate whose tests and wasm32 check pass is documented with
`RUSTDOCFLAGS="-D warnings" cargo doc` (`docs ok`); a toolchain without rustdoc
reports `docs skipped (no rustdoc)`. After that, its lints are denied:
`cargo clippy -- -D warnings` runs as `-- <crate>: clippy ok`, so a warning is a
failure rather than a review-time habit; a toolchain without the clippy component
reports `clippy skipped (no clippy)` instead of failing every crate.

Before the first write it requires free space on that filesystem
(`MEMORY_IR_MIN_FREE_MB`, default 512 MiB) and exits 2 if it is that full,
because a mid-write ENOSPC truncates a `Cargo.lock` or receipt instead of
failing cleanly. The value must be a non-negative integer; anything else is a
usage error (exit 2) rather than a silently disabled guard.

```bash
PATH="$HOME/.rustup/toolchains/1.96.1-x86_64-unknown-linux-gnu/bin:$PATH" scripts/verify.sh
```

It defaults to the seven cores and the evaluation harness, which depend on
nothing outside this repository. Two crates are excluded by default and need
their upstream closure:

| Crate | External requirement |
|---|---|
| `memory-ir-shell` | a neural-stream checkout named by `MEMORY_IR_UPSTREAM_DIR`, for the sibling `concatenative-skill-core` workspace and the upstream files the shell embeds or reads; private `animus`, `chaoscontrol`, `choregraph`, `kamacite` and `mantle` git sources in the local cargo cache |
| `memory-ir-case-service` | the pinned `blake3 = "=1.8.2"` crate from the reviewed vendor set |

With `MEMORY_IR_UPSTREAM_DIR=/path/to/neural-stream`, the runner rebuilds
`target/memory-ir-shell-upstream` from this checkout's `rust/` plus, from that
checkout, `rust/concatenative-skill-core`, the three files the shell embeds
(`config/generated/memory-policy.json`,
`config/generated/memory-policy.manifest.json` and
`research/current/memory_compiler_successors/PREREGISTRATION.md`), and the frozen
research files its looped, parity and coordinator tests read. It verifies the
shell there with `RUSTC_BOOTSTRAP=verified_logic`, which its `verified-logic`
dependency needs on a stable toolchain, and with `NS_NATIVE_TEST_BIN` set to the
directory of `timeout` on `PATH` unless already set. It skips, by exact name, the
23 tests listed in `scripts/shell-host-bound-tests.txt`, which check summary-zoom
D custody against the committed blobs of frozen inputs, neural-stream's own
history or a host-specific source gate; every other shell test runs, and the line
reads `ok (23 host-bound tests skipped; ...)`. The repository must not lie under
`/tmp`: the shell's custody tests refuse a checkout beneath their `/tmp` store
root.

`MEMORY_IR_SHELL_COHORT=1` opts in to 19 of those 23, listed in
`scripts/shell-cohort-tests.txt`: among them the FINAL arm matrix, the forged
omitted-child control, and the stale and poison controls. They need nothing from
neural-stream except the frozen cohort
`research/current/epoch_bound_summary_zoom_prospective_d` committed at HEAD of
the repository that holds the tree, so the runner copies that directory from the
checkout (naming it when absent) and commits it in a new git repository at the
scratch tree's root. The commit is the same object on every run: git keeps only
`PATH` from the caller's environment and reads no system, global or user
configuration, so no hooks, signing, ignore rules or caller identity apply, and
its own identity and dates are fixed. The line then reads `ok (4 host-bound tests
skipped, 19 cohort tests run; ...)`. Of the four left,
`cases::tests::prospective_families_sources_and_model_inputs_are_independent_of_four_prior_cohorts`
needs no history either, only the four prior cohort directories as plain files
besides, which the runner does not copy; the other three need neural-stream
itself: its historical source commits, its supervisor script committed at HEAD,
or a clean, detached neural-stream checkout. A cohort name the host-bound list
lacks is refused before anything is built. The mode costs about three minutes of
test time, nearly all of it the FINAL arm-matrix test,
`summary_zoom::synthetic::run::tests::control::every_final_case_seed_arm_runs_real_model_free_host_and_preseal_effect_guard`.

`scripts/verify.sh --all` attempts them anyway and reports each failure rather
than skipping silently; `scripts/verify.sh --list` names every selectable crate.
Without `MEMORY_IR_UPSTREAM_DIR` the shell is reported as unbuildable, naming the
absent path dependency.

Each core, and the evaluation harness, that passes its tests is then compiled
for `wasm32-unknown-unknown` with `cargo check --lib`. A host build cannot show
that a crate is `no_std + alloc`, and that is the property the crate table
claims; the check is skipped, with a printed note, only when the toolchain has
no wasm32 standard library.

Every crate that passes is also documented with `RUSTDOCFLAGS="-D warnings"
cargo doc --no-deps`, because a missing doc comment is a compile error but a
broken intra-doc link is not.

The case service does run when the reviewed vendor closure is supplied. Point the
same command at it and the pinned `blake3` is patched in per run, with
`Cargo.lock` restored afterwards. The patch is applied in place, so run one
verification per checkout at a time; two concurrent runs can observe each other's
patched lock and restore the wrong bytes. A backup that comes out empty, or a
restore that does not land, fails that crate and keeps the backup; an interrupted
run restores the pending backup from an exit trap and stops there:

```bash
MEMORY_IR_VENDOR_DIR=/path/to/vendor scripts/verify.sh --all
```

That run also executes the `memory-ir-shell/src/query` tests, because the case
service compiles that module with `#[path]`; it is the only part of the shell
this checkout can build.

Before the crates, the same command runs `scripts/verify-evidence.sh`, which
rechecks every committed `rust/<crate>/octet-function-addresses.json` receipt
against the source bytes it binds. Those receipts are verification artifacts
only: each records `source_identity` as BLAKE3 of one source file, together with
per-function token addresses. A receipt can only be regenerated by the Octet
tool that produced it, and the current Octet canonicalizer is v2 while these
receipts are v1, so a changed file means the receipt is removed rather than
rewritten. The check uses `B3SUM` when set, otherwise `b3sum`, then the `blake3`
CLI, from `PATH`.
