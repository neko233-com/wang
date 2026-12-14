## ADDED Requirements

### Requirement: Ordered binary operands and assignment destinations
Both wang2cpp and Cranelift MUST preserve VM evaluation order and respect resolved module global slots without treating module aliases as object receivers.

#### Scenario: Side effects and short circuiting
- **WHEN** a binary expression calls two functions that mutate the same global
- **THEN** the left result is captured before evaluating the right; a short-circuited boolean expression never calls the skipped operand

#### Scenario: Compound field or index assignment
- **WHEN** executing `base()[index()] += rhs()`
- **THEN** read the old value through base and index, evaluate rhs once, then resolve base and index again in that order for the write; plain assignment only performs the latter two stages

#### Scenario: Imported mutable variable
- **WHEN** an import alias qualifies a public mutable global in a read, assignment or compound assignment
- **THEN** use the checker-resolved module slot, even when a local variable has the same name as that global
