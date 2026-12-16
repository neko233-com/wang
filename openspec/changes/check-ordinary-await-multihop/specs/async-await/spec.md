## ADDED Requirements

### Requirement: Exact forwarding carries the caller roots to an ordinary Join

The Windows x64 MSVC VM SHALL borrow actual caller roots through exact
Task-to-Bool forwarders ending in a checked ordinary Join. Every hop
SHALL keep normal call and operand order. Only the reached Join SHALL
scan caller and callee roots together within one bound, after evaluating
its Task. Raw views yield `E_VIEW_ASYNC`; unproved graphs yield
`E_VIEW_ASYNC_UNPROVEN`. Other same-stack calls retain existing behavior.

#### Scenario: The oldest pending operand is the only raw view carrier

- **WHEN** two exact forwarding calls reach a Task-only Join while their
  oldest caller still holds a raw view in an earlier evaluated argument
- **THEN** the reached Join refuses before waiting, without evaluating the
  oldest caller's suffix or entering its pending call

#### Scenario: A copy or a pure terminal call preserves valid behavior

- **WHEN** the oldest pending argument contains copied bytes or the chain
  ends in a pure ordinary function without a certified Join
- **THEN** copied bytes cross the terminal Join, and the pure call retains
  its existing same-stack evaluation behavior
