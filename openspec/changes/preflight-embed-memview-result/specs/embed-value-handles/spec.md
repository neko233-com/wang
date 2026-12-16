## ADDED Requirements

### Requirement: Refuse requested declared MemView results before execution

Embed ABI v1 MUST reject an exact declared `memview` result with `UnsupportedValue` before executing the body or writing output. Eval with an output MUST also refuse before installation or initialization; a null eval output still discards. Direct call MUST preserve its existing lookup, argument-validation and null-output precedence. This does not add a view carrier.

#### Scenario: Refuse a requested eval result before replacing the installed program

- **WHEN** checked source declares an exact memview main result and eval has an output
- **THEN** the old program and scalar state remain available, no initializer, main or host callback runs, and no handle or output value changes.

#### Scenario: Discard path and call validation remain distinct

- **WHEN** eval discards the same result with a null output
- **THEN** the body runs without publishing a view.
- **WHEN** the installed function is called through the public ABI
- **THEN** existing argument or null-output failures take precedence, while a valid output-bearing call fails before any body effect.
