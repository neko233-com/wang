## ADDED Requirements

### Requirement: Quote-free one-shot CSV ownership and error order

Quote-free one-shot CSV parsing MUST retain the same fields, scalar limits, first failure code and location as the streaming grammar and MUST NOT expose a partial batch or require Bytes. Leading BOM and CR/LF/CRLF behavior are unchanged. The one-shot path may materialize complete fields directly without changing public streaming Reader state or exposing a borrowed view.

#### Scenario: Canonical record width before a later extra column

- **WHEN** an unquoted row would exceed its scalar budget at the same delimiter that opens a disallowed column
- **THEN** the one-shot parser reports record_too_long at the existing field and returns no rows

#### Scenario: Unquoted Unicode with Bytes denied

- **WHEN** Bytes is denied and an unquoted row has a supplementary scalar, a combining mark or embedded NUL
- **THEN** the returned immutable field strings retain their contents and their limits use Unicode scalars, not UTF-8 bytes
