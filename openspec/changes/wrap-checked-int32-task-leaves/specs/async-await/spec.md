## ADDED Requirements

### Requirement: Signed wrapping in checked Int32 task leaves

An admitted checked Int32 task leaf MUST wrap each unary negation, addition, subtraction and multiplication to signed 32 bits before its result is consumed. The proof MUST accept only the immutable parameter and exact Int32 literals under the existing eight-level and 31-node limits, and MUST require exact wrapped bits for folded expressions. These rules MUST NOT broaden ordinary task, root, or capture semantics.

#### Scenario: Return signed boundary arithmetic

- **GIVEN** an admitted worker on the checked source VM or existing sealed Win64 route
- **WHEN** the captured value is 2147483647 and the worker returns its parameter plus one, or the capture is -2147483648 and the worker returns its negation
- **THEN** the awaited Int32 is -2147483648 in either case

#### Scenario: Do not infer a wider or effectful leaf

- **WHEN** the return expression contains a cast, another function call, division, or an expression outside the bounded checked shape
- **THEN** the checker refuses the leaf rather than admitting it by its apparent folded result
