## ADDED Requirements

### Requirement: Authenticate the seeded conditional observation

An opt-in Win64 scoped conditional SHALL consume its right-hand Task once, publish one real observer and acknowledge that transfer before its driver releases or cancels the first Task.

#### Scenario: Scoped selection

- **WHEN** the first operand settles
- **THEN** its immutable checked projection chooses exactly one waiter, the other gate stays unobserved, and the selected path alone may converge

#### Scenario: Refused or failed transfer

- **WHEN** the scope cannot publish or the worker cannot reach the first marker
- **THEN** the dedicated receiver wakes without fabricated success, a committed observation and actual acknowledgement are preserved and unrelated tasks are not cancelled

#### Scenario: Wrong identity

- **WHEN** a stale worker, seed, mask, capture or orientation is offered
- **THEN** compilation, admission or rearm rejects the mismatch before authorizing an unrelated waiter
