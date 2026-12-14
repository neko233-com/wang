## ADDED Requirements

### Requirement: Bounded checked scalar specialization forwarding

A supported marked free template MAY return one direct call to another
marked free template in the same module using unchanged parameter types.
Every concrete caller MUST resolve that callee as the same checked scalar
instance vector under its qualified identity. Cycles, unproved calls, more
than 16 edges, and more than 64 distinct instances MUST be rejected rather
than reverting to an erased call. Existing method restrictions remain.

#### Scenario: The concrete callee is checked once and used on both backends
- **GIVEN** an acyclic marked scalar forwarding chain with repeated direct uses of the same helper type
- **WHEN** the checker specializes those calls
- **THEN** the helper has one concrete checked identity per type and both backends use its real result

#### Scenario: Graph and concrete budgets fail closed
- **GIVEN** a cycle, an unproved forwarding site, or a chain or distinct instance count beyond its limit
- **WHEN** checking the marked declarations or creating concrete bodies
- **THEN** an explicit E_GENERIC diagnostic is reported without emitting an erased path
