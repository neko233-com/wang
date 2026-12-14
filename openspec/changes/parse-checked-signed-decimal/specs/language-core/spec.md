## ADDED Requirements

### Requirement: Strict signed decimal text conversion parity

Signed decimal methods and builtins MUST evaluate the original operand
once, trim Unicode White_Space at the boundaries, require a nonempty
ASCII decimal with optional ASCII sign, and enforce the signed width.
Native and VM MUST accept the signed minima and reject invalid inputs.

#### Scenario: Exact signed limits
- **WHEN** both widths parse their minimum and maximum values with Unicode edge whitespace
- **THEN** VM and native return the same exact int32 or int64

#### Scenario: No permissive prefix or overflow
- **WHEN** the input has a bad suffix, a literal NUL, a missing digit, or an out-of-range magnitude
- **THEN** ordinary execution fails rather than returning a prefix or wrapped value
