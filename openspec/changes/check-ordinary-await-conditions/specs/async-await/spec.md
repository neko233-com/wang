## ADDED Requirements

### Requirement: Checked conditions admit roots only at reached ordinary Joins

The Windows x64 MSVC VM SHALL follow the checked Boolean short-circuit edges
of an entire `if` or `while` condition and admit its actual lexical values
and evaluated Task before a reached ordinary Join. The prefix and Task
operand SHALL execute once in source order. A skipped term SHALL neither
evaluate its Task operand nor check its roots. Admission SHALL reject raw
views as `E_VIEW_ASYNC` and unproved graphs as `E_VIEW_ASYNC_UNPROVEN`.

#### Scenario: A selected operand writes a view through a local alias

- **WHEN** a selected ordinary Join in a branch or loop condition evaluates a
  Task operand that leaves a raw view reachable from a local
- **THEN** the VM rejects before waiting and before entering either the body
  or later Boolean terms

#### Scenario: A stop value skips a raw view without executing the wait

- **WHEN** an AND prefix is false or an OR prefix is true
- **THEN** the VM skips the associated right term even if the lexical graph
  already contains a raw view

#### Scenario: An admitted loop evaluates only its selected wait

- **WHEN** copied bytes are stored instead and the next loop condition stops
  before Join
- **THEN** only the first Task operand executes and the body runs once
