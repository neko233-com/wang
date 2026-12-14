## ADDED Requirements

### Requirement: Authenticated seed and scoped selection

The isolated compiler SHALL bind a scoped conditional wait to a unique observer exchange and its ordered lexical effects. Neither the captured tasks nor the published observer SHALL convey the scope's admission authority.

#### Scenario: Parent exchanges a seed for an observer

- **WHEN** the independent right gate is sent on the private transport
- **THEN** only the certified parent SHALL consume the seed, admit its own child and publish that observer before acknowledging the exchange.
- **AND** the root SHALL receive the acknowledgement before reading the observer.

#### Scenario: A selected gate races cancellation

- **WHEN** the first delivery projects to Ready or a non-Ready terminal cause
- **THEN** the worker SHALL enter only the selected true or false arm respectively, preserve cancellation priority, and converge at most once.
- **AND** the independent nonselected task SHALL remain pending until explicitly released.

#### Scenario: A stale owner or missing effect would strand the root

- **WHEN** a certified identity, trigger, handoff or required effect cannot be proved or delivered
- **THEN** the operation SHALL fail closed without manufacturing a delivery, losing a committed observer, or waiting indefinitely on a signal that cannot occur.
