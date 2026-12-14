## ADDED Requirements

### Requirement: Exact-width unsigned register execution

Eligible synchronous Wang scalar helpers SHALL execute same-width uint8, uint16, uint32 and uint64 binary arithmetic and comparisons in the verified private register tier. Arithmetic SHALL retain its checked width and existing wrap/trap contract. Each register's semantic type and canonical word SHALL be preserved across every typed call and return; uint64 comparisons and arithmetic SHALL use all word bits as unsigned.

#### Scenario: Words at each unsigned width

- **WHEN** a helper performs same-width unsigned operations and returns their values
- **THEN** source, rechecked archive and native execution agree on exact wrap, division, remainder and ordering, including a uint64 value above int64 maximum.

#### Scenario: Unsigned trap after an effect

- **WHEN** a preceding operand has an effect and a later unsigned operation divides by zero
- **THEN** the effect occurs once, later operands do not execute, and the error is not retried.

#### Scenario: Unsupported conversion or invalid word

- **WHEN** checked source needs an unproved conversion or a host supplies a noncanonical register ingress word
- **THEN** the private register frame is not entered.
- **AND WHEN** a malformed private program disagrees with its checked width, value kind or constant carrier
- **THEN** it is not verified.
