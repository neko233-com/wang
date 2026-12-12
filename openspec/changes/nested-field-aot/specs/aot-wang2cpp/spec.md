## ADDED Requirements

### Requirement: Nested field writes with a temporary object handle

The checked wang2cpp field setter MUST accept a temporary handle returned by a nested field read without bypassing the readonly table.

#### Scenario: Renderer statistics

- **WHEN** a project assigns and then increments ctx.stats.culled and reads a second reference to stats
- **THEN** C++17 builds without non-standard reference binding, produces the interpreter result and leaves the outer field intact

### Requirement: Thread-free shutdown for synchronous programs

A synchronous generated application MUST NOT start worker threads merely to wait for an empty queue. Explicit task submission still requires an available worker pool.

#### Scenario: Single-threaded Clang runtime

- **WHEN** the nested-field sample returns from main without spawning a worker
- **THEN** the CLI program exits successfully with the same bytes as the interpreter on a runtime without thread construction

#### Scenario: Pending work

- **WHEN** generated code has queued asynchronous work
- **THEN** join waits on that same pool until the pending count reaches zero
