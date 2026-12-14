## ADDED Requirements

### Requirement: One captured Unit plan with a checked return closure

The isolated typed compiler SHALL accept only a single Task dependency in slot zero and the bounded initialized captures described by the Unit frame. It SHALL prove the terminal projection and all executable tails and synchronous helper edges before starting work. Discarding a captured Unit observer in main MUST NOT detach the work from root drain.

#### Scenario: Helper failure after acquiring a local owner

- **WHEN** a Unit observer clones its captured integer Arc and a synchronous arithmetic helper fails
- **THEN** the helper SHALL participate in checked failure propagation, no success observation SHALL be emitted, and both local and captured ownership SHALL be released before terminal publication.

#### Scenario: Capacity rejection and discarded observer

- **WHEN** 256 observers are parked on the same Task, another observer is rejected, the parked frames are cancelled and main starts one final unobserved worker
- **THEN** rejection SHALL leave owner counts unchanged, cancellation SHALL recover admission, and process exit SHALL drain the final observer.

#### Scenario: Prohibited substitutions

- **WHEN** the worker adds a second target, changes a nominal pattern, exposes the delivery beyond the checked match, computes an unproved capture, blocks in a tail branch or starts a nested legacy continuation
- **THEN** checking SHALL fail rather than omit that path from the cleanup proof or fall back to an inline call.
