## ADDED Requirements

### Requirement: Editor UTF-16 offsets respect scalar boundaries

The single-buffer editor query MUST reject a UTF-16 offset between the two code units of one Unicode scalar before symbol lookup or rename validation. Valid offsets and returned symbol offsets MUST retain their absolute UTF-16 coordinates in the original buffer.

#### Scenario: Astral identifier after mixed-width text

- **GIVEN** a buffer with a BOM, BMP and astral text, CRLF, and an identifier containing an astral scalar
- **WHEN** the user queries a valid offset on either side of that scalar
- **THEN** the symbol retains its original declaration and use offsets
- **AND** querying or validating a rename at the surrogate midpoint is refused
