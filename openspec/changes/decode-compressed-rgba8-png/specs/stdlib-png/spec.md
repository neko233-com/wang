## ADDED Requirements

### Requirement: PNG opt-in bounded compressed RGBA8

The opt-in Wang compressed package MUST use an owned checked IDAT snapshot, accept one bounded zlib stream and verify the exact filtered byte count. It MUST bound work for capture, framing, decoding and reconstruction. Failure MUST yield no partial image. Importing legacy `png` MUST NOT acquire a `zlib` dependency or change its existing decode diagnostics.

#### Scenario: Compressed and stored callers retain separate contracts

- **GIVEN** a valid fixed or dynamic DEFLATE PNG using the restricted RGBA8 chunk profile
- **WHEN** the explicit compressed API decodes it with sufficient budgets
- **THEN** it returns exact packed pixels and the stored-only API still refuses compressed blocks

#### Scenario: Filter and length failures are atomic

- **GIVEN** an invalid selector, a short or overlong filtered stream, bad integrity, or an exhausted work cap
- **WHEN** the compressed API decodes the image
- **THEN** the failure returns zero pixel bytes and no fallback result
#### Scenario: A stored-only module ceiling stays effective

- **GIVEN** a manifest that permits the original PNG dependency set and explicitly denies zlib
- **WHEN** loading legacy PNG or attempting to load the opt-in package under a ceiling that omits zlib
- **THEN** legacy PNG remains usable and opt-in loading must independently obtain zlib permission
