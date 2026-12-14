## ADDED Requirements

### Requirement: Explicit inline Result propagation at a local binding

`Result.Try(input)` MUST be the entire initializer of an ordinary synchronous local binding. It MUST evaluate one inline Result operand once, bind its exact Ok payload on success, or return its Err payload in the enclosing Result layout after ordinary cleanup. The Err types MUST be identical.

#### Scenario: A different success layout
- **WHEN** the input Result and enclosing Result have different Ok widths but the same Err type
- **THEN** the failure is returned with the enclosing discriminator and its original scalar payload; later statements do not execute.

#### Scenario: A successful local binding
- **WHEN** the operand is Ok
- **THEN** its typed scalar initializes the local and execution continues with normal assignment and scope rules.

#### Scenario: Unsupported positions and boundaries
- **WHEN** the operation is nested in a general expression, the synchronous return or input shape is incompatible, or a scoped task cannot prove the return edge
- **THEN** checking rejects the operation rather than inserting a conversion, panic or special task cleanup.
