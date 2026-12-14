## ADDED Requirements

### Requirement: Inline Result of signed 32-bit integers
`Result<int32, int32>` MUST preserve an explicit success or recoverable error tag and the complete signed payload in a single inline value. `Result.Ok(int32)` and `Result.Err(int32)` MUST evaluate their payload once. Locals and ordinary Wang calls may transfer it by value; global, erased, cross-thread and foreign representations are unsupported.

#### Scenario: Signed extremes are data, not sentinels
- **WHEN** Ok or Err contains zero, the minimum or maximum signed 32-bit value
- **THEN** the VM and native execution preserve the selected branch and recover the supplied signed value without boxing.

#### Scenario: Exhaustive Result arms
- **WHEN** a match sees Ok or Err
- **THEN** it checks both variants for exhaustiveness and exposes only the matched payload in that arm. Guards do not add coverage; a payload binding cannot shadow a visible local or parameter.

#### Scenario: Existing Optional convention
- **WHEN** Option and Result are both used
- **THEN** each uses the same tag-above-payload convention and Option still distinguishes None, Some(false), and Some(true).
