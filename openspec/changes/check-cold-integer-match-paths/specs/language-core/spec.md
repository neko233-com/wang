## ADDED Requirements

### Requirement: The cold dependency scan follows proved integer match paths

After checking all arms, the cold initializer scan SHALL omit a dependency
only when the exact checked integer width, signedness and bits prove the
arm cannot run. It SHALL retain dependencies of the subject, reachable
guards and results. An unknown guard SHALL preserve fallthrough, and
unproved subject or pattern identities SHALL retain conservative scanning.
Runtime matching and ordinary type checking SHALL remain unchanged.

#### Scenario: A literal makes a later class read unreachable

- **WHEN** a checked signed or unsigned literal selects a different match arm
- **THEN** a later required global referenced only by the unreachable arm does
  not block cold initialization

#### Scenario: A reachable guard or result reads a later required global

- **WHEN** a selected path or possible guard fallthrough reads an unavailable
  required global
- **THEN** the checker still reports the original located initializer-order error

#### Scenario: A dead arm has the wrong type

- **WHEN** an unreachable arm produces a value incompatible with the checked
  result type
- **THEN** ordinary type checking still refuses the program
