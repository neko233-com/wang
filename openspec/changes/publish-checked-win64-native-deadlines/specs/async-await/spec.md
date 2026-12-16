## ADDED Requirements

### Requirement: A checked Win64 deadline uses only the fresh native generation publisher

The opt-in Windows x64 MSVC console route SHALL require implicit host target, no plugins, and a direct checked source with exactly one finite Int32 launch, await and result print. It MUST require the actual package's Assert, Io and Task permissions and a measured production pair.

#### Scenario: Only a whole new generation may be published
- **WHEN** the guarded build uses --publish-new with an unused direct-child output name in the caller-owned local package
- **THEN** it SHALL verify its authored COFF, standalone PE and matching report before one same-volume publication that cannot replace an incumbent
- **AND** named profiles, dependencies, imports, globals, build hooks, requested cross targets, GUI, cache, VM, hosted or unqualified runtime MUST NOT fall back to another executor

### Requirement: Native deadline timeout cannot expose an unretired result

The production root SHALL use a two-second monotonic observation budget and a separate two-second cleanup budget beginning before cancellation. It MUST poll and retire the original worker and timer handles without treating a pending wait as completion or changing their ownership.

#### Scenario: Late or unproved retirement cannot run the continuation
- **WHEN** the worker fails, the observation expires, or original physical retirement cannot be proved
- **THEN** the root SHALL report failure and MUST NOT bind or print a result
- **AND** a verified result that crosses the observation cutoff SHALL stay rejected even if resources later retire
- **AND** unresolved close debt SHALL fail-stop without a reusable owner or fabricated retirement; the budgets do not promise OS scheduling or preemption
