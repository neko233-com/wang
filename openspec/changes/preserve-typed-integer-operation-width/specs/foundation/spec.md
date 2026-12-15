## ADDED Requirements

### Requirement: Integer arithmetic before a widening consumer

For two independently typed scalar integers of the same signedness, a wider destination MUST NOT widen the binary arithmetic itself. The checked operation MUST use the wider of the operand widths, then widen its completed result for the consumer.

#### Scenario: Typed arithmetic crosses a wider boundary

- **WHEN** a return, binding, argument or enclosing operation consumes an addition, subtraction, multiplication, division or remainder at a wider same-family width
- **THEN** the checked instruction retains the arithmetic width before the outer conversion
- **AND** adding int8 values 127 and 1 and returning int64 gives -128, just as storing the sum in an inferred local first does

#### Scenario: A wider operand or an untyped literal is not a narrow pair

- **WHEN** one operand is explicitly widened or a literal takes an integer type from its context
- **THEN** the existing common-width and literal range rules still apply
- **AND** an implicit narrowing or a signed/unsigned mismatch remains a checker error
