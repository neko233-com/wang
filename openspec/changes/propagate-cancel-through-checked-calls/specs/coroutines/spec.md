## ADDED Requirements

### Requirement: R15-checked-call-cancel-return — Cancellation through checked Wang calls

A direct checked Wang call in a `Task.LaunchFallible` closure MUST observe the caller's task cancellation before consuming any placeholder value returned after callee cleanup. Remaining argument evaluation and user calls MUST NOT run in that cancelled frame. A boolean false returned in a live caller MUST remain a normal value.

#### Scenario: Cancellation interrupts a later argument
- **GIVEN** a preceding operand staged a checked take of a class slot
- **WHEN** a Wang helper for the next operand is interrupted during a channel receive
- **THEN** the caller cleans up without evaluating further arguments or invoking the consumer
