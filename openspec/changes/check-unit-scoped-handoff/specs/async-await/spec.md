## ADDED Requirements

### Requirement: Exclusive scoped Unit observer handoff

The isolated compiler SHALL recognize a checked scoped parent that sends a direct one-site Unit observer through a fresh capacity-one local transport to exactly one immediately correlated Receive. It SHALL authenticate the launch, callback, argument roles, child start and both channel endpoints. The VM and native implementation MUST consume the actual private parent permission, not derive one from a function name, host call or ordinary task.

#### Scenario: Ready target races parent cancellation

- **WHEN** main releases the target and concurrently requests scope cancellation after receiving the observer
- **THEN** the single sent handle SHALL identify the real child, scope completion SHALL wait for child drain, the unrelated target SHALL remain independent, and an earlier or duplicate ticket MUST NOT repeat the effect.

#### Scenario: Missing publisher

- **WHEN** parent submission fails or a live callback cannot authenticate or publish its child
- **THEN** the operation SHALL fail without orphaning a child, blocking on a missing publisher, or delivering a null or fabricated handle. The failure handling MUST be scoped to the certified handoff.

#### Scenario: Failed child is still an observer

- **WHEN** a registered child receives a terminal failure because the continuation bound is exhausted
- **THEN** the parent SHALL send that child's actual handle once and propagate failure through its scope. The runtime MUST NOT mistake the child terminal for a failed publication.

#### Scenario: No transferable authority

- **WHEN** the transport is aliased, reused, prefilled, closed, observed elsewhere or created with another capacity, or the parent is referenced by any other call or launcher
- **THEN** source checking SHALL reject the unsupported graph. A changed proof, route or execution identity MUST NOT select a permissive fallback at runtime.
