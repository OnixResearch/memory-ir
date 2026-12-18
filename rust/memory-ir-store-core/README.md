# neural-stream-memory-ir-store-core

An internal, unpublished `no_std + alloc` repository transition and recovery core. `store::EpochIdentity`, transaction, replay, rollback, and recovery decisions have one owner here. Its only dependencies are the typed contracts core and the existing pure invalidation planner's `RelationKind`; no duplicate relation or deployment policy is introduced. The application shell retains canonical-byte verification, atomic commit, current authority rechecks, active-pointer publication, and receipts.

The package is `publish = false` and uses sibling paths. Local conformance or an observed Octet baseline neither publishes an artifact nor proves host crash recovery or external authority. The accepted repository requirements remain in `.cairn/specs/versioned-memory-repository/spec.md` in the upstream repository; that spec is not part of this extraction, and the `r[verify ...]` identifiers in the tests refer to it.
