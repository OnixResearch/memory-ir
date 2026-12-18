# neural-stream-memory-ir-case-service

Creator-issued synthetic TRAIN repository and same-UID query service. It is the
only crate here that performs effects: it owns an owner-private directory of
immutable epochs, appends observed source runs, issues scoped grants, and answers
one bounded query per connection with a receipt. It is not a released component.

It depends on the typed contracts, store and query cores, and it compiles the
memory shell's `src/query` module by `#[path]`, so the shell's ports, adapters and
receipt projection are exercised through this crate.

## Layout

The service refuses a root that is not a private directory (`mode & 0o077 != 0`
must be clear). A first start writes `issuer.key` and then the empty repository
under `.<root>.next.<random>` beside the root and renames that directory into
place, so a start that stops before both are complete leaves no root behind.

| Path | Role |
|---|---|
| `active` | names the active epoch by content identity |
| `epochs/<blake3>` | immutable epoch bytes; the file name is the hash of its contents |
| `receipts/<16 hex>.json` | one query receipt per issued result; a query refused after its receipt was renamed in keeps it |
| `issuer.key` | 32-byte owner capability, mode `0400` |
| `generator.<blake3>.bin` | the pinned creator generator, mode `0500` |
| `case-memory.sock` | service socket, mode `0600` |
| `*.next.*` | staging names; inert, never read |

The files the service reads back (`active`, `epochs/<blake3>`, `issuer.key` and
the pinned generator) are each opened once, without following a symlink at the
last path component or waiting for a writer on a FIFO, and the opened file must
be a regular file within its bound (64 bytes, 1 MiB, 32 bytes, 128 MiB). The
first three are read no further than one byte past that bound; the generator is
hashed in fixed-size blocks rather than read into memory.

Every durable write stages under a fresh name and renames into place, so an
interrupted write leaves no partial file under a final name:

- epoch bytes and `issuer.key` are staged next to their target;
- receipts are staged in the root, because `Repository::open` parses every entry
  of `receipts/` by name; a receipt takes its ID once it is renamed in, even
  when the directory sync after it fails, so no ID is used twice;
- the active-pointer candidate is written once and renamed onto `active`.

The one exception is deliberate: a staged name that is never renamed is garbage
and is ignored by every reader.

## Protocol

Each connection carries one request: a 4-byte big-endian length followed by JSON.
The peer's uid must equal the service's effective uid. An empty or oversized
length, or a frame larger than 8 MiB, closes the connection without a reply; a
malformed body or a refused operation is answered with
`{"ok":false,"error":"unavailable"}`, which is deliberately the same for every
refusal. The whole request, length and body, must arrive within 5 seconds: each
read waits only for what is left of that deadline, so a peer that trickles bytes
cannot hold the service longer, and a late request closes the connection
without a reply. The reply has a 5-second write timeout, and connections are
served one at a time.

Requests are tagged by `op`: `register_generator`, `register_plan`, `append_run`,
`authorize_target`, `query`, `revoke`, `retract`, `supersede`.

## Evidence model

- One creator generator is registered per repository and can never be replaced or
  widened; its artifact is rehashed before every generated-plan admission.
- A plan is admitted only when its scenario is the pinned generator's own output
  for that seed byte for byte (compact, in the generator's key order, with the
  creator task prefix), inside the registered seed range.
- A run is appended only after the full trace and the completed summary agree with
  the registered assignments; the episodes carry the observed `correct` flags.
  Both are read by field name, and a field the check reads that appears twice
  is refused rather than taken at its last value.
- A grant names one principal, one target assignment, and one completed source
  task, and is issued for one hour. A source task and target assignment must be
  disjoint: different plan, different task, different question, and the source
  must have completed before the target was registered.
- `query` answers only with a current grant that is also present in the requested
  historical epoch, and records a receipt for the page it returned.
- `revoke`, `retract` and `supersede` withdraw current use without deleting any
  historical epoch.

## Building and testing

The crate pins `blake3 = "=1.8.2"`, which a stock registry cache does not hold.
Supply the reviewed vendor copy without changing the pin; the patch rewrites
`Cargo.lock`, so restore it afterwards:

```sh
cargo test --offline \
  --config 'patch.crates-io.blake3.path="/path/to/vendor/blake3-1.8.2"' \
  --manifest-path rust/memory-ir-case-service/Cargo.toml
git checkout -- rust/memory-ir-case-service/Cargo.lock
```

`MEMORY_IR_VENDOR_DIR=/path/to/vendor scripts/verify.sh --all` does the same inside
the repository runner, restoring that lockfile for you. The suite covers the
repository transitions, the completed-run gate, the IPC frame boundary, the
serving socket, and the binary's exit codes.

The binary takes one argument and reports failures distinctly: a malformed
invocation prints `usage: case-memory-service PRIVATE_REPOSITORY` and exits 2; a
repository that cannot be served prints `case-memory-service: <message>` and
exits 1.

## Licensing

`publish = false`. Original owner-controlled authored source in this package is
`AGPL-3.0-only`; path and Git dependencies are separately sourced and not
relicensed by this consumer. Nothing here is released, remotely reachable, or
publication-approved, and serving a repository does not establish legal
compliance, lawful basis, or successful erasure.
