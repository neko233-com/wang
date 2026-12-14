## ADDED Requirements

### Requirement: Private typed async source archive fence

An archive writer and reader SHALL use the same mandatory ABI for their
compiler's async semantics. A reader MUST NOT infer a different mode from
the packaged source, or parse or install a mismatched Wang program.

#### Scenario: Current default archive

- **WHEN** an ordinary compiler writes a source archive or reads a valid ABI 2 archive without extra async metadata
- **THEN** the archive remains ABI 2 and requires no new metadata

#### Scenario: Incompatible or absent ABI

- **WHEN** a default reader receives ABI 3, a private typed reader receives ABI 2, or either receives a missing or unknown ABI
- **THEN** the reader rejects the header before interpreting even a malformed Wang source or installing the package

#### Scenario: Matching typed source

- **WHEN** a typed reader receives an ABI 3 archive containing an ordinary child start and nominal outcome match
- **THEN** it reconstructs the start, await and case bindings from the archive source and rejects missing cases and payloads on unit cases

#### Scenario: A Unit await captures a task in the private typed archive

- **WHEN** the same ABI 3 archive is opened again with a renamed Task parameter and preceding expressions changed
- **THEN** the reader MUST bind the single Unit wait to slot zero and the current executable operand, preserve the channel and retained Arc captures, and reconstruct the three payload-free outcome cases
- **AND** a Ready payload on that Unit wait MUST fail source rechecking before installation; it cannot reuse a prior successful plan
