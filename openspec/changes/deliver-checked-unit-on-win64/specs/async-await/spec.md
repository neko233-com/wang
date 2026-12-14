## ADDED Requirements

### Requirement: Project a checked captured Unit target on Win64

The isolated Windows x64 compiler SHALL use the existing registration and cleanup path for a checked direct Unit consumer. It SHALL deliver exactly one nominal Ready(), Cancelled() or Failed() at the authenticated operand and SHALL NOT synchronously call Join.

#### Scenario: Registration order and scope drain

- **WHEN** an independent captured target is already complete or becomes terminal after its last descendant drains
- **THEN** only that frozen cause reaches the Unit observer, and a dormant observer holds no worker lease

#### Scenario: Malformed descriptor or refused cycle

- **WHEN** a caller supplies an unproved site, occupied mask, invalid handle, mismatched operand or ancestor cycle
- **THEN** it cannot invoke a Unit body with a fabricated terminal result

#### Scenario: Cancellation competes with completion

- **WHEN** the waiter is cancelled before or during target readiness
- **THEN** the body runs at most once, its existing release callback runs exactly once, and pending tickets drain without altering the target
