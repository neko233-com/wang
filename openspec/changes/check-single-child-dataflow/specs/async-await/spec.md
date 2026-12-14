## ADDED Requirements

### Requirement: One proved int32 child does not require a fixed consumer template

The isolated typed compiler SHALL identify a single fresh int32 child,
immediate direct await and exhaustive nominal projection by checked
dataflow. It SHALL derive the boundary from the launch ordinal and
preserve separate checked synchronous environments with zero spills.

#### Scenario: Variable synchronous work and no required observation

- **WHEN** a private Unit consumer has an int32 input, optionally the proved int32 channel, zero or more immutable scalar lets, a direct private scalar child started with an int32 local or literal, its immediate await, and the three explicit terminal cases
- **THEN** PC0 owns exactly the prefix and one start, PC1 begins at the await and ends at the end of the body, and a valid empty tail or checked synchronous branch requires no specific output

#### Scenario: A name is used across suspension without storage

- **WHEN** a terminal arm, scalar helper argument, branch condition or nested effect reads a pre-launch local not retained by the frame
- **THEN** checking fails at the offending source span without adding a spill, second launch or synchronous fallback

#### Scenario: The outer terminal pattern cannot exempt its expressions

- **WHEN** a consumer introduces an alias, extra wait, handle escape, unproved call, blocking channel send or non-exhaustive projection
- **THEN** the checker rejects it before installation even in a branch that is not taken by the example input

#### Scenario: Cached and source shapes drift

- **WHEN** an ordered operand, task reference, terminal subject, checked scalar operation, helper or resume interval no longer matches the stored proof
- **THEN** admission fails and no delivered value or alternate dispatch is fabricated
