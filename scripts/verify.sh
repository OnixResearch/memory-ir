#!/usr/bin/env bash
# Verify the Memory IR crates that build from repository-local sources only.
#
# Every crate under rust/ is its own cargo workspace
# there is no root manifest to run. This script runs the same offline, locked
# test invocation for each selected crate, then its doctests, which that
# invocation's --all-targets leaves out, and reports a summary line per step.
# Committed Octet function-address receipts are checked first, because each one
# binds the exact bytes of the source files it records, and the derivation
# interchange examples are checked against their documented envelope.
#
# Usage: scripts/verify.sh [--all] [crate ...]
#   (no arguments)   verify the crates with path-only dependencies: the cores
#                    and the derived-state evaluation harness
#   --all            additionally verify crates with external dependencies
#   crate ...        verify exactly the named crates (rust/<name>)
#   --list           print every selectable crate and exit
#
# Environment:
#   CARGO                      cargo executable (default: cargo from PATH)
#   CARGO_TARGET_DIR           build directory (default: target/ in this repository)
#   MEMORY_IR_VENDOR_DIR       reviewed vendor closure; when it holds
#                              blake3-1.8.2 the case service is verified too, and
#                              its Cargo.lock is restored afterwards
#   MEMORY_IR_UPSTREAM_DIR     a neural-stream checkout; when set, memory-ir-shell
#                              is verified in a scratch tree that adds the upstream
#                              files it needs (shell_upstream_paths below)
#   MEMORY_IR_SHELL_COHORT     set to 1, with MEMORY_IR_UPSTREAM_DIR, to also run
#                              the host-bound shell tests that need only the
#                              frozen summary-zoom D cohort (see below)
#   NS_NATIVE_TEST_BIN         directory holding `timeout` for the shell's native
#                              tests (default: the directory of `timeout` on PATH)
#   MEMORY_IR_MIN_FREE_MB      free space required under the target directory
#                              before any crate runs (default: 512)
#   MEMORY_IR_SKIP_SELF_TEST   set to 1 to skip the runner's own self-test
#                              (the self-test uses it on its copied runner)
#
# Exit status: 0 verified, 1 verification failed, 2 usage or environment error.
#
# Run one verification per checkout at a time: the case-service branch patches
# Cargo.lock in place, so two concurrent runs can observe each other's truncated
# or patched lock and restore the wrong bytes. An exit trap restores a pending
# backup when the run is interrupted between patching and the explicit restore;
# INT or TERM ends the run there (status 130 or 143).
#
# Before anything else the runner clears the caller's git repository and
# configuration variables: GIT_DIR, GIT_WORK_TREE, GIT_INDEX_FILE,
# GIT_OBJECT_DIRECTORY, GIT_ALTERNATE_OBJECT_DIRECTORIES, GIT_COMMON_DIR,
# GIT_NAMESPACE, GIT_CONFIG and every GIT_CONFIG_* variable. The self-test,
# every cargo step and the tests cargo runs see none of them.
#
# `memory-ir-shell` path-depends on the absent sibling `concatenative-skill-core`
# workspace, embeds upstream files and reads others at run time, so without
# MEMORY_IR_UPSTREAM_DIR it is reported as unbuildable. With it, the runner copies
# this checkout's rust/ and those upstream paths into target/memory-ir-shell-upstream
# and verifies the shell there, with RUSTC_BOOTSTRAP=verified_logic for its
# verified-logic dependency. That tree must not lie under /tmp: the shell's custody
# tests refuse a checkout beneath their /tmp store root. Its private git sources
# must already be in the local cargo cache, because every build is offline. The
# tests named in scripts/shell-host-bound-tests.txt are skipped by exact name:
# they check summary-zoom D custody against the committed blobs of frozen
# inputs, neural-stream's own history or a host-specific source gate. With
# MEMORY_IR_SHELL_COHORT=1 the runner also copies the frozen cohort
# (shell_cohort_path below) into the tree and commits it in a new git repository
# at the tree's root, then runs the host-bound tests named in
# scripts/shell-cohort-tests.txt instead of skipping them. It refuses a cohort
# list that names a test the host-bound list does not.
# `memory-ir-case-service` pins `blake3 = "=1.8.2"`, which comes from the vendor
# closure; without `MEMORY_IR_VENDOR_DIR` it is reported as a failure unless the
# crate is deselected. The evidence check needs a BLAKE3 executable (`b3sum`);
# see scripts/verify-evidence.sh. Its exit 2 (no usable hasher) is an environment
# error for this script too, so it exits 2 rather than reporting stale evidence.

set -euo pipefail

# The shell's tests run git, and a test that inherited the caller's GIT_DIR
# committed onto the caller's repository. Git exports GIT_DIR, GIT_WORK_TREE and
# the like to its hooks, `git -c` hands GIT_CONFIG_PARAMETERS to its children,
# and GIT_CONFIG redirects what `git config` writes. Clear them before anything
# runs, in every mode.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_OBJECT_DIRECTORY \
  GIT_ALTERNATE_OBJECT_DIRECTORIES GIT_COMMON_DIR GIT_NAMESPACE
for git_variable in ${!GIT_CONFIG@}; do
  case "$git_variable" in
    GIT_CONFIG | GIT_CONFIG_*) unset "$git_variable" ;;
  esac
done

root="$(cd "$(dirname "$0")/.." && pwd)"
local_crates=(
  memory-ir-contracts-core
  memory-ir-planner-core
  memory-ir-policy-core
  memory-ir-image-core
  memory-ir-store-core
  memory-ir-query-core
  memory-ir-core
  memory-ir-derived-state-eval
)
external_crates=(memory-ir-shell memory-ir-case-service)
# Everything memory-ir-shell needs from a neural-stream checkout: its sibling path
# dependency, three files it embeds at compile time, and the frozen research files
# its looped, parity and coordinator tests read at run time.
shell_upstream_paths=(
  rust/concatenative-skill-core
  config/generated/memory-policy.json
  config/generated/memory-policy.manifest.json
  research/current/memory_compiler_successors/PREREGISTRATION.md
  research/current/looped_model_adapter
  research/current/memory_ir_typed_core/fixtures/invalidation_v2.json
  environment/ouro/compatibility.py
  environment/ouro/requirements.lock
)
shell_tree="$root/target/memory-ir-shell-upstream"
shell_skip_file="$root/scripts/shell-host-bound-tests.txt"
# The frozen summary-zoom D cohort, and the host-bound tests that need nothing
# else from neural-stream once it is committed (MEMORY_IR_SHELL_COHORT=1).
shell_cohort_path=research/current/epoch_bound_summary_zoom_prospective_d
shell_cohort_file="$root/scripts/shell-cohort-tests.txt"

usage() {
  # Print the leading comment block without hardcoding its length.
  awk 'NR == 1 { next } /^#/ { sub(/^# ?/, ""); print; next } { exit }' "$0"
}

select_crate() {
  local candidate="$1"
  local name
  for name in "${local_crates[@]}" "${external_crates[@]}"; do
    if [ "$name" = "$candidate" ]; then
      return 0
    fi
  done
  echo "unknown crate: $candidate" >&2
  return 1
}

is_local_crate() {
  local candidate="$1"
  local name
  for name in "${local_crates[@]}"; do
    if [ "$name" = "$candidate" ]; then
      return 0
    fi
  done
  return 1
}

# Print the first dependency path declared by the crate in directory $1 that the
# tree does not contain, so the failure names the missing workspace instead of
# surfacing as an unresolved manifest.
missing_path_dependency() {
  local crate_dir="$1"
  local dependency target
  awk '
    /^\[(dependencies|dev-dependencies|build-dependencies)\]/ { section = 1; next }
    /^\[/ { section = 0 }
    section {
      rest = $0
      while (match(rest, /path = "[^"]*"/)) {
        print substr(rest, RSTART + 8, RLENGTH - 9)
        rest = substr(rest, RSTART + RLENGTH)
      }
    }
  ' "$crate_dir/Cargo.toml" |
    while read -r dependency; do
      target="$(cd "$crate_dir" && realpath -m "$dependency")"
      if [ ! -f "$target/Cargo.toml" ]; then
        echo "$dependency"
        break
      fi
    done
}

# Succeed when the crate in directory $1 has a library target. Cargo refuses
# `test --doc` without one, so such a crate is reported instead of failed. Cargo
# discovers src/lib.rs on its own; a [lib] section can name another path.
has_library_target() {
  local crate_dir="$1"
  [ -f "$crate_dir/src/lib.rs" ] || grep -q '^\[lib\]' "$crate_dir/Cargo.toml"
}

# Print the directory whose `timeout` the shell's native tests execute. The tests
# read NS_NATIVE_TEST_BIN at compile time; `type -P` skips a shell builtin of the
# same name, which would otherwise hide the executable.
shell_native_bin() {
  local dir="${NS_NATIVE_TEST_BIN:-}" executable
  if [ -z "$dir" ]; then
    executable="$(type -P timeout || true)"
    if [ -z "$executable" ]; then
      return 1
    fi
    dir="$(dirname "$(readlink -f "$executable")")"
  fi
  if [ ! -x "$dir/timeout" ]; then
    return 1
  fi
  printf '%s\n' "$dir"
}

# Succeed when test list $1 names test $2. Blank lines and # comments are not
# names; every other line is one exact test path.
lists_name() {
  local list="$1" wanted="$2" name
  while IFS= read -r name || [ -n "$name" ]; do
    case "$name" in
      '' | '#'*) continue ;;
    esac
    if [ "$name" = "$wanted" ]; then
      return 0
    fi
  done <"$list"
  return 1
}

# Commit the copied cohort in a new git repository at the scratch tree's root.
# The cohort tests compare each frozen input with its blob at HEAD of the
# repository that holds the tree; without one there, git would find this
# checkout's repository, which does not hold the cohort. Git keeps only PATH from
# the caller's environment, so no system, global or per-user configuration,
# attributes or ignore rules apply, and no repository or identity is inherited.
# Without a template there are no hooks; signing is off; the identity, the dates
# and the SHA-1 object names the tests expect are fixed. Every run therefore
# commits the same objects, and the tree is rebuilt first, so a rerun never finds
# an earlier repository.
commit_shell_cohort() {
  local date='2000-01-01T00:00:00+0000'
  local -a scratch_git=(
    env -i "PATH=$PATH" GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null
    GIT_ATTR_NOSYSTEM=1 GIT_AUTHOR_NAME=memory-ir GIT_AUTHOR_EMAIL=memory-ir@invalid
    GIT_AUTHOR_DATE="$date" GIT_COMMITTER_NAME=memory-ir
    GIT_COMMITTER_EMAIL=memory-ir@invalid GIT_COMMITTER_DATE="$date"
    git -C "$shell_tree"
  )
  "${scratch_git[@]}" init --quiet --template= --object-format=sha1 --initial-branch=main &&
    "${scratch_git[@]}" add -- "$shell_cohort_path" &&
    "${scratch_git[@]}" commit --quiet --no-verify --no-gpg-sign \
      --message="frozen summary-zoom D cohort"
}

# Rebuild the scratch tree from this checkout's rust/ and the upstream paths and,
# when $2 is 1, the frozen cohort committed at the tree's root. On failure print
# the reason and return 1; the tree is rebuilt on every run, so a stale copy is
# never verified.
#
# Extraction stamps every file with the current time (--touch). Cargo decides
# freshness by mtime, and preserved times can be older than artifacts a later
# build left in CARGO_TARGET_DIR from other content, such as a mutant compiled in
# this same scratch tree. Cargo would then reuse those artifacts and verify code
# that is not in the checkout.
prepare_shell_tree() {
  local upstream="$1" with_cohort="$2" path
  local -a paths=("${shell_upstream_paths[@]}")
  if [ "$with_cohort" -eq 1 ]; then
    paths+=("$shell_cohort_path")
  fi
  for path in "${paths[@]}"; do
    if [ ! -e "$upstream/$path" ]; then
      echo "MEMORY_IR_UPSTREAM_DIR lacks $path"
      return 1
    fi
  done
  if ! rm -rf "$shell_tree" || ! mkdir -p "$shell_tree"; then
    echo "cannot create $shell_tree"
    return 1
  fi
  if ! tar -C "$root" --exclude=target -cf - rust | tar -C "$shell_tree" --touch -xf -; then
    echo "cannot copy rust/ into $shell_tree"
    return 1
  fi
  for path in "${paths[@]}"; do
    if ! tar -C "$upstream" --exclude=target -cf - "$path" | tar -C "$shell_tree" --touch -xf -; then
      echo "cannot copy $path from MEMORY_IR_UPSTREAM_DIR"
      return 1
    fi
  done
  if [ "$with_cohort" -eq 1 ] && ! commit_shell_cohort >/dev/null; then
    echo "cannot commit $shell_cohort_path in a git repository at $shell_tree"
    return 1
  fi
}

selected=()
case "${1:-}" in
  -h|--help)
    usage
    exit 0
    ;;
  --list)
    printf '%s\n' "${local_crates[@]}" "${external_crates[@]}"
    exit 0
    ;;
esac

include_all=0
for argument in "$@"; do
  case "$argument" in
    --all)
      include_all=1
      ;;
    -*)
      echo "unknown option: $argument" >&2
      usage >&2
      exit 2
      ;;
    *)
      # An unknown crate name is a usage error, not a verification failure:
      # exit 1 is reserved for crates that were selected and did not pass.
      if ! select_crate "$argument"; then
        exit 2
      fi
      selected+=("$argument")
      ;;
  esac
done

# A crate directory that this script does not classify is verified by nobody.
unclassified=()
for manifest in "$root"/rust/*/Cargo.toml; do
  [ -f "$manifest" ] || continue
  name="$(basename "$(dirname "$manifest")")"
  is_classified=0
  for listed in "${local_crates[@]}" "${external_crates[@]}"; do
    if [ "$listed" = "$name" ]; then
      is_classified=1
      break
    fi
  done
  if [ "$is_classified" -eq 0 ]; then
    unclassified+=("$name")
  fi
done
if [ "${#unclassified[@]}" -ne 0 ]; then
  echo "rust/ contains crates this script does not classify: ${unclassified[*]}" >&2
  echo "add each one to local_crates or external_crates in scripts/verify.sh" >&2
  exit 2
fi

if [ "${#selected[@]}" -eq 0 ]; then
  selected=("${local_crates[@]}")
  if [ "$include_all" -eq 1 ]; then
    selected+=("${external_crates[@]}")
  fi
fi

cargo_bin="${CARGO:-cargo}"
if ! command -v "$cargo_bin" >/dev/null 2>&1; then
  echo "cargo not found: set CARGO or add the pinned toolchain to PATH" >&2
  exit 2
fi

# The cores and the evaluation harness are `no_std + alloc`; a host build proves
# nothing about that, so check each one against a wasm32 target when the
# toolchain provides it.
wasm_target=wasm32-unknown-unknown
wasm_libdir=""
rustc_bin="${RUSTC:-rustc}"
if command -v "$rustc_bin" >/dev/null 2>&1; then
  sysroot="$("$rustc_bin" --print sysroot 2>/dev/null || true)"
  if [ -n "$sysroot" ] && [ -d "$sysroot/lib/rustlib/$wasm_target/lib" ]; then
    wasm_libdir="$sysroot/lib/rustlib/$wasm_target/lib"
  fi
fi

target_dir="${CARGO_TARGET_DIR:-$root/target}"
# A full filesystem does not fail cleanly: cargo and `cp` die mid-write with
# ENOSPC, and a truncated Cargo.lock or receipt is worse than no run at all.
# Refuse before the first write, as an environment error.
min_free_mb="${MEMORY_IR_MIN_FREE_MB:-512}"
# A non-numeric value would abort the arithmetic with an unbound-variable error,
# and a negative one would silently require nothing, so validate it here.
case "$min_free_mb" in
  '' | *[!0-9]*)
    echo "MEMORY_IR_MIN_FREE_MB must be a non-negative integer, got: $min_free_mb" >&2
    exit 2
    ;;
esac
probe="$target_dir"
while [ ! -d "$probe" ]; do
  parent="$(dirname "$probe")"
  if [ "$parent" = "$probe" ]; then
    break
  fi
  probe="$parent"
done
available_kb="$(df -Pk "$probe" 2>/dev/null | awk 'NR == 2 { print $4 }')"
# df output that is not a plain number cannot prove there is space, so treat it
# like an unreadable value instead of letting a string comparison pass.
case "$available_kb" in
  '' | *[!0-9]*) available_kb="" ;;
esac
if [ -z "$available_kb" ] || [ "$available_kb" -lt $((min_free_mb * 1024)) ]; then
  echo "not enough free space under $probe: ${available_kb:-unknown} KiB available, $min_free_mb MiB required" >&2
  echo "free space, point CARGO_TARGET_DIR at another filesystem, or lower MEMORY_IR_MIN_FREE_MB" >&2
  exit 2
fi
if ! mkdir -p "$target_dir"; then
  echo "cannot create target directory: $target_dir" >&2
  exit 2
fi
# Cargo resolves a relative CARGO_TARGET_DIR against each crate's own directory,
# so a relative value would scatter one target tree per crate (and drop artifacts
# inside the source tree) instead of sharing the directory this script reported.
target_dir="$(cd "$target_dir" && pwd -P)"
export CARGO_TARGET_DIR="$target_dir"

# A toolchain without rustfmt cannot answer the formatting question; report the
# skip instead of mislabelling every crate as drifted.
fmt_available=0
if "$cargo_bin" fmt --version >/dev/null 2>&1; then
  fmt_available=1
fi
# Same reasoning as rustfmt: a missing clippy component is a toolchain fact, not
# a warning in the sources.
clippy_available=0
if "$cargo_bin" clippy --version >/dev/null 2>&1; then
  clippy_available=1
fi
# rustdoc is a separate component; without it `cargo doc` fails for a reason that
# has nothing to do with the sources.
rustdoc_bin="${RUSTDOC:-rustdoc}"
docs_available=0
if command -v "$rustdoc_bin" >/dev/null 2>&1; then
  docs_available=1
fi

echo "cargo: $("$cargo_bin" --version)"
echo "target: $target_dir"
if [ -n "$wasm_libdir" ]; then
  echo "wasm: $wasm_target"
else
  echo "wasm: skipped (no rustc or $wasm_target std for this toolchain)"
fi
if [ "$fmt_available" -eq 1 ]; then
  echo "fmt: rustfmt"
else
  echo "fmt: skipped (cargo fmt is unavailable)"
fi
if [ "$clippy_available" -eq 1 ]; then
  echo "clippy: cargo-clippy"
else
  echo "clippy: skipped (cargo clippy is unavailable)"
fi
if [ "$docs_available" -eq 1 ]; then
  echo "docs: rustdoc"
else
  echo "docs: skipped (rustdoc is unavailable)"
fi

# The runner's own failure classes are exercised first: they are cheap and a
# regression there would silently weaken every later line. The self-test sets
# MEMORY_IR_SKIP_SELF_TEST when it drives a copy of this script, so the check
# cannot recurse.
if [ "${MEMORY_IR_SKIP_SELF_TEST:-0}" != 1 ]; then
  if ! "$root/scripts/test-verify.sh"; then
    echo "failed: verify.sh self-test" >&2
    exit 1
  fi
fi

evidence_status=0
# The evidence script reserves exit 2 for an environment error (no BLAKE3
# executable). That is a usage problem for the whole run, not stale evidence, so
# propagate it instead of folding it into the crate summary.
set +e
"$root/scripts/verify-evidence.sh"
evidence_code=$?
set -e
case "$evidence_code" in
  0) ;;
  2) exit 2 ;;
  *) evidence_status=1 ;;
esac

interchange_status=0
# The same rule for the derivation-interchange examples: exit 2 means jq is
# missing, which is an environment error rather than a defective example.
set +e
"$root/scripts/check-derivation-interchange.sh"
interchange_code=$?
set -e
case "$interchange_code" in
  0) ;;
  2) exit 2 ;;
  *) interchange_status=1 ;;
esac

echo
failed=()
# A patched case-service build rewrites Cargo.lock; if the run is interrupted
# between patching and the explicit restore below, the caller's pins would be
# lost. Keep the pending backup global so an exit trap can restore it.
pending_crate=""
pending_lock=""
restore_pending_lock() {
  if [ -z "$pending_lock" ] || [ -z "$pending_crate" ]; then
    return 0
  fi
  local status=0
  if cp "$pending_lock" "$root/rust/$pending_crate/Cargo.lock" &&
    cmp -s "$pending_lock" "$root/rust/$pending_crate/Cargo.lock"; then
    rm -f "$pending_lock"
  else
    echo "-- $pending_crate: FAILED (Cargo.lock not restored; backup kept at $pending_lock)" >&2
    status=1
  fi
  pending_crate=""
  pending_lock=""
  return "$status"
}
# The restore ignores INT and TERM, and its `cp` inherits that: a second signal
# that killed the copy partway would leave the caller's Cargo.lock truncated.
trap 'trap "" INT TERM; restore_pending_lock' EXIT
# A signal ends the run, and the exit trap restores the lock. Carrying on would
# start the crate's next cargo step (its doctests), which patches the lock again
# after the backup has already been restored and dropped.
trap 'exit 130' INT
trap 'exit 143' TERM
for crate in "${selected[@]}"; do
  echo "== $crate"
  # A listed crate whose directory is gone would otherwise die inside awk and
  # abort the whole run with exit 2, hiding the other crates.
  if [ ! -f "$root/rust/$crate/Cargo.toml" ]; then
    echo "-- $crate: FAILED (rust/$crate/Cargo.toml is missing)" >&2
    failed+=("$crate")
    continue
  fi
  crate_dir="$root/rust/$crate"
  crate_env=()
  test_filter=()
  skipped_count=0
  cohort_run=0
  cohort_count=0
  if [ "$crate" = "memory-ir-shell" ] && [ -n "${MEMORY_IR_UPSTREAM_DIR:-}" ]; then
    if [ ! -f "$shell_skip_file" ]; then
      echo "-- $crate: FAILED (scripts/shell-host-bound-tests.txt is missing)" >&2
      failed+=("$crate")
      continue
    fi
    if [ "${MEMORY_IR_SHELL_COHORT:-0}" = 1 ]; then
      cohort_run=1
      if [ ! -f "$shell_cohort_file" ]; then
        echo "-- $crate: FAILED (scripts/shell-cohort-tests.txt is missing)" >&2
        failed+=("$crate")
        continue
      fi
      # A cohort name the host-bound list lacks is stale or misspelt, and the
      # host-bound test it stood for would stay skipped without notice.
      stray=""
      while IFS= read -r name || [ -n "$name" ]; do
        case "$name" in
          '' | '#'*) continue ;;
        esac
        if ! lists_name "$shell_skip_file" "$name"; then
          stray="$name"
          break
        fi
      done <"$shell_cohort_file"
      if [ -n "$stray" ]; then
        echo "-- $crate: FAILED (scripts/shell-cohort-tests.txt names $stray, which scripts/shell-host-bound-tests.txt does not list)" >&2
        failed+=("$crate")
        continue
      fi
    fi
    if ! native_bin="$(shell_native_bin)"; then
      echo "-- $crate: FAILED (no timeout executable; set NS_NATIVE_TEST_BIN)" >&2
      failed+=("$crate")
      continue
    fi
    if ! reason="$(prepare_shell_tree "$MEMORY_IR_UPSTREAM_DIR" "$cohort_run")"; then
      echo "-- $crate: FAILED ($reason)" >&2
      failed+=("$crate")
      continue
    fi
    crate_dir="$shell_tree/rust/$crate"
    crate_env=(RUSTC_BOOTSTRAP=verified_logic "NS_NATIVE_TEST_BIN=$native_bin")
    # --exact makes each --skip match one full test path, not a substring.
    test_filter=(-- --exact)
    while IFS= read -r name || [ -n "$name" ]; do
      case "$name" in
        '' | '#'*) continue ;;
      esac
      # With the cohort committed, the tests its list names run instead.
      if [ "$cohort_run" -eq 1 ] && lists_name "$shell_cohort_file" "$name"; then
        cohort_count=$((cohort_count + 1))
        continue
      fi
      test_filter+=(--skip "$name")
      skipped_count=$((skipped_count + 1))
    done <"$shell_skip_file"
    echo "-- $crate: verifying in $shell_tree with upstream files from $MEMORY_IR_UPSTREAM_DIR"
  fi
  missing="$(missing_path_dependency "$crate_dir")"
  if [ -n "$missing" ]; then
    echo "-- $crate: FAILED (path dependency $missing is not in this checkout)" >&2
    failed+=("$crate")
    continue
  fi
  # Formatting is mechanical and cheap; a drifted crate fails before its tests
  # so the report names the defect instead of hiding it behind a later step.
  if [ "$fmt_available" -eq 0 ]; then
    echo "-- $crate: fmt skipped (no rustfmt)"
  elif (cd "$crate_dir" && "$cargo_bin" fmt --check >/dev/null 2>&1); then
    echo "-- $crate: fmt ok"
  else
    echo "-- $crate: FAILED (rustfmt drift; run cargo fmt in rust/$crate)" >&2
    failed+=("$crate")
    continue
  fi
  # The case service pins a registry version that only the reviewed vendor
  # closure provides. A path patch resolves it without touching the manifest,
  # but it rewrites Cargo.lock, so restore the caller's lockfile afterwards.
  config=()
  lock_backup=""
  locked=--locked
  if [ "$crate" = "memory-ir-case-service" ] &&
    [ -n "${MEMORY_IR_VENDOR_DIR:-}" ] &&
    [ -f "$MEMORY_IR_VENDOR_DIR/blake3-1.8.2/Cargo.toml" ]; then
    config=(--config "patch.crates-io.blake3.path=\"$MEMORY_IR_VENDOR_DIR/blake3-1.8.2\"")
    if ! lock_backup="$(mktemp)"; then
      echo "-- $crate: FAILED (cannot create a Cargo.lock backup)" >&2
      failed+=("$crate")
      continue
    fi
    cp "$root/rust/$crate/Cargo.lock" "$lock_backup"
    # An empty backup would be installed over the caller's lockfile below, so
    # refuse to run the patched build rather than risk losing the pins.
    if [ ! -s "$lock_backup" ]; then
      echo "-- $crate: FAILED (cannot back up Cargo.lock)" >&2
      failed+=("$crate")
      rm -f "$lock_backup"
      continue
    fi
    pending_crate="$crate"
    pending_lock="$lock_backup"
    locked=""
  fi
  if (cd "$crate_dir" && env "${crate_env[@]}" "$cargo_bin" test --offline $locked --workspace --all-targets --all-features "${config[@]}" "${test_filter[@]}"); then
    if [ "$cohort_run" -eq 1 ]; then
      echo "-- $crate: ok ($skipped_count host-bound tests skipped, $cohort_count cohort tests run; see scripts/shell-host-bound-tests.txt)"
    elif [ "$skipped_count" -ne 0 ]; then
      echo "-- $crate: ok ($skipped_count host-bound tests skipped; see scripts/shell-host-bound-tests.txt)"
    else
      echo "-- $crate: ok"
    fi
    # Neither the test step (--all-targets) nor `cargo doc` runs doctests, and a
    # `compile_fail` doctest is the only check that a private field or an affine
    # type stays that way. Same environment and vendored patch as the tests.
    if ! has_library_target "$crate_dir"; then
      echo "-- $crate: doctests skipped (no library target)"
    elif (cd "$crate_dir" && env "${crate_env[@]}" "$cargo_bin" test --offline $locked --workspace --doc --all-features "${config[@]}"); then
      echo "-- $crate: doctests ok"
    else
      echo "-- $crate: FAILED (doctests)" >&2
      failed+=("$crate")
    fi
    if [ -n "$wasm_libdir" ] && is_local_crate "$crate"; then
      if (cd "$crate_dir" && "$cargo_bin" check --offline --locked --target "$wasm_target" --lib); then
        echo "-- $crate: wasm32 ok"
      else
        echo "-- $crate: FAILED (wasm32 no_std check)" >&2
        failed+=("$crate")
      fi
    fi
    # Missing docs are a compile error; a broken intra-doc link is not, so ask
    # rustdoc for its warnings too.
    if [ "$docs_available" -eq 0 ]; then
      echo "-- $crate: docs skipped (no rustdoc)"
    elif (cd "$crate_dir" && env "${crate_env[@]}" RUSTDOCFLAGS="-D warnings" "$cargo_bin" doc --offline $locked --no-deps "${config[@]}" >/dev/null); then
      echo "-- $crate: docs ok"
    else
      echo "-- $crate: FAILED (rustdoc warnings)" >&2
      failed+=("$crate")
    fi
    # Lints are a review-time convention here, so the runner denies warnings
    # rather than leaving them to whoever remembers to run clippy.
    if [ "$clippy_available" -eq 0 ]; then
      echo "-- $crate: clippy skipped (no clippy)"
    elif (cd "$crate_dir" && env "${crate_env[@]}" "$cargo_bin" clippy --offline $locked --workspace --all-targets --all-features "${config[@]}" -- -D warnings >/dev/null); then
      echo "-- $crate: clippy ok"
    else
      echo "-- $crate: FAILED (clippy warnings; run cargo clippy in rust/$crate)" >&2
      failed+=("$crate")
    fi
  else
    echo "-- $crate: FAILED" >&2
    failed+=("$crate")
  fi
  if [ -n "$lock_backup" ]; then
    # The trap would restore it too; doing it here keeps the failure report
    # ordinary and clears the pending pair for the next crate.
    restore_pending_lock ||
      failed+=("$crate")
  fi
done

echo
if [ "${#failed[@]}" -ne 0 ] || [ "$evidence_status" -ne 0 ] || [ "$interchange_status" -ne 0 ]; then
  if [ "${#failed[@]}" -ne 0 ]; then
    echo "failed: ${failed[*]}" >&2
  fi
  if [ "$evidence_status" -ne 0 ]; then
    echo "failed: bound source evidence" >&2
  fi
  if [ "$interchange_status" -ne 0 ]; then
    echo "failed: derivation-interchange examples" >&2
  fi
  exit 1
fi
echo "verified: ${selected[*]}"
