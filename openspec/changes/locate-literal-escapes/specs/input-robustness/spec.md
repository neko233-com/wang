## ADDED Requirements

### Requirement: Invalid escape source location

The lexer MUST report each invalid escape in ordinary and byte strings using the half-open original UTF-8 byte range from its backslash through the last scalar consumed for that escape. A missing delimiter MUST NOT consume the following scalar for the diagnostic. This applies inside interpolation slices as well. Valid escapes, raw text, full token bounds, recovery and diagnostic messages remain unchanged.

#### Scenario: A non-ASCII escape follows a multibyte prefix

- **WHEN** a string or byte string contains valid text followed by a backslash and an unsupported non-ASCII escape
- **THEN** the error covers only those two scalars and the diagnostic's line and columns refer to the original source.

#### Scenario: The selected source range ends after a backslash

- **WHEN** lexing a bounded literal whose final selected scalar is a backslash
- **THEN** the lexer reports one unterminated escape covering only that backslash, without reading the next scalar outside the range.

#### Scenario: Accepted literals

- **WHEN** a valid Unicode escape occurs in either literal mode or an escape-like sequence occurs in raw text
- **THEN** both ordinary and byte literals decode the scalar, and raw text stays literal.
