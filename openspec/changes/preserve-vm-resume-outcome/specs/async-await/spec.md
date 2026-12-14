## ADDED Requirements

### Requirement: Preserve VM resume outcomes until Join consumes them

For a checked resumable Task Join the native-hosted interpreter SHALL deliver
the target's frozen Completed, Cancelled or Failed status through its existing
ready queue. A refused dependency cycle SHALL remain distinct from a target
terminal status. The existing Join expression SHALL return true only for
Completed and SHALL NOT deliver the result to a cancelled waiter.

#### Scenario: Ready and dormant registration agree

- **WHEN** a target completes before registration or after a waiter parks
- **THEN** both paths queue the same exact target outcome once and only the checked Join expression converts it to a boolean

#### Scenario: Descendants delay and determine publication

- **WHEN** the target body returns before a child drains
- **THEN** no terminal result is delivered while the child is running, and child failure outranks cancellation at publication

#### Scenario: Ancestor is not failed by a rejected Join

- **WHEN** a continuation chooses its own pending ancestor as a Join target
- **THEN** the VM queues a refused-cycle result without waiting on or completing the ancestor and Join returns false

#### Scenario: Waiter cancellation is not a target result

- **WHEN** cancellation reaches a dormant or queued waiter before it consumes its checked Join
- **THEN** its remaining work is suppressed and the target's state is unaffected
