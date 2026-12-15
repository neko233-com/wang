## ADDED Requirements

### Requirement: Explicit checked task-root selection

A native build MUST require an explicit opt-in and a driver-owned checked source for the checked Win64 task-root image. Ordinary unselected builds MUST retain their original eligibility, linkage and shutdown policy.

#### Scenario: Eligible Console build

- **WHEN** a Windows x64 MSVC host requests `build-bin --no-plugins --checked-task-root` for an admitted source without profile, pruning, target override, fast compile, incremental cache, VM bundle, alternate toolchain or relocation override
- **THEN** the compiler checks the whole reachable graph, binds the exact timer, start, optional cancel, waiter and Join operands, and emits a fresh entry, worker and read-only program image without a cache lookup.

#### Scenario: Requests outside the closed family

- **WHEN** the explicit request has another graph, conflicting options, stale role evidence, an unsupported target, or missing or mismatched assets
- **THEN** the build reports an error, never silently retries an ordinary emitter, cached object, Hosted linker or VM bundle, and never reports an older executable as this build's result.

#### Scenario: Project lifecycle hooks

- **WHEN** the explicit request selects a project declaring a `[build]` `before`, `after`, or `on_fail` hook
- **THEN** the command rejects the request without executing any hook. The ordinary build still uses its existing lifecycle policy.

#### Scenario: Compatibility is not permission

- **WHEN** an identical source is built without the new selector
- **THEN** the checked-source classification alone grants no capability and the compiler continues to use ordinary task imports and the ordinary process entry.

### Requirement: Single-owner completion and error separation

The checked process entry MUST issue a single authority for its own immutable program image. Only the current generation MAY retire the timer, waiter, physical execution and notification obligations. It MUST NOT use cancellation intent, process exit, a timeout or CloseHandle alone as evidence of completed execution.

#### Scenario: Successful observer

- **WHEN** a timer becomes terminal and the parked or already-ready Join receives its terminal result
- **THEN** only the registered worker can consume PC1, cleanup remains single-owner, physical worker and service handles that were created require both a signaled wait and their own successful close, and ordinary success requires actual settlement.

#### Scenario: Cancel or deadline rejection

- **WHEN** a checked caller cancels its own target or an out-of-range delay creates a Failed handle
- **THEN** a late Cancel does not change the terminal state, an admission failure is not presented as an enrolled service, and observer failure alone does not change the root exit code.

#### Scenario: Root diagnostic after observer registration

- **WHEN** the sole checked final operation is a root Panic after a genuine timer and observer receipt
- **THEN** only integer output is allowed on both observer branches, the first root diagnostic is preserved, only the owned timer can be cancelled by revocation, and a drained error still exits nonzero.

#### Scenario: Unresolved ownership

- **WHEN** a receipt is ambiguous or a required worker or service wait or close cannot be established
- **THEN** the root must not publish ordinary success or infer that the associated resources were reclaimed.

### Requirement: Closed verified link

The selected executable MUST be linked from the freshly checked code object and the same five authenticated support objects that passed section, relocation, symbol-owner and reachability checks. Its pack manifest MUST distinguish a link-input digest from a cache key and from a runtime receipt.

#### Scenario: Approved release

- **WHEN** linked runtime support is available
- **THEN** the compiler checks the approved release hashes and both real source markers, verifies the role bytes and two function relocations, and compares live providers before and after the authoritative link.

#### Scenario: Wrong role or release

- **WHEN** any digest, owner, contribution, live import or marker disagrees
- **THEN** no executable is returned from that request even when a valid ordinary runtime is available.
