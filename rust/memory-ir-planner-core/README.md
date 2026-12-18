# Memory IR planner core

`neural-stream-memory-ir-planner-core` is an independent `no_std + alloc` crate
for bounded, deterministic dependency-graph invalidation planning. Its only
dependency is the reviewed inward typed `memory-ir-contracts-core`. Callers
supply graph nodes, edges, and a retraction root; the planner validates
identities and limits and returns an ordered dry-run closure or a typed error.

The planner does not read ambient state, encode or hash bytes, execute effects,
or grant authority. Repository transitions, adapter translation, scheduling,
persistence, and publication remain with the pilot and shells. The local path
dependency is for internal reuse only: `publish = false`, and no released
artifact or independent release consumer. Original owner-controlled authored
source is selected as `AGPL-3.0-only` under the root `LICENSE`; this does not
license other retained material (`NOTICE.md`, `LICENSE-PENDING.md`) or approve
publication.

```sh
cargo test --offline --manifest-path rust/memory-ir-planner-core/Cargo.toml
cargo check --offline --manifest-path rust/memory-ir-planner-core/Cargo.toml --target wasm32-unknown-unknown --lib
```
