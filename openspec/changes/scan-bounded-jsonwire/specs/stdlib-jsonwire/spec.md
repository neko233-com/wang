## ADDED Requirements

### Requirement: Bounded original JSON token spans

The Wang scanner MUST admit exactly one UTF-8 JSON value within explicit input, token and depth budgets, with a hard maximum of 256 containers. It MUST preserve punctuation, repeated object names and numeric spellings in source order via offsets into an owned copy. It MUST reject invalid UTF-8, BOMs, unpaired escaped surrogates and malformed syntax without publishing staged tokens or bytes.

#### Scenario: Duplicate names and large numbers are not normalized

- **GIVEN** a valid JSON object with repeated names and an out-of-Int64 or fractional number spelling
- **WHEN** the bounded wire scanner reads it
- **THEN** every key occurrence and exact number lexeme remains visible in the token stream; the scanner does not assign duplicate-name semantics

### Requirement: Exact signed integer window

The separate Int64 parser MUST validate the exact input window without trusting supplied token metadata. It MUST accept only a complete signed decimal integer spelling within the Int64 range, without recoding through a float, while refusing malformed, fractional, overlong and out-of-range input.

#### Scenario: Large signed integers remain exact

- **GIVEN** Int64 endpoint spellings and integers greater than the exact Float64 integer range
- **WHEN** exact integer conversion is requested
- **THEN** the signed values remain exact and out-of-Int64 or noninteger spellings are refused
