## ADDED Requirements

### Requirement: UTF-8 encoding marker is not Wang source

An ordinary source or script MAY start with one UTF-8 BOM. The lexer MUST skip that marker without shifting absolute byte spans; first-line display columns count source scalars after it. Formatting MUST preserve the original encoding marker. An interior U+FEFF outside text or comments is not a BOM and MUST NOT be silently skipped.

#### Scenario: Windows editor saves Wang source with a UTF-8 BOM

- **WHEN** a source file begins with a UTF-8 BOM and the CLI checks, formats, archives or compiles it
- **THEN** program behavior is unchanged, the format output still has the marker, and diagnostics refer to original file bytes with columns anchored in the visible source
