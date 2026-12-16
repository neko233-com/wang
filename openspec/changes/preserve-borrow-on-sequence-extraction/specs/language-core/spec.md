## ADDED Requirements

### Requirement: Sequence removal preserves tracked borrowed elements

In checked ownership mode, resolved Array or List Pop and Remove MUST preserve a tracked borrow when the extracted element may alias input storage. A write through or escape of the extracted borrow MUST be rejected. A fresh shell remains writable; independently owned elements, copied primitives, and same-named user methods MUST retain their existing behavior.

#### Scenario: A writable shell does not confer element ownership
- **GIVEN** a fresh Array or List containing a tracked borrowed element
- **WHEN** the program removes it and writes through or returns the resulting alias
- **THEN** the ownership checker reports the exact write or escape site

#### Scenario: Removing and reading the element does not itself escape
- **GIVEN** a writable fresh shell
- **WHEN** the program removes its element, reads a scalar and returns the scalar
- **THEN** the ownership checker permits the shell update and the nonescaping read
