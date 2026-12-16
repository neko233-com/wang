## ADDED Requirements

### Requirement: Ordinary Join admits exact pending Wang call arguments

The Windows x64 MSVC VM SHALL check the actual earlier evaluated arguments,
current lexical roots, and evaluated Task within one bounded value graph when an
ordinary Join is a unique non-first immediate argument of a checked ordinary
Wang free call forming the entire local initializer, expression statement, or
return value. Already evaluated arguments and the Task operand SHALL NOT be
re-evaluated. Raw views SHALL cause `E_VIEW_ASYNC`; an unproved graph SHALL
cause `E_VIEW_ASYNC_UNPROVEN`. Refusal precedes Join lookup and all later
argument and callee execution. This requirement does not cover specialized or
extern calls, ownership-taking and mutable parameters, synchronous same-stack
await, other frames, general nested expressions or other executors.

#### Scenario: An unnamed earlier argument owns a container referencing a raw view

- **WHEN** the earlier arguments have been evaluated and a mutable class
  reachable only through one of those actual arguments contains a raw byte view
- **THEN** the ordinary Join refuses after evaluating the Task once, without
  evaluating the suffix or invoking the outer function

#### Scenario: Independent bytes and unrelated erased scalars stay usable

- **WHEN** the pending arguments contain copied bytes or opaque safe scalar
  values and the rest of the frame is admitted
- **THEN** execution continues in the original evaluation order after the Join
