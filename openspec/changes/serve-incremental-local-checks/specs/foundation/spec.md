## ADDED Requirements

### Requirement: Bounded local incremental check sessions

An explicit `check --json --session` MUST revalidate a fixed local project for each request without executing it or acquiring dependencies.

#### Scenario: Recheck edited local inputs

- **WHEN** a client sends a complete `wang-check-session/1` check frame for a supported local input
- **THEN** the compiler MUST rediscover and validate the project, selected profile, current graph, import permissions and consumed locks before considering any reuse
- **AND** each response MUST be one flushed `wang-check/1` line with the same result and ordered diagnostics as the corresponding one-shot local query, including any requested ownership check
- **AND** changed sources, signatures, layouts, effective authorization or lock bytes MUST invalidate an incompatible checked result

#### Scenario: Failed checks are not stale successes

- **WHEN** a request encounters a failed check or discovers a different package root or input kind
- **THEN** the response MUST report that failure, not a retained result, and a subsequent valid check may recover
- **AND** the session MUST reject Git or mixed Git/path resolution on every traversed edge before acquisition, including inside local dependencies
- **AND** it MUST NOT run user code, hooks or plugins, or publish artifacts or package-cache entries

#### Scenario: Bounded explicit transport

- **WHEN** the client submits an invalid or unversioned frame, more than 256 bytes including its newline, or more than 128 checks
- **THEN** the session MUST flush one versioned protocol error and stop with status 2, without performing that request
- **AND** a normal quit or clean EOF MUST end without an extra document and return 1 if any project check failed, otherwise 0
- **AND** a command without the explicit session option MUST retain its existing single-query behavior
