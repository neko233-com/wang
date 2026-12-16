## ADDED Requirements

### Requirement: CSV exact bounded byte-window writer

The Wang CSV byte writer MUST validate row, column and exact output-byte budgets and strict UTF-8 before emitting quoted fields, doubled quotes and CRLF. Its destination API MUST validate geometry and write only the admitted window; failure returns no output and MUST NOT alter any destination bytes. Existing CSV imports and parsing behavior MUST remain unchanged.

#### Scenario: Wire length counts actual Unicode bytes

- **GIVEN** fields with a multibyte delimiter, non-ASCII text, quotes or embedded CR/LF
- **WHEN** a batch fits its declared byte budget
- **THEN** the writer emits exact UTF-8 and counts doubled quotes and CRLF against that budget

#### Scenario: A late refusal does not publish an earlier row

- **GIVEN** a prefilled destination and an oversized or malformed field after otherwise valid rows
- **WHEN** writing the batch is requested
- **THEN** it returns a failure with zero written bytes and the full destination remains unchanged
