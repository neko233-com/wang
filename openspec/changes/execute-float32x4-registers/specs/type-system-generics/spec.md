## ADDED Requirements

### Requirement: Checked binary32 vector registers

A `float32x4` value MUST have four binary32 lanes and be distinct from `int32x4` and scalar types. Checked construction, addition and multiplication MUST round lane-wise in binary32, without implicit fusion. Extraction MUST use a checked literal index from 0 through 3. Initially only local values and direct synchronous typed calls are supported.

#### Scenario: Checked vector execution

- **WHEN** the same checked program constructs float32x4 values, adds or multiplies them, and extracts a lane
- **THEN** VM and Cranelift execute the same typed operation and observe the same binary32 lane semantics.

#### Scenario: Incompatible input or escape

- **WHEN** a program supplies the wrong vector kind, a nonliteral or out-of-range lane, or an unsupported storage or conversion
- **THEN** the checker rejects it rather than using a private carrier, a boxed slot or an implicit scalar path.
