## ADDED Requirements

### Requirement: Checked Boolean operators admit actual retained values at Join

In a checked Windows x64 MSVC `if` or `while` condition the VM SHALL follow
Bool negation and Bool equality or inequality to a reached ordinary Join.
It SHALL share one bounded scan for the Task, lexical roots and actual
pending operands, after evaluating the Task and before waiting.
Skipped terms SHALL remain unevaluated. A raw view SHALL yield
`E_VIEW_ASYNC`; an unproved graph SHALL yield `E_VIEW_ASYNC_UNPROVEN`.

#### Scenario: A host returns a different value in the earlier Bool operand

- **WHEN** actual left operands remain alive during an eager right operand,
  and one is a raw view returned by a local Rust host binding declared Bool
- **THEN** admission refuses at the reached Join after its Task operand
  without entering the enclosing body

#### Scenario: Safe eager operations and skipped terms retain their semantics

- **WHEN** the pending values are safe, or the selected short circuit skips
  the wrapped Join
- **THEN** eager operands and normal equality preserve source evaluation
  order, and a skipped expression has no operand or waiting effects
