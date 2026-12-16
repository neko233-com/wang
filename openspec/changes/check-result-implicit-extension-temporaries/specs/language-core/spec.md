## ADDED Requirements

### Requirement: Checked Result temporary cleanup for a private implicit extension

Result.Try MAY borrow fresh integer Rc or Arc operands through a resolved private implicit Wang extension only with the strict scalar Result observer proof. The receiver MUST be operand zero; all operands and the result MUST retain exact checked types. Only proved fresh operands MUST be cleaned up before either propagation edge. Unproved methods, annotations, retention and forwarding remain excluded.

#### Scenario: Only proven fresh operands are cleaned up
- **GIVEN** a resolved private observer with a fresh receiver or argument and an existing borrowed handle
- **WHEN** the call returns Ok or Err to Result.Try
- **THEN** temporary owners are released before either edge and the borrowed handle survives

#### Scenario: No cleanup proof is inferred from a shared name
- **GIVEN** a matching written method name with a different checked target or an opaque observer
- **WHEN** a fresh strong operand is considered for Result.Try
- **THEN** the existing checked restrictions do not admit an extension cleanup plan
