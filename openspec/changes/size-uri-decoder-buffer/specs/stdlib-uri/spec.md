## ADDED Requirements

### Requirement: Bounded URI component materialization

The URI decoder MUST check complete percent escape syntax within the selected component before allocating one exact-size decoded byte buffer and MUST validate UTF-8 before returning immutable text. A malformed escape takes precedence over invalid UTF-8 in that component. Forms retain pair-budget, key-before-value and input-order checks and return no pairs on failure.

#### Scenario: Separators never complete an escape

- **WHEN** a form value ends with an incomplete escape before a raw pair separator
- **THEN** decoding reports `bad_escape` and returns no pairs

#### Scenario: Mixed UTF-8 and escaped bytes

- **WHEN** a component contains raw Unicode text, escaped NUL or BOM, a percent-encoded plus and a percent-encoded percent
- **THEN** it preserves the decoded bytes as immutable text, does not consume adjacent components and does not decode any escape twice

#### Scenario: Component syntax before its decoded UTF-8

- **WHEN** one component contains both an invalid decoded UTF-8 octet and a malformed escape
- **THEN** it reports `bad_escape` and returns no partially decoded text
