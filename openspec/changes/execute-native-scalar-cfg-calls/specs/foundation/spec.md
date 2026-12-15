## ADDED Requirements

### Requirement: Same-module scalar calls in the shared native graph

Default self-linked Win64 code with plugins off SHALL consume checked same-module direct scalar calls from an eligible forward graph. Argument and return slots SHALL retain their original bool or exact integer types and native ABI. Synchronous native test helpers SHALL check the existing failure status before using a result. Unproved targets, bodies or modes SHALL keep structured lowering before emission.

#### Scenario: The graph invokes an ordinary checked scalar target

- **WHEN** the checked graph reaches a same-module call with a uniquely declared native target and matching scalar ABI
- **THEN** it passes each already evaluated argument once in checked order and receives the ordinary result
- **AND** a target whose body requires structured lowering keeps its existing body.

#### Scenario: The native case status signals failure after a scalar call

- **WHEN** an eligible native-test helper reaches a call with an existing failure indication
- **THEN** the helper takes the existing checked test exit without using the placeholder result or evaluating the next operand
- **AND** the annotated case entry keeps its existing failure protocol.

#### Scenario: A scalar call graph is outside the native slice

- **WHEN** a graph reaches an imported call, needs a loop or conversion or belongs to an unsupported execution mode
- **THEN** native lowering uses its ordinary fallback before emitting graph instructions.
