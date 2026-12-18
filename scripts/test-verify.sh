#!/usr/bin/env bash
# Exercise the verification runner's own failure classes in a throwaway copy of
# the scripts and a minimal crate tree: argument handling, environment errors, an
# unclassified or missing crate directory, the toolchain-skip lines, a doctest
# that fails while the tests pass, a crate without a library target, the
# evidence inventory, the shell gate's scratch tree in its default and cohort
# modes, and a caller's git environment that no cargo step may see.
#
# Usage: scripts/test-verify.sh
#
# Exit status: 0 all self-checks passed, 1 a check failed.

set -euo pipefail

# The self-test reads its scratch repositories with git, so no git variable of
# the caller's may redirect it to another repository or configuration. The
# cases that check the runner's own clearing pass their git variables
# explicitly.
for git_variable in ${!GIT_@}; do
  unset "$git_variable"
done

root="$(cd "$(dirname "$0")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

mkdir -p "$work/scripts" "$work/rust/memory-ir-core/src"
cp "$root/scripts/verify.sh" "$root/scripts/verify-evidence.sh" \
  "$root/scripts/check-derivation-interchange.sh" "$work/scripts/"
# The derivation-interchange examples are part of the runner's tree, so the copy
# gets the real ones and mutates them for the failure cases below.
mkdir -p "$work/docs/derivation-interchange"
cp -R "$root/docs/derivation-interchange/examples" "$work/docs/derivation-interchange/"
# A two-entry skip list, with the comment and blank lines the runner must ignore.
printf '# host-bound\n\nfirst::host_bound\nsecond::host_bound\n' \
  >"$work/scripts/shell-host-bound-tests.txt"
printf '[package]\nname = "memory-ir-core"\nversion = "0.1.0"\nedition = "2021"\n\n[lib]\npath = "src/lib.rs"\n' \
  >"$work/rust/memory-ir-core/Cargo.toml"
: >"$work/rust/memory-ir-core/src/lib.rs"
# A dep-free crate still needs a committed lock for the runner's --locked build.
"${CARGO:-cargo}" generate-lockfile --offline \
  --manifest-path "$work/rust/memory-ir-core/Cargo.toml" >/dev/null 2>&1 || true

assert_status() {
  local expected="$1" description="$2"
  shift 2
  local status=0
  "$@" >"$work/out.log" 2>&1 || status=$?
  if [ "$status" -ne "$expected" ]; then
    printf 'FAIL %s: expected exit %s, got %s\n' "$description" "$expected" "$status" >&2
    sed 's/^/    /' "$work/out.log" >&2
    return 1
  fi
  printf 'ok %s\n' "$description"
}

assert_log() {
  local needle="$1" description="$2"
  if ! grep -qF -- "$needle" "$work/out.log"; then
    printf 'FAIL %s: output lacks %s\n' "$description" "$needle" >&2
    sed 's/^/    /' "$work/out.log" >&2
    return 1
  fi
}

assert_log_line() {
  local line="$1" description="$2"
  if ! grep -qxF -- "$line" "$work/out.log"; then
    printf 'FAIL %s: output lacks the line %s\n' "$description" "$line" >&2
    sed 's/^/    /' "$work/out.log" >&2
    return 1
  fi
}

runner="$work/scripts/verify.sh"
export B3SUM="${B3SUM:-b3sum}"
# The copied runner must not launch this self-test again.
export MEMORY_IR_SKIP_SELF_TEST=1
# The default-mode checks below must not inherit a caller's cohort opt-in.
unset MEMORY_IR_SHELL_COHORT

assert_status 0 "--list" "$runner" --list
assert_log "memory-ir-contracts-core" "--list prints the maintained crate names"

assert_status 2 "unknown crate" "$runner" not-a-crate
assert_log "unknown crate: not-a-crate" "unknown crate names the argument"

assert_status 2 "non-numeric free-space threshold" \
  env MEMORY_IR_MIN_FREE_MB=abc "$runner" memory-ir-core
assert_log "MEMORY_IR_MIN_FREE_MB must be a non-negative integer" \
  "threshold failure explains itself"

# An unsatisfiable threshold refuses before anything is built.
assert_status 2 "unsatisfiable free-space threshold" \
  env MEMORY_IR_MIN_FREE_MB=100000000 "$runner" memory-ir-core
assert_log "not enough free space" "free-space failure explains itself"

# `--list` answers from the script alone, so it must not need cargo.
assert_status 0 "--list without cargo" \
  env CARGO=/nonexistent/cargo "$runner" --list

# A crate directory the script does not classify is an environment error: nobody
# else verifies it, so the runner refuses to report success.
mkdir -p "$work/rust/unlisted"
printf '[package]\nname = "unlisted"\nversion = "0.1.0"\nedition = "2021"\n' \
  >"$work/rust/unlisted/Cargo.toml"
assert_status 2 "unclassified crate directory" "$runner" memory-ir-core
assert_log "crates this script does not classify: unlisted" \
  "unclassified crate is named"
rm -rf "$work/rust/unlisted"

# The evidence check verifies a real receipt and reports the records it covers.
cp -R "$root/rust/memory-ir-planner-core" "$work/rust/"
receipt_records="$(grep -c '"normalized_body_hash"' \
  "$work/rust/memory-ir-planner-core/octet-function-addresses.json")"
assert_status 0 "evidence receipts verify" "$work/scripts/verify-evidence.sh"
assert_log "covering $receipt_records records" \
  "evidence reports the record count"

# Evidence must fail closed when the bound bytes changed, the recorded path escapes
# its crate, or the bound file is gone.
receipt="$work/rust/memory-ir-planner-core/octet-function-addresses.json"
cp "$receipt" "$work/receipt.orig"
bound="$(grep -m1 -o '"path": "[^"]*"' "$receipt" | sed 's/^"path": "//; s/"$//')"
printf 'x' >>"$work/rust/memory-ir-planner-core/$bound"
assert_status 1 "tampered bound source" "$work/scripts/verify-evidence.sh"
assert_log "recorded " "tampered source names the mismatch"
cp "$root/rust/memory-ir-planner-core/$bound" "$work/rust/memory-ir-planner-core/$bound"
cp "$work/receipt.orig" "$receipt"
perl -0pi -e 's{"path": "[^"]*"}{"path": "../outside.rs"}' "$receipt"
assert_status 1 "escaped receipt path" "$work/scripts/verify-evidence.sh"
assert_log "receipt binds a path outside the crate" "escaped path is refused"
cp "$work/receipt.orig" "$receipt"
perl -0pi -e 's{"path": "[^"]*"}{"path": "src/missing.rs"}' "$receipt"
assert_status 1 "missing bound file" "$work/scripts/verify-evidence.sh"
assert_log "receipt binds missing file" "missing bind is refused"
cp "$work/receipt.orig" "$receipt"

# The derivation-interchange examples must conform, and the check must fail
# closed on a violation, on an empty example set, and on a missing jq.
assert_status 0 "interchange examples conform" "$work/scripts/check-derivation-interchange.sh"
assert_log "examples conform to derivation-interchange/1" \
  "interchange reports the example count"
example="$(ls "$work/docs/derivation-interchange/examples"/*.json | head -n 1)"
cp "$example" "$work/example.orig"
perl -0pi -e 's{"boundary": "[^"]*"}{"boundary": ""}' "$example"
assert_status 1 "an example without a boundary" "$work/scripts/check-derivation-interchange.sh"
assert_log "FAIL $(basename "$example"): boundary" "the violated rule is named"
cp "$work/example.orig" "$example"
mv "$work/docs/derivation-interchange/examples" "$work/examples.held"
mkdir -p "$work/docs/derivation-interchange/examples"
assert_status 1 "no interchange examples" "$work/scripts/check-derivation-interchange.sh"
assert_log "no examples found" "an empty example set is refused"
rm -rf "$work/docs/derivation-interchange/examples"
mv "$work/examples.held" "$work/docs/derivation-interchange/examples"
assert_status 2 "interchange without jq" \
  env JQ="$work/no-such-jq" "$work/scripts/check-derivation-interchange.sh"

# A `compile_fail` doctest is the only check that a private field or an affine
# type stays that way, and neither the test step nor `cargo doc` runs doctests.
# One that compiles must fail the crate even though its tests pass; the evidence
# receipt copied above still verifies, so the doctest is the only failure.
cat >"$work/rust/memory-ir-core/src/lib.rs" <<'RUST'
/// ```compile_fail
/// let _compiles = 1;
/// ```
pub fn guarded() {}
RUST
assert_status 1 "a compile_fail doctest that compiles" \
  env -u CARGO_TARGET_DIR -u TMPDIR -u MEMORY_IR_VENDOR_DIR "$runner" memory-ir-core
assert_log "-- memory-ir-core: ok" "the tests themselves pass"
assert_log "-- memory-ir-core: FAILED (doctests)" "the doctest failure is named"
: >"$work/rust/memory-ir-core/src/lib.rs"

# A listed crate with no directory must be a named per-crate failure, not an awk
# abort with the environment status.
rm -rf "$work/rust/memory-ir-planner-core"
assert_status 1 "missing crate directory" "$runner" memory-ir-planner-core
assert_log "FAILED (rust/memory-ir-planner-core/Cargo.toml is missing)" \
  "missing crate is named"

# A toolchain missing a component reports a skip, not a source defect. The stub
# delegates every other subcommand to the real cargo.
cat >"$work/cargo-stub" <<'STUB'
#!/usr/bin/env bash
case "${1:-}" in
  fmt | clippy)
    echo "error: no such command: $1" >&2
    exit 101
    ;;
esac
exec "$REAL_CARGO" "$@"
STUB
chmod +x "$work/cargo-stub"
env -u CARGO_TARGET_DIR -u TMPDIR -u MEMORY_IR_VENDOR_DIR \
  REAL_CARGO="${CARGO:-cargo}" CARGO="$work/cargo-stub" "$runner" memory-ir-core \
  >"$work/out.log" 2>&1 || true
for skip in "fmt skipped (no rustfmt)" "clippy skipped (no clippy)"; do
  if ! grep -qF -- "-- memory-ir-core: $skip" "$work/out.log"; then
    printf 'FAIL toolchain skip: output lacks %s\n' "$skip" >&2
    sed 's/^/    /' "$work/out.log" >&2
    exit 1
  fi
done
printf 'ok toolchain skips are reported\n'

# With no receipt at all the evidence check must fail rather than pass vacuously.
assert_status 1 "empty evidence inventory" "$work/scripts/verify-evidence.sh"
assert_log "no receipts found" "empty evidence explains itself"

# A vendored case-service run patches Cargo.lock in place. Interrupting that run
# must restore the caller's pins from the exit trap rather than leaving the
# checksum-less lock behind.
mkdir -p "$work/rust/memory-ir-case-service/src" "$work/vendor/blake3-1.8.2"
printf '[package]\nname = "memory-ir-case-service"\nversion = "0.1.0"\nedition = "2021"\n\n[lib]\npath = "src/lib.rs"\n' \
  >"$work/rust/memory-ir-case-service/Cargo.toml"
: >"$work/rust/memory-ir-case-service/src/lib.rs"
printf '[[package]]\nname = "blake3"\nversion = "1.8.2"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\n' \
  >"$work/rust/memory-ir-case-service/Cargo.lock"
printf '[package]\nname = "blake3"\nversion = "1.8.2"\n' \
  >"$work/vendor/blake3-1.8.2/Cargo.toml"
cat >"$work/cargo-patch-stub" <<'STUB'
#!/usr/bin/env bash
case " $* " in
  *" test "*)
    printf 'patched\n' >"$PWD/Cargo.lock"
    sleep 30
    ;;
esac
exit 0
STUB
chmod +x "$work/cargo-patch-stub"
env -u CARGO_TARGET_DIR -u TMPDIR \
  CARGO="$work/cargo-patch-stub" MEMORY_IR_VENDOR_DIR="$work/vendor" \
  "$runner" memory-ir-case-service >"$work/interrupt.log" 2>&1 &
interrupted=$!
for _ in $(seq 1 100); do
  if [ "$(cat "$work/rust/memory-ir-case-service/Cargo.lock")" = patched ]; then
    break
  fi
  sleep 0.1
done
kill -TERM "$interrupted" 2>/dev/null || true
wait "$interrupted" 2>/dev/null || true
if [ "$(cat "$work/rust/memory-ir-case-service/Cargo.lock")" = patched ]; then
  printf 'FAIL interrupted run left the patched Cargo.lock behind\n' >&2
  sed 's/^/    /' "$work/interrupt.log" >&2
  exit 1
fi
grep -q '^source = "registry+https://github.com/rust-lang/crates.io-index"' \
  "$work/rust/memory-ir-case-service/Cargo.lock" ||
  { printf 'FAIL interrupted run did not restore the pins\n' >&2; exit 1; }
printf 'ok interrupted case-service run restores Cargo.lock\n'

# A second signal while the exit trap restores the lock must not kill the copy
# and leave the lock truncated: the restore ignores INT and TERM, and its cp
# inherits that. The cp shim truncates the lock and pauses before copying, and
# the runner leads its own process group, so the second TERM reaches the copy.
cat >"$work/cargo-quick-patch-stub" <<'STUB'
#!/usr/bin/env bash
case " $* " in
  *" test "*)
    printf 'patched\n' >"$PWD/Cargo.lock"
    sleep 3
    ;;
esac
exit 0
STUB
chmod +x "$work/cargo-quick-patch-stub"
mkdir -p "$work/slow-cp"
cat >"$work/slow-cp/cp" <<'STUB'
#!/usr/bin/env bash
destination="${*: -1}"
case "$destination" in
  */memory-ir-case-service/Cargo.lock)
    : >"$destination"
    : >"$SLOW_CP_MARK"
    sleep 1
    ;;
esac
exec "$REAL_CP" "$@"
STUB
chmod +x "$work/slow-cp/cp"
env -u CARGO_TARGET_DIR -u TMPDIR PATH="$work/slow-cp:$PATH" REAL_CP="$(type -P cp)" \
  SLOW_CP_MARK="$work/restoring" CARGO="$work/cargo-quick-patch-stub" \
  MEMORY_IR_VENDOR_DIR="$work/vendor" \
  setsid "$runner" memory-ir-case-service >"$work/interrupt.log" 2>&1 &
interrupted=$!
for _ in $(seq 1 100); do
  if [ "$(cat "$work/rust/memory-ir-case-service/Cargo.lock")" = patched ]; then
    break
  fi
  sleep 0.1
done
kill -TERM "$interrupted" 2>/dev/null || true
for _ in $(seq 1 100); do
  if [ -e "$work/restoring" ]; then
    break
  fi
  sleep 0.1
done
if [ ! -e "$work/restoring" ] || ! kill -TERM -- "-$interrupted" 2>/dev/null; then
  printf 'FAIL the second signal did not reach the restore\n' >&2
  sed 's/^/    /' "$work/interrupt.log" >&2
  exit 1
fi
wait "$interrupted" 2>/dev/null || true
grep -q '^source = "registry+https://github.com/rust-lang/crates.io-index"' \
  "$work/rust/memory-ir-case-service/Cargo.lock" ||
  { printf 'FAIL a second signal during the restore lost the pins\n' >&2;
    sed 's/^/    /' "$work/interrupt.log" >&2; exit 1; }
printf 'ok a second signal during the restore keeps Cargo.lock\n'

# The shell depends on a sibling workspace this checkout lacks. Without an upstream
# checkout it is a named failure; with an incomplete one the missing path is named.
mkdir -p "$work/rust/memory-ir-shell/src"
printf '[package]\nname = "memory-ir-shell"\nversion = "0.1.0"\nedition = "2021"\n\n[dependencies]\nskill = { path = "../concatenative-skill-core" }\n' \
  >"$work/rust/memory-ir-shell/Cargo.toml"
: >"$work/rust/memory-ir-shell/src/lib.rs"
assert_status 1 "shell without an upstream checkout" \
  env -u MEMORY_IR_UPSTREAM_DIR "$runner" memory-ir-shell
assert_log "FAILED (path dependency ../concatenative-skill-core is not in this checkout)" \
  "missing sibling workspace is named"
upstream="$work/upstream"
mkdir -p "$upstream/rust/concatenative-skill-core/src" "$upstream/config/generated" \
  "$upstream/research/current/memory_compiler_successors" \
  "$upstream/research/current/memory_ir_typed_core/fixtures" "$upstream/environment/ouro"
printf '[package]\nname = "skill"\nversion = "0.1.0"\nedition = "2021"\n' \
  >"$upstream/rust/concatenative-skill-core/Cargo.toml"
: >"$upstream/rust/concatenative-skill-core/src/lib.rs"
for file in config/generated/memory-policy.json config/generated/memory-policy.manifest.json \
  research/current/memory_compiler_successors/PREREGISTRATION.md \
  research/current/memory_ir_typed_core/fixtures/invalidation_v2.json \
  environment/ouro/compatibility.py environment/ouro/requirements.lock; do
  printf 'upstream\n' >"$upstream/$file"
done
assert_status 1 "incomplete upstream checkout" \
  env MEMORY_IR_UPSTREAM_DIR="$upstream" "$runner" memory-ir-shell
assert_log "FAILED (MEMORY_IR_UPSTREAM_DIR lacks research/current/looped_model_adapter)" \
  "missing upstream path is named"

# A complete upstream checkout is copied into a scratch tree, and every cargo step
# for the shell runs there with its build environment; the checkout gains nothing.
mkdir -p "$upstream/research/current/looped_model_adapter"
printf 'report\n' >"$upstream/research/current/looped_model_adapter/CAMPAIGN_REPORT.json"
# The upstream checkout also holds the frozen cohort, and the scripts a cohort
# list naming one host-bound test; without MEMORY_IR_SHELL_COHORT=1 the gate must
# use neither.
cohort=research/current/epoch_bound_summary_zoom_prospective_d
mkdir -p "$upstream/$cohort"
printf '{"cohort": "frozen"}\n' >"$upstream/$cohort/COHORT.json"
printf '# cohort\n\nfirst::host_bound\n' >"$work/scripts/shell-cohort-tests.txt"
# Backdate a source file: the scratch copy must still be stamped with the run's
# time, or cargo could prefer newer artifacts built from other content.
touch -d '2001-01-01 00:00:00' "$work/rust/memory-ir-shell/src/lib.rs"
copied_after="$(date +%s)"
mkdir -p "$work/stub-bin"
printf '#!/bin/sh\nexit 0\n' >"$work/stub-bin/timeout"
chmod +x "$work/stub-bin/timeout"
cat >"$work/cargo-shell-stub" <<'STUB'
#!/usr/bin/env bash
printf '%s|%s|%s|%s\n' "$PWD" "${RUSTC_BOOTSTRAP:-}" "${NS_NATIVE_TEST_BIN:-}" "$*" >>"$SHELL_STUB_LOG"
exit 0
STUB
chmod +x "$work/cargo-shell-stub"
env -u CARGO_TARGET_DIR -u TMPDIR SHELL_STUB_LOG="$work/shell-stub.log" \
  CARGO="$work/cargo-shell-stub" MEMORY_IR_UPSTREAM_DIR="$upstream" \
  NS_NATIVE_TEST_BIN="$work/stub-bin" "$runner" memory-ir-shell >"$work/out.log" 2>&1 || true
assert_log_line "-- memory-ir-shell: ok (2 host-bound tests skipped; see scripts/shell-host-bound-tests.txt)" \
  "shell passes in the scratch tree with the default line"
tree="$work/target/memory-ir-shell-upstream"
expected="$tree/rust/memory-ir-shell|verified_logic|$work/stub-bin|test --offline --locked --workspace --all-targets --all-features -- --exact --skip first::host_bound --skip second::host_bound"
if ! grep -qxF -- "$expected" "$work/shell-stub.log"; then
  printf 'FAIL shell tests did not run in the scratch tree with the exact skips\n' >&2
  sed 's/^/    /' "$work/shell-stub.log" >&2
  exit 1
fi
assert_log "-- memory-ir-shell: doctests ok" "shell doctests pass in the scratch tree"
if ! grep -qxF -- "$tree/rust/memory-ir-shell|verified_logic|$work/stub-bin|test --offline --locked --workspace --doc --all-features" \
  "$work/shell-stub.log"; then
  printf 'FAIL shell doctests did not run in the scratch tree with the shell environment\n' >&2
  sed 's/^/    /' "$work/shell-stub.log" >&2
  exit 1
fi
if ! grep -q "^$tree/rust/memory-ir-shell|verified_logic|$work/stub-bin|clippy " "$work/shell-stub.log"; then
  printf 'FAIL shell clippy did not run with the shell environment\n' >&2
  sed 's/^/    /' "$work/shell-stub.log" >&2
  exit 1
fi
for file in rust/concatenative-skill-core/Cargo.toml \
  research/current/looped_model_adapter/CAMPAIGN_REPORT.json environment/ouro/requirements.lock; do
  if [ ! -f "$tree/$file" ]; then
    printf 'FAIL scratch tree lacks %s\n' "$file" >&2
    exit 1
  fi
done
if [ -e "$work/rust/concatenative-skill-core" ] || [ -e "$work/environment" ]; then
  printf 'FAIL the shell gate wrote upstream files into the checkout\n' >&2
  exit 1
fi
if [ "$(stat -c %Y "$tree/rust/memory-ir-shell/src/lib.rs")" -lt "$copied_after" ]; then
  printf 'FAIL the scratch tree kept a source file'"'"'s old mtime\n' >&2
  exit 1
fi
if [ -e "$tree/.git" ] || [ -e "$tree/$cohort" ]; then
  printf 'FAIL the default shell gate copied or committed the cohort\n' >&2
  exit 1
fi
printf 'ok shell runs in a scratch tree with upstream files\n'

# Cohort mode refuses a cohort list that names a test the host-bound list lacks:
# the name is stale or misspelt, so the host-bound test it stood for would stay
# skipped. No cargo step runs in the scratch tree.
printf 'first::host_bound\nthird::not_host_bound\n' >"$work/scripts/shell-cohort-tests.txt"
: >"$work/cohort-stub.log"
env -u CARGO_TARGET_DIR -u TMPDIR SHELL_STUB_LOG="$work/cohort-stub.log" \
  CARGO="$work/cargo-shell-stub" MEMORY_IR_UPSTREAM_DIR="$upstream" MEMORY_IR_SHELL_COHORT=1 \
  NS_NATIVE_TEST_BIN="$work/stub-bin" "$runner" memory-ir-shell >"$work/out.log" 2>&1 || true
assert_log "-- memory-ir-shell: FAILED (scripts/shell-cohort-tests.txt names third::not_host_bound, which scripts/shell-host-bound-tests.txt does not list)" \
  "a stray cohort name is named"
if grep -qF -- "$tree/rust/memory-ir-shell|" "$work/cohort-stub.log"; then
  printf 'FAIL a cargo step ran despite the stray cohort name\n' >&2
  sed 's/^/    /' "$work/cohort-stub.log" >&2
  exit 1
fi
printf 'ok a stray cohort name is refused before anything runs\n'

# Cohort mode names a missing upstream cohort rather than running without it.
printf '# cohort\n\nfirst::host_bound\n' >"$work/scripts/shell-cohort-tests.txt"
mv "$upstream/$cohort" "$work/cohort-aside"
env -u CARGO_TARGET_DIR -u TMPDIR SHELL_STUB_LOG="$work/cohort-stub.log" \
  CARGO="$work/cargo-shell-stub" MEMORY_IR_UPSTREAM_DIR="$upstream" MEMORY_IR_SHELL_COHORT=1 \
  NS_NATIVE_TEST_BIN="$work/stub-bin" "$runner" memory-ir-shell >"$work/out.log" 2>&1 || true
assert_log "-- memory-ir-shell: FAILED (MEMORY_IR_UPSTREAM_DIR lacks $cohort)" \
  "a missing upstream cohort is named"
mv "$work/cohort-aside" "$upstream/$cohort"
printf 'ok cohort mode names a missing upstream cohort\n'

# Cohort mode commits the cohort at the scratch tree's root and runs the
# host-bound tests the cohort list names, skipping only the others. The commit
# must not depend on the caller: a global configuration that signs, runs failing
# hooks and ignores the cohort's files, an ignore rule for them in the caller's
# XDG configuration directory, a caller identity and date, and an inherited
# repository change nothing. The stub cohort, committed with the runner's fixed
# identity and dates, is always the one object pinned below, and a clean rerun
# over the existing tree commits it again.
mkdir -p "$work/hostile-hooks" "$work/hostile-xdg/git"
for hook in pre-commit prepare-commit-msg; do
  printf '#!/bin/sh\nexit 1\n' >"$work/hostile-hooks/$hook"
  chmod +x "$work/hostile-hooks/$hook"
done
printf '*.json\n' >"$work/hostile-ignore"
printf '*.json\n' >"$work/hostile-xdg/git/ignore"
printf '[commit]\n\tgpgSign = true\n[core]\n\thooksPath = %s\n\texcludesFile = %s\n' \
  "$work/hostile-hooks" "$work/hostile-ignore" >"$work/hostile.gitconfig"
: >"$work/cohort-stub.log"
env -u CARGO_TARGET_DIR -u TMPDIR SHELL_STUB_LOG="$work/cohort-stub.log" \
  GIT_CONFIG_GLOBAL="$work/hostile.gitconfig" GIT_DIR="$work/elsewhere.git" \
  XDG_CONFIG_HOME="$work/hostile-xdg" \
  GIT_AUTHOR_NAME=caller GIT_AUTHOR_EMAIL=caller@invalid GIT_AUTHOR_DATE='2001-01-01T00:00:00+0000' \
  GIT_COMMITTER_NAME=caller GIT_COMMITTER_EMAIL=caller@invalid \
  GIT_COMMITTER_DATE='2001-01-01T00:00:00+0000' \
  CARGO="$work/cargo-shell-stub" MEMORY_IR_UPSTREAM_DIR="$upstream" MEMORY_IR_SHELL_COHORT=1 \
  NS_NATIVE_TEST_BIN="$work/stub-bin" "$runner" memory-ir-shell >"$work/out.log" 2>&1 || true
cohort_line="-- memory-ir-shell: ok (1 host-bound tests skipped, 1 cohort tests run; see scripts/shell-host-bound-tests.txt)"
assert_log_line "$cohort_line" "cohort mode counts the skipped and the cohort tests"
if ! grep -qxF -- "$tree/rust/memory-ir-shell|verified_logic|$work/stub-bin|test --offline --locked --workspace --all-targets --all-features -- --exact --skip second::host_bound" \
  "$work/cohort-stub.log"; then
  printf 'FAIL cohort mode did not skip exactly the tests outside the cohort list\n' >&2
  sed 's/^/    /' "$work/cohort-stub.log" >&2
  exit 1
fi
if ! git -C "$tree" cat-file blob "HEAD:$cohort/COHORT.json" | cmp -s - "$upstream/$cohort/COHORT.json"; then
  printf 'FAIL the scratch tree'"'"'s HEAD does not hold the upstream cohort\n' >&2
  sed 's/^/    /' "$work/out.log" >&2
  exit 1
fi
cohort_commit=fc70c2404b91573303fbe3ebbc121a6437c3476d
if [ "$(git -C "$tree" rev-parse HEAD)" != "$cohort_commit" ]; then
  printf 'FAIL the cohort commit depends on the caller or the time: %s\n' \
    "$(git -C "$tree" rev-parse HEAD)" >&2
  exit 1
fi
env -u CARGO_TARGET_DIR -u TMPDIR SHELL_STUB_LOG="$work/cohort-stub.log" \
  CARGO="$work/cargo-shell-stub" MEMORY_IR_UPSTREAM_DIR="$upstream" MEMORY_IR_SHELL_COHORT=1 \
  NS_NATIVE_TEST_BIN="$work/stub-bin" "$runner" memory-ir-shell >"$work/out.log" 2>&1 || true
assert_log_line "$cohort_line" "a cohort rerun over the existing tree passes"
if [ "$(git -C "$tree" rev-parse HEAD)" != "$cohort_commit" ]; then
  printf 'FAIL a cohort rerun committed a different object\n' >&2
  exit 1
fi
printf 'ok cohort mode runs the cohort tests from one fixed commit\n'

# No cargo step may see the caller's git repository or configuration: a shell
# test that inherited GIT_DIR committed onto the caller's repository. The stub
# records, for every step of a core and of the shell in cohort mode, which of
# the variables the runner clears it still sees.
cat >"$work/cargo-git-env-stub" <<'STUB'
#!/usr/bin/env bash
seen=""
for name in ${!GIT_@}; do
  case "$name" in
    GIT_DIR | GIT_WORK_TREE | GIT_INDEX_FILE | GIT_OBJECT_DIRECTORY | \
      GIT_ALTERNATE_OBJECT_DIRECTORIES | GIT_COMMON_DIR | GIT_NAMESPACE | \
      GIT_CONFIG | GIT_CONFIG_*)
      seen="$seen $name"
      ;;
  esac
done
printf '%s|%s|seen:%s\n' "$PWD" "$*" "$seen" >>"$ENV_STUB_LOG"
exit 0
STUB
chmod +x "$work/cargo-git-env-stub"
: >"$work/git-env.log"
env -u CARGO_TARGET_DIR -u TMPDIR ENV_STUB_LOG="$work/git-env.log" \
  GIT_DIR="$work/caller.git" GIT_WORK_TREE="$work" GIT_INDEX_FILE="$work/caller.index" \
  GIT_OBJECT_DIRECTORY="$work/caller.git/objects" \
  GIT_ALTERNATE_OBJECT_DIRECTORIES="$work/caller.git/objects" GIT_COMMON_DIR="$work/caller.git" \
  GIT_NAMESPACE=caller GIT_CONFIG="$work/hostile.gitconfig" \
  GIT_CONFIG_GLOBAL="$work/hostile.gitconfig" GIT_CONFIG_SYSTEM="$work/hostile.gitconfig" \
  GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=commit.gpgSign \
  GIT_CONFIG_VALUE_0=true GIT_CONFIG_PARAMETERS="'commit.gpgsign'='true'" \
  CARGO="$work/cargo-git-env-stub" MEMORY_IR_UPSTREAM_DIR="$upstream" MEMORY_IR_SHELL_COHORT=1 \
  NS_NATIVE_TEST_BIN="$work/stub-bin" "$runner" memory-ir-core memory-ir-shell \
  >"$work/out.log" 2>&1 || true
assert_log_line "$cohort_line" "cohort mode passes under the caller's git environment"
for step in \
  "$work/rust/memory-ir-core|test --offline --locked --workspace --all-targets --all-features|seen:" \
  "$tree/rust/memory-ir-shell|test --offline --locked --workspace --all-targets --all-features -- --exact --skip second::host_bound|seen:"; do
  if ! grep -qxF -- "$step" "$work/git-env.log"; then
    printf 'FAIL a test step did not run without the caller'"'"'s git environment: %s\n' "$step" >&2
    sed 's/^/    /' "$work/git-env.log" >&2
    exit 1
  fi
done
if grep -qF -- '|seen: ' "$work/git-env.log"; then
  printf 'FAIL a cargo step saw the caller'"'"'s git environment\n' >&2
  sed 's/^/    /' "$work/git-env.log" >&2
  exit 1
fi
printf 'ok no cargo step sees the caller'"'"'s git environment\n'

# Cargo refuses `test --doc` for a package without a library target, so such a
# crate is reported as skipped rather than failed, and no doctest run is asked for.
printf '[package]\nname = "memory-ir-core"\nversion = "0.1.0"\nedition = "2021"\n' \
  >"$work/rust/memory-ir-core/Cargo.toml"
rm "$work/rust/memory-ir-core/src/lib.rs"
printf 'fn main() {}\n' >"$work/rust/memory-ir-core/src/main.rs"
: >"$work/bin-only.log"
env -u CARGO_TARGET_DIR -u TMPDIR SHELL_STUB_LOG="$work/bin-only.log" \
  CARGO="$work/cargo-shell-stub" "$runner" memory-ir-core >"$work/out.log" 2>&1 || true
assert_log "-- memory-ir-core: doctests skipped (no library target)" \
  "a crate without a library target skips its doctests"
if grep -q -- '--doc' "$work/bin-only.log"; then
  printf 'FAIL a crate without a library target was asked for doctests\n' >&2
  sed 's/^/    /' "$work/bin-only.log" >&2
  exit 1
fi
printf 'ok a crate without a library target is reported\n'
printf 'self-test: ok\n'
