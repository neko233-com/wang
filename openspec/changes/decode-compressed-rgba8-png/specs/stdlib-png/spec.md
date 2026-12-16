## ADDED Requirements

### Requirement: PNG opt-in bounded compressed RGBA8

The Wang compressed API MUST share existing container validation, accept one bounded zlib stream across adjacent IDATs, and require the exact filtered byte count before reconstruction. It MUST reserve work for framing, decoding, filtering and materialization, and return no partial image on failure. The stored-only API and its diagnostics MUST remain unchanged.

#### Scenario: Compressed and stored callers retain separate contracts

- **GIVEN** a valid fixed or dynamic DEFLATE PNG using the restricted RGBA8 chunk profile
- **WHEN** the explicit compressed API decodes it with sufficient budgets
- **THEN** it returns exact packed pixels and the stored-only API still refuses compressed blocks

#### Scenario: Filter and length failures are atomic

- **GIVEN** an invalid selector, a short or overlong filtered stream, bad integrity, or an exhausted work cap
- **WHEN** the compressed API decodes the image
- **THEN** the failure returns zero pixel bytes and no fallback result
