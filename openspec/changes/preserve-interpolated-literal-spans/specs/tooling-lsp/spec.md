## ADDED Requirements

### Requirement: Preserve complete literal token ranges during formatting
The shared formatter MUST preserve the original bytes of an ordinary, interpolated, raw or byte literal token, including embedded delimiters, UTF-8 content and line-boundary whitespace. Only tokens accepted by the current lexer and parser form the CLI formatting contract.

#### Scenario: A multiline literal is nested in an interpolation
- **WHEN** a valid outer string contains a multiline ordinary or raw literal with spaces on both sides of LF or CRLF
- **THEN** both formatting passes MUST preserve the literal content and program output; ordinary outer indentation MUST still be corrected on the first pass
- **AND** check-only MUST report pending changes without writing and succeed once the file reaches its fixed point

#### Scenario: Code resumes after a multiline literal
- **WHEN** a token closes before further code on its final line
- **THEN** delimiters belonging to comments and literal content MUST NOT change the indentation of following code, while genuine braces after the token MUST still count

#### Scenario: A malformed literal has only recovered boundaries
- **WHEN** the lexer cannot determine valid literal boundaries
- **THEN** an unvalidated formatting request MUST leave that buffer unchanged and the CLI MUST retain its existing invalid-source refusal without writing
