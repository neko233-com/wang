## ADDED Requirements

### Requirement: Fixed-width integer negation in the checked register graph

When checked integer negation has matching operand, operation and result lanes, the shared register lowerer MAY use typed zero minus the operand. It MUST evaluate the operand once and preserve the lane's wrapping result, including signed minimum and unsigned zero. This path MUST NOT introduce any implicit width or sign conversion or change literal checking.

#### Scenario: A successfully checked narrow operand wraps in its own lane
- **GIVEN** a runtime integer operand in an exact checked lane
- **WHEN** it is negated through the checked register graph
- **THEN** the operand is evaluated once and the result has the same lane and wrapped value

#### Scenario: Literal errors are not converted into unsigned arithmetic
- **GIVEN** a negative literal that is out of range for the expected unsigned type
- **WHEN** the source is checked
- **THEN** the ordinary literal range diagnostic is unchanged
