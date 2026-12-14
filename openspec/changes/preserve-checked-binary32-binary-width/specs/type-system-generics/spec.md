## ADDED Requirements

### Requirement: Checked binary32 scalar arithmetic

Checked scalar binary32 `+`, `-`, `*` and `/` MUST execute in binary32 before a wider consumer sees the result. Operands are evaluated once in source order. Existing literal context and mixed binary32/binary64 promotion stay unchanged. Operators MUST NOT fuse or reassociate the checked operation tree.

#### Scenario: Explicitly typed narrow producers and a wide consumer
- **WHEN** the two operands independently have type float32 and the result is returned, passed, bound or used by a wider arithmetic operation
- **THEN** the consumer receives the already rounded binary32 result widened to binary64. An operation with a true binary64 operand still runs in binary64.

#### Scenario: Per-operation rounding and exact edge values
- **WHEN** typed binary32 expressions multiply and then add, or encounter a binary32 subnormal, signed zero, overflow or NaN
- **THEN** operators round separately, respect IEEE signed zero and overflow, and keep existing canonical NaN bit observation.

#### Scenario: Existing contextual literals
- **WHEN** the surrounding type assigns a type to an untyped numeric literal
- **THEN** this does not change existing literal inference or add a new promotion rule for unsized results.
