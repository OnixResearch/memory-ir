# Parametric Memory Materialization Specification

## Purpose

Defines the `parametric-memory-materialization` capability.

This text was copied from `OnixResearch/neural-stream`
`.cairn/specs/parametric-memory-materialization/spec.md` at `6485440e`, where the
2026-11-01 split left it as a historical record. It is maintained here, and later
amendments land with the code they govern.

## Requirements

### Requirement: Durable invocation reservation
r[parametric_memory.replay_reservation] Local replay storage MUST use exact no-replace publication beneath an externally registered directory. It SHALL accept only observed payload and parent synchronization. A reservation SHALL NOT grant execution authority or imply completed execution.

#### Scenario: Restart or another handle repeats an invocation
- GIVEN a synchronized reservation in the same retained directory
- WHEN a new handle or process attempts that invocation
- THEN it refuses replacement without dispatch or reclamation

#### Scenario: Concurrent reservation attempts
- GIVEN two handles sharing the registered directory and invocation
- WHEN they attempt reservation concurrently
- THEN at most one returns a synchronized reservation

#### Scenario: Existing destination or abandoned stage
- GIVEN a malformed file, directory, symlink, or unresolved stage at a reserved name
- WHEN reservation runs
- THEN it fails closed without replacing that entry or treating it as completed execution

#### Scenario: Durability is uncertain
- GIVEN a publication failure, including a rename followed by failed parent synchronization
- WHEN the adapter returns
- THEN it retains the owner observations, grants no reservation success, and does not remove the destination

#### Scenario: Root identity is not retained
- GIVEN another directory or a deleted, replaced, or rolled-back namespace
- WHEN a caller claims global replay protection
- THEN this local mechanism supplies no such proof and the admission service must deny that claim

### Requirement: Owned bounded execution
r[parametric_memory.owned_execution] The adapter MUST retain its configured context and capture from its own bounded host call. It SHALL obtain fresh, context-bound custody before dispatch and SHALL NOT accept an arbitrary capture as execution authentication.

#### Scenario: A single owned call
- GIVEN a valid request and independently admitted context with custody
- WHEN the adapter dispatches
- THEN it calls the configured host once and retains the request, leased facts, context and actual capture

#### Scenario: Context or leased facts differ
- GIVEN a wrong context response or invalid fresh leased facts
- WHEN the adapter checks admission
- THEN no child starts and uncertain custody remains protected

#### Scenario: Cancellation precedes the host checkpoint
- GIVEN cancellation before admission or during custody acquisition
- WHEN the adapter reaches the host checkpoint
- THEN it starts no child and preserves the cancellation outcome

#### Scenario: Child failure remains observable
- GIVEN nonzero exit, output overflow, or timeout
- WHEN the owner returns captured output
- THEN the adapter retains the actual non-success capture without inventing native success

#### Scenario: Post-execution authority fails
- GIVEN an actual capture followed by custody or authority failure
- WHEN the adapter returns its result
- THEN the capture and post-execution failure remain separate and no witness is issued

#### Scenario: Teardown evidence is unavailable
- GIVEN an owner error without a complete capture
- WHEN the adapter completes the custody protocol
- THEN it reports uncertainty and does not silently release unresolved resources

#### Scenario: The local adapter is reused
- GIVEN an adapter that already consumed its dispatch attempt
- WHEN a caller requests another dispatch
- THEN it rejects the attempt without another child while global replay protection remains an external obligation

### Requirement: Separate execution admission
r[parametric_memory.execution_admission] The application MUST obtain current execution-purpose authority and independently admitted inputs before dispatch. Planning and product-read permissions SHALL NOT authorize execution. Approved limits SHALL NOT become observed enforcement.

#### Scenario: Wrong grant purpose
- GIVEN planning, inspection, or unknown-purpose authority
- WHEN the application requests execution
- THEN admission rejects the grant before dispatch

#### Scenario: Binding or current admission differs
- GIVEN a changed scope, native binding, output schema, approved limit, or stale input admission
- WHEN the core checks execution facts
- THEN no dispatch permit is returned

#### Scenario: Authority observation is not current
- GIVEN denied authority or an observation older than planning, future-dated, or expired
- WHEN the core checks execution facts
- THEN no dispatch permit is returned

#### Scenario: An unchanged decision changes expiry
- GIVEN the same authority decision identity as the plan but a different expiry
- WHEN the core checks execution facts
- THEN it rejects the inconsistent grant

#### Scenario: Canonical plan differs
- GIVEN a plan whose claimed binding differs from its canonical request bytes
- WHEN the shell receives the plan
- THEN it rejects the plan before it queries the admission port

#### Scenario: Dispatch fails after admission
- GIVEN a current permit and a dispatch error
- WHEN the shell returns the result
- THEN it retains the dispatch failure without retry or a manufactured execution receipt

### Requirement: Bounded kernel memory observations
r[parametric_memory.kernel_memory] The Linux observer MUST read bounded kernel records and SHALL keep a requested limit separate from an observed limit. A snapshot SHALL NOT authenticate a native execution or confer authority.

#### Scenario: Zero and unlimited differ
- GIVEN kernel records containing `0` and `max`
- WHEN the observer decodes the records
- THEN zero remains a finite value and `max` remains unlimited

#### Scenario: Ambiguous or excessive records
- GIVEN a malformed, overflowing, oversized, or traversal-bearing kernel record
- WHEN the observer reads or decodes it
- THEN it rejects the record without manufacturing a limit

#### Scenario: Membership changes
- GIVEN different membership records before and after reading limits
- WHEN the observer completes its reads
- THEN it rejects the snapshot rather than binding limits to the wrong group

#### Scenario: Opened group does not contain the observer
- GIVEN a cgroup directory whose process list omits the observer PID or repeats it
- WHEN the observer checks the directory before or after reading limits
- THEN it rejects the group instead of inferring membership from its path

#### Scenario: Snapshot is not a native witness
- GIVEN a current-process kernel snapshot
- WHEN a caller requires authenticated native execution evidence
- THEN the snapshot provides no witness constructor or execution authority

### Requirement: Narrow mechanism reuse
r[parametric_memory.reuse] The materialization shell MUST preserve separate Animus/Bounded Exec child mechanics, Mantle build semantics, Cap Root lexical admission, Durable File Publication one-file mechanics, OnixOS deployment authority, and optional Onix Artifact binding or transfer claims.

#### Scenario: Child exit attempts to prove materialization
- GIVEN a bounded trainer process with exit status zero and no admitted Mantle materialization receipt
- WHEN an adapter artifact is evaluated
- THEN no reproducible materialization claim is emitted

#### Scenario: Generic observation does not bind the consumer store
- GIVEN an upstream-valid observation with a different worker or store from the current request scope
- WHEN the Neural Stream core evaluates the translated domain facts
- THEN runtime admission rejects it despite upstream interchange validation

#### Scenario: Native key does not verify input contents
- GIVEN a native realization key built from an empty input NAR hash or absent toolchain digest
- WHEN the Neural Stream core checks the supplied facts for the nine required build bindings
- THEN the missing content evidence prevents runtime admission

#### Scenario: Cache reuse is not fresh training
- GIVEN a native report whose output comes from a cache
- WHEN a materialization receipt records the observation
- THEN it preserves cache status and makes no fresh-training claim

#### Scenario: Projection is not execution evidence
- GIVEN a complete canonical request and a valid native interchange observation without an authenticated execution witness
- WHEN the read-only adapter inspects the observation
- THEN it rejects the observation without reading any product or constructing a trained manifest

#### Scenario: Native scalar projection contains an unsafe source root
- GIVEN a source root containing interpolation, quoting, traversal, or shell control syntax
- WHEN the scalar shell generates the native expression
- THEN it MUST reject the root before emitting builder text

#### Scenario: Native evaluation changes a declared scalar field
- GIVEN a generated scalar expression and evaluation JSON with changed arguments, environment, inputs, platform, sandbox, or outputs
- WHEN the lowering comparator runs
- THEN it MUST reject the record and MUST NOT construct execution evidence

#### Scenario: Valid evaluation JSON is supplied without an execution capsule
- GIVEN matching scalar evaluation fields and unresolved source declarations
- WHEN the comparison succeeds
- THEN it MUST describe projection consistency only and MUST NOT claim verified inputs or actual training

#### Scenario: Input witness covers different native bindings
- GIVEN an execution witness whose build references, output schemas, or resource limits differ from the complete request
- WHEN consumer admission runs
- THEN it rejects the witness before any product read

#### Scenario: Output content differs from the advertised artifact
- GIVEN an upstream-valid successful observation and a current execution witness
- WHEN a product read returns different bytes, a different store, or an excessive byte count
- THEN the core rejects the product set without converting the build into a trained or verified tensor

#### Scenario: Authority changes during content reads
- GIVEN current authority before a bounded product read
- WHEN the post-read context reports denial, expiry, or a different decision or execution witness
- THEN the adapter retains observed facts but emits no accepted product set and does not retry

#### Scenario: Old inspection cannot backdate a fresh read
- GIVEN an inspection at time 100 and a fresh read grant at time 103
- WHEN a content observation reports admission at time 102
- THEN the core MUST reject the observation even if the payload digests match

#### Scenario: End-of-file probe is not additional tensor capacity
- GIVEN a tensor payload ceiling and its explicit one-byte EOF-detection allowance
- WHEN a read observes the additional byte
- THEN the core MUST reject the excessive payload and MUST NOT increase its accepted tensor ceiling

#### Scenario: Product path names a link or special file
- GIVEN a registered product beneath an injected directory capability
- WHEN its leaf is a symlink, hardlink, directory, FIFO, socket, or device
- THEN the file adapter MUST reject the object without treating it as a complete product

#### Scenario: Linked inspection cannot activate native materialization
- GIVEN a published inspection library whose source differs from the native-tested CLI cohort
- WHEN the library links with the admitted authority dependencies
- THEN the registry MUST retain the separate source roles and native runtime activation gate

#### Scenario: Source-only pin drifts
- GIVEN a library source role whose Nix revision or NAR differs from the reviewed pin
- WHEN repository binding checks run
- THEN the checks MUST reject the drift without emitting a passing registry receipt

#### Scenario: Native input is malformed or exceeds the transport bound
- GIVEN empty, excessive, malformed, duplicate-field, unknown-field, or trailing native record input
- WHEN the bounded decoder runs
- THEN it MUST reject the input before querying the execution-evidence port

#### Scenario: Equivalent JSON has different complete bytes
- GIVEN valid native records with unchanged semantic identities but changed encoded bytes
- WHEN the evidence service returns authentication for the previous byte sequence
- THEN the core MUST reject the record mismatch without any product read

#### Scenario: Product identity has archive or attestation meaning
- GIVEN an authenticated native record whose product identities denote archives, attestations, or an unknown interpretation
- WHEN the record admission core runs
- THEN it MUST reject those identities instead of interpreting them as complete opaque-byte digests

#### Scenario: Evidence lookup fails or returns stale facts
- GIVEN owner-valid records and a missing, denied, stale, cancelled, or timed-out execution-evidence response
- WHEN the application inspects the records
- THEN it MUST preserve the failure without retry, content effects, or invented execution evidence

### Requirement: Complete adapter manifest
r[parametric_memory.manifest] Every parametric patch MUST bind base model, training examples, tensor delta, compiler and policy identities, verification report, status, source dependencies, and the complete identities of its derivation. A trained patch MUST bind semantic inputs, training code, and optimizer and seed policy. A gradient-free direct weight edit MUST instead bind its editor, edit transcript, probe set and probe budget, edited coordinates with their nonzero and total parameter counts, and any label inputs it saw; it MUST NOT be admitted with optimizer or seed identities it never used. A direct edit that revises another direct edit MUST be admitted only against that parent. A learned latent memory store is not a parametric patch: it keeps its reader model frozen. It MUST bind its encoded sources with their exact content and the repository epoch they were read at, its encoder and retriever weights with their training derivations, the frozen reader model, its row count and embedding dimension, its policy, and its evaluation report, and it MUST NOT be admitted with any binding absent.

#### Scenario: Unbound tensor is rejected
- GIVEN a tensor delta without an exact base-model or evidence-set identity
- WHEN admission runs
- THEN the patch is rejected before loading

#### Scenario: Planning precedes tensor identity
- GIVEN complete retained inputs, an evaluation plan, and output schemas without an observed tensor
- WHEN the training request is admitted
- THEN only planned work is produced and no tensor or verification-result identity is fabricated

#### Scenario: Direct edit binds its edit session
- GIVEN a direct weight edit with its editor, transcript, probe set, probe budget, and edited coordinates, and no optimizer or seed
- WHEN admission runs
- THEN the manifest is admitted without fabricated training identities

#### Scenario: Direct edit lacks one edit binding
- GIVEN a direct edit without its transcript, a probe set among its sources, a nonzero probe budget, or edited coordinates
- WHEN admission runs
- THEN admission refuses it with an error distinct for that binding

#### Scenario: Labelled revision without its parent
- GIVEN a direct edit that revises a zero-label direct edit after seeing labels
- WHEN it is admitted on its own, or against a parent it does not extend
- THEN admission refuses it

#### Scenario: Latent store binds its encoding
- GIVEN a learned latent memory store with its encoded sources and repository epoch, encoder and retriever weights with their training derivations, frozen reader model, row count, embedding dimension, policy, and evaluation report
- WHEN admission runs
- THEN the store is admitted with every binding and no lifecycle status

#### Scenario: Latent store lacks one binding
- GIVEN a learned latent memory store without one of those identities, without any encoded source, or with no rows or a zero embedding dimension
- WHEN admission runs
- THEN admission refuses it, and an absent identity is refused under its own field name

### Requirement: Identity-bound coordinator materialization
r[parametric_memory.coordinator] A learned runtime memory coordinator MUST bind its action protocol, repository epoch, model, the complete identities of its derivation (training inputs, optimizer, and seed policy when trained; the direct-edit bindings when edited), evaluation, and deterministic fallback and MUST NOT gain memory, tool, signing, or promotion authority from its weights.

#### Scenario: Coordinator protocol drifts
- GIVEN a trained coordinator whose action protocol identity is stale
- WHEN routing evaluates the coordinator
- THEN routing denies it and selects the admitted deterministic fallback

### Requirement: Tensor effects remain in injected shells
r[parametric_memory.boundary] The deterministic core MUST plan and validate only typed manifests; dataset reads, training, tensor storage, GPU selection, model loading, and checkpoint writes MUST occur through injected ports and current authority.

#### Scenario: Core does not discover a GPU
- GIVEN a training request without a supplied admitted trainer service
- WHEN planning runs
- THEN it returns a missing-capability decision instead of reading host state

#### Scenario: Readiness covers a different build request
- GIVEN a valid request and readiness facts for different canonical request bytes
- WHEN training planning runs
- THEN planning rejects the stale binding without a dataset, trainer, or materializer effect

#### Scenario: Resource request exceeds policy
- GIVEN a request whose tensor-byte ceiling exceeds the current identity-bound policy
- WHEN admission runs
- THEN admission rejects the request before querying service readiness

#### Scenario: Incomplete training reaches an output writer
- GIVEN an incomplete or numerically refused scalar training result
- WHEN the application requests an export plan
- THEN the core MUST reject the result before either output write

#### Scenario: Buffered output fails at flush
- GIVEN a writer whose buffered data cannot reach the output file
- WHEN the writer reports completion
- THEN it MUST propagate the flush failure instead of reporting a complete product

#### Scenario: Scalar metadata borrows another output contract
- GIVEN complete acquired bytes and a request with another schema or insufficient optimizer-step ceiling
- WHEN scalar interpretation runs
- THEN it MUST reject the mismatch without constructing a trained status or promotion permit

### Requirement: Evidence-driven taint, re-evaluation, and rebuild
r[parametric_memory.invalidation] Retraction, invalidation, policy drift, or identity drift in a source dependency MUST block active routing. It MUST taint the patch and produce an explicit disable/re-evaluate/rebuild plan, with two exceptions. When the only change is content drift in sources the patch reads at inference time, the patch MUST instead require re-evaluation on the current sources, and routing MUST stay blocked until a receipt bound to exactly those sources shows no regression against explicit memory on them. A direct weight edit cannot be rebuilt by running it again, so its plan MUST disable and re-evaluate it without a rebuild. Retraction, invalidation, or content drift in a source a learned latent memory store encodes MUST block the store's routing and produce a plan that re-encodes exactly the current admitted sources at their current content and re-evaluates the store. A re-encoded store MUST be admitted only against the store it re-encodes, from those two manifests alone, as a new store with the same encoder, retriever, reader, row shape, and policy that binds only sources that store encoded, and a new repository epoch when it changed the content of one; that it answers a plan, binding exactly the plan's sources, MUST be checked separately against that plan. A change of reader, encoder, retriever, or policy, an encoded source's absence from the current snapshot, or the loss of every source MUST disable the store instead.

#### Scenario: Tainted example disables adapter
- GIVEN one training example becomes retracted
- WHEN invalidation reaches an active adapter
- THEN new routing is denied before rebuild

#### Scenario: Notes read at inference change
- GIVEN an adapter trained to use a note source that it reads at inference time
- WHEN only that note's content changes
- THEN new routing is denied and re-evaluation on the current notes is required, with no disable or rebuild

#### Scenario: Re-evaluation does not match explicit memory
- GIVEN a re-evaluation receipt that read other sources, compared against another baseline, or regressed against explicit memory
- WHEN routing runs
- THEN the adapter stays blocked

#### Scenario: Notes read at inference are missing or retracted
- GIVEN an adapter whose read-at-inference source is missing or no longer admitted
- WHEN invalidation runs
- THEN the patch is tainted with the full disable/re-evaluate/rebuild plan

#### Scenario: Direct edit is never rebuilt
- GIVEN a direct weight edit whose base model, probe set, or label inputs change
- WHEN invalidation runs
- THEN the patch is tainted and disabled, and no rebuild is planned

#### Scenario: Label drift disables only the revision that saw the labels
- GIVEN a zero-label direct edit and a revision of it that saw labels
- WHEN the labels go missing or change
- THEN the revision is disabled and its parent stays admissible

#### Scenario: Encoded source drifts
- GIVEN a learned latent memory store and a source it encoded whose content then changes
- WHEN invalidation runs
- THEN new routing is denied and the plan re-encodes every current admitted source, the changed one at its new content, and re-evaluates the store

#### Scenario: Encoded source is retracted
- GIVEN a learned latent memory store and a source it encoded that is then retracted or invalidated
- WHEN invalidation runs
- THEN new routing is denied and the plan re-encodes only the remaining admitted sources, or disables the store when none remains

#### Scenario: Encoded source is missing from the snapshot
- GIVEN a learned latent memory store and a current snapshot that omits a source it encoded
- WHEN invalidation runs
- THEN new routing is denied and the store is disabled, with no re-encoding built from the observed sources alone

#### Scenario: Reader model changes
- GIVEN a learned latent memory store whose frozen reader model, encoder, retriever, or policy differs from the current deployment
- WHEN invalidation runs
- THEN new routing is denied and the store is disabled without a re-encoding, even if a source also drifted

#### Scenario: Re-encoded store binds other sources
- GIVEN a re-encode plan and a re-encoded store that binds a stale content, drops a source the plan keeps, or binds one the plan dropped
- WHEN the store is checked against the plan
- THEN the plan does not accept it as its answer

#### Scenario: Re-encoding is admitted without its predecessor
- GIVEN a draft that names the store it re-encodes
- WHEN it is admitted as a new store, against another store, or with a source that store never encoded
- THEN admission refuses it

#### Scenario: Re-encoded store is admitted again from its manifest
- GIVEN a re-encoded store accepted as the answer to its predecessor's plan
- WHEN its manifest is admitted again against that predecessor after the predecessor's sources changed further
- THEN admission succeeds, and only a later plan whose sources differ refuses it as its answer

### Requirement: Matched held-out evaluation
r[parametric_memory.evaluation] Adapter evaluation MUST use disjoint task families and matched explicit-memory, adapter, and no-memory arms and MUST report benefit, worst-family quality, interference, privacy, calibration, base regression, cost, and replay separately. A learned latent memory store MUST be evaluated as a matched latent arm of the same benchmark, run under that benchmark's matched contract on its final task family and compared with its no-memory arm, and MUST report the latent rows it reads separately from its text input tokens. Because stale-fact and unsupported-claim uses cannot be read off latent rows, a latent arm MUST be paired with a cited-text check covering every answer, and it is safe only when every answer cites admitted evidence and none cites a stale fact or makes an unsupported claim; without that check its verdict MUST be evidence-invalid, never a benefit. The latent verdict MUST be reported separately and MUST NOT change the three-arm verdict.

#### Scenario: Frozen scalar model reaches the gradient referee
- GIVEN the frozen single sigmoid neuron and a valid bounded scalar corpus
- WHEN the program builder and numeric referee run
- THEN they MUST evaluate that one-neuron model without substituting the historical two-layer network

#### Scenario: Research rate does not weaken the general conductor
- GIVEN the fixed research operation at rate 0.4 and a general conductor policy that requests the same rate
- WHEN each operation checks its own policy
- THEN the conductor MUST retain its 0.1 ceiling and reject that policy independently of the fixed research operation

#### Scenario: Referee boundary and pre-update loss remain exact
- GIVEN an ordered transcript whose referee error equals 1e-6 or whose final row records only the loss before the last update
- WHEN numerical admission and reporting run
- THEN admission MUST reject the boundary error and reporting MUST NOT label the last row as final-model loss

#### Scenario: Synthetic export is not a training witness
- GIVEN a numerically consistent synthetic tensor and transcript without authenticated execution
- WHEN the format controls pass
- THEN the receipt MUST retain synthetic scope and MUST NOT claim candidate training or held-out evaluation

#### Scenario: Aggregate gain hides a family regression
- GIVEN matched scalar measurements with improved aggregate correctness but lower correctness in one family
- WHEN the scoring core compares the adapter with explicit memory
- THEN it MUST retain the family regression and MUST NOT report a non-regressing correctness gain

#### Scenario: Incomplete or reordered evaluation rows
- GIVEN missing, duplicated, reordered, or wrong-partition scalar measurements
- WHEN matched scoring runs
- THEN it MUST reject the batch instead of reporting a partial score as complete

#### Scenario: Rounded error crosses the classification threshold
- GIVEN actual probabilities immediately on either side of 0.5 with squared errors that both round to 250000 millionths
- WHEN measurements are scored
- THEN correctness MUST use the decision before rounding and MUST NOT infer the decision from rounded error

#### Scenario: Narrow benefit with base regression is rejected
- GIVEN improved target-task outcomes and a failed frozen base-capability gate
- WHEN promotion is decided
- THEN the adapter is rejected or kept experimental

#### Scenario: Latent arm without a cited-text check
- GIVEN a matched latent arm with more successes than the no-memory arm and no cited-text check
- WHEN the latent arm is judged
- THEN its verdict is evidence-invalid, not a benefit

#### Scenario: Latent arm whose every answer cites admitted evidence
- GIVEN a matched latent arm with more successes than the no-memory arm, no worse worst family, within budget, and a cited-text check in which every answer cites admitted evidence and none cites a stale fact or makes an unsupported claim
- WHEN the latent arm is judged
- THEN it shows a latent memory benefit, and the three-arm verdict of that benchmark is unchanged

### Requirement: Explicit fallback
r[parametric_memory.fallback] Every routable adapter MUST have a verified disable path and fallback to explicit memory or the immutable base behavior without requiring reverse engineering of its weights. A learned latent memory store's fallback is the explicit memory of its admitted sources: omitting the store's rows MUST restore that path without reverse engineering the rows.

#### Scenario: Disable restores explicit path
- GIVEN an admitted active adapter is disabled
- WHEN the same task is retried
- THEN routing omits the adapter and retains the explicit-memory path

### Requirement: Identity-bound routing
r[parametric_memory.routing] Routing MUST require exact current base-model, adapter, task scope, evidence status, compiler, policy, and authority identities and MUST NOT infer authority from successful model loading. A learned latent memory store MUST be read only with the exact current reader, encoder, retriever, and policy, its admitted sources unchanged, a promoted status whose bound evaluation passed, and current authority for that request and store; a successful load of its rows MUST NOT stand in for any of these.

#### Scenario: Base-model drift blocks routing
- GIVEN an adapter built for a different base-model identity
- WHEN routing is requested
- THEN the adapter is denied before inference

#### Scenario: Promoted adapter has no current fallback
- GIVEN an otherwise valid promoted adapter whose exact fallback lacks current admission or authority
- WHEN routing runs
- THEN the adapter is denied and no unadmitted fallback receives the request

#### Scenario: Fallback cannot lend its permit to weights
- GIVEN a permit that covers only the current deterministic fallback
- WHEN an adapter output claims that it consumed that permit
- THEN the result cannot be accepted as adapter inference

#### Scenario: Tensor exceeds the current load ceiling
- GIVEN a promoted adapter whose tensor is larger than the current authority-bound byte ceiling
- WHEN routing runs
- THEN weights are denied before loading and only an independently admitted fallback can run

#### Scenario: Stale latent store is not routed
- GIVEN a promoted latent store whose encoded source changed, was retracted or invalidated, or is missing, or whose reader, encoder, retriever, or policy changed
- WHEN routing runs under current authority
- THEN its rows are not read, and the explicit memory of its admitted sources stays the answer path

#### Scenario: Fresh promoted latent store is read under current authority
- GIVEN a promoted latent store whose bound evaluation passed, with the exact current reader, encoder, retriever, policy, and unchanged admitted sources
- WHEN routing runs under authority for that request and store that allows the read and is valid now
- THEN a read permit names the store, its frozen reader, and its row shape, from the current time until the authority expires

### Requirement: Scoped materialization receipt
r[parametric_memory.receipt] Receipts MUST distinguish planned, trained, verified, promoted, disabled, tainted, and rebuilt states and MUST disclaim exact knowledge storage and untested generalization.

#### Scenario: Trained is not promoted
- GIVEN training completed but held-out evaluation did not
- WHEN the receipt is rendered
- THEN status is trained-unverified and active routing remains denied
