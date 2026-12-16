## ADDED Requirements

### Requirement: Bounded UTF-8 quote output

JSONWire MUST validate a bounded raw UTF-8 window and calculate its exact expanded JSON quote length before output. It MUST escape quote, backslash and control bytes without Unicode normalization. A caller-owned output write MUST preserve all destination bytes on failure and write only the admitted span on success, including when input and output alias.

#### Scenario: Escaping is exact

- **GIVEN** raw Unicode bytes containing quotes, backslash and controls
- **WHEN** quoting satisfies its input, output and destination limits
- **THEN** the emitted literal decodes to the original bytes and unused destination bytes stay unchanged

### Requirement: Compact without changing tokens

JSONWire MUST validate one JSON value under existing input, depth and token limits before compaction. It MUST remove only whitespace outside tokens, preserving every original token and order, including numeric spellings, escaped strings and repeated keys. An output-limit or validation failure MUST return no partial bytes.

#### Scenario: Duplicate occurrences are not collapsed

- **GIVEN** valid framed JSON with repeated member names and noncanonical numeric or string spellings
- **WHEN** bounded compaction runs
- **THEN** only insignificant whitespace is removed and no DOM key policy is applied
