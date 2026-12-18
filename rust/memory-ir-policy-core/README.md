# Memory IR policy core

`neural-stream-memory-ir-policy-core` owns content-bound conflict decisions,
resolver capabilities, transitions, and reopening policy. It is an independent
`no_std + alloc` workspace with only the reviewed inward dependency on
`neural-stream-memory-ir-contracts-core`; all decisions use caller-supplied
facts. The shell validates the pinned Nickel export and maps transport values
before invoking this core. The pilot does not depend on or re-export policy.

This package reads no ambient state, executes no effects, and grants no
repository, promotion, or release authority. The sibling path dependency is
for internal use only. `publish = false`; original owner-controlled authored
source is selected as `AGPL-3.0-only` under the root `LICENSE`. Other retained
material remains separately scoped by `NOTICE.md` and `LICENSE-PENDING.md`.
No artifact is released or remotely reachable, and licensing is not release
approval.

```sh
cargo test --offline --manifest-path rust/memory-ir-policy-core/Cargo.toml --all-targets
cargo check --offline --manifest-path rust/memory-ir-policy-core/Cargo.toml --target wasm32-unknown-unknown --lib
```
