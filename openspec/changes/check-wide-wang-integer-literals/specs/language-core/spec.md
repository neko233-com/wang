## ADDED Requirements

### Requirement: Checked full-width integer literals

Integer source magnitudes up to uint64::MAX MUST be decoded losslessly. A positive magnitude above int64::MAX MUST require a checked uint64 context. Bare untyped integers retain signed defaults. Unary minus of exactly 9223372036854775808 MUST express int64::MIN. Both execution paths MUST use the checked integer bits.

#### Scenario: Checked uint64

- **WHEN** a high decimal, hexadecimal or binary magnitude has a checked uint64 context
- **THEN** VM and Cranelift use the same value without signed overflow or floating conversion.

#### Scenario: Signed minimum

- **WHEN** the source uses `-9223372036854775808`
- **THEN** it denotes int64::MIN and participates in ordinary checked signed arithmetic.

#### Scenario: Invalid integer magnitude

- **WHEN** an integer exceeds uint64::MAX, or a high positive magnitude lacks uint64 context
- **THEN** checking reports an integer range diagnostic at the source instead of inferring uint64 or truncating the value.
