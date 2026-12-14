## ADDED Requirements

### Requirement: Separate ancestor identity from selected Unit waits

The opt-in native scheduler SHALL authenticate the live parent captured for a checked synchronous Join and SHALL reject a noncancelled Unit wait on the current task or its ancestor before registration or dispatch.

#### Scenario: Parent captured for explicit Join

- **WHEN** the driver hands its exact scope to the callback, which observes a completed independent Task
- **THEN** slot zero yields Ready and the explicit parent Join returns false without a blocking wait or a second registration

#### Scenario: Invalid self handoff

- **WHEN** an unrelated handle, replay, wrong capture or unauthorized sender attempts the handoff
- **THEN** the observer cannot start under that identity or acquire a nested launch capability

#### Scenario: Cycle at first or later registration

- **WHEN** an uncancelled typed waiter selects itself or an ancestor
- **THEN** it enters neither the dormant nor ready queue, invokes no body at that site, and releases exactly once outside the heap gate before failing

#### Scenario: Cancellation and legacy compatibility

- **WHEN** a waiter is already cancelled or the call is a legacy boolean Join
- **THEN** cancellation keeps precedence or the legacy cycle result remains false, respectively
