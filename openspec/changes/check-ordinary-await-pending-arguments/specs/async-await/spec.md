## ADDED Requirements

### Requirement: Ordinary Join admits exact pending Wang call arguments

The Windows x64 MSVC VM SHALL check the actual earlier arguments, lexical roots,
and evaluated Task in one bounded value graph for the admitted checked ordinary
Wang free-call shape. It SHALL NOT re-evaluate preserved values. Before Join
lookup, evaluation of any later argument, or dispatch, it SHALL refuse raw views
with `E_VIEW_ASYNC` and unproved value graphs with `E_VIEW_ASYNC_UNPROVEN`.

#### Scenario: The Join is in the admitted direct call shape

- **WHEN** one non-first immediate argument is an ordinary Join and the free
  call forms the entire local initializer, expression statement, or return value
- **THEN** this check applies only to that caller frame and its current
  argument prefix, not to specialized or extern calls, ownership-taking or
  mutable parameters, synchronous same-stack await, or other executors

#### Scenario: An unnamed earlier argument owns a container referencing a raw view

- **WHEN** the earlier arguments have been evaluated and a mutable class
  reachable only through one of those actual arguments contains a raw byte view
- **THEN** the ordinary Join refuses after evaluating the Task once, without
  evaluating the suffix or invoking the outer function

#### Scenario: Independent bytes and unrelated erased scalars stay usable

- **WHEN** the pending arguments contain copied bytes or opaque safe scalar
  values and the rest of the frame is admitted
- **THEN** execution continues in the original evaluation order after the Join
