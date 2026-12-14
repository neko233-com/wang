## ADDED Requirements

### Requirement: String Trim uses Unicode White_Space across backends

VM and native String.Trim MUST remove only the leading and trailing Unicode 17.0 White_Space scalars, independent of locale. It MUST preserve all interior bytes and other boundary scalars, including NUL, zero-width space and U+FEFF. An empty or all-White_Space string MUST yield an empty string.

#### Scenario: Trim Unicode boundaries without rewriting the payload

- **WHEN** a string starts and ends with Unicode White_Space and contains combining scalars or embedded NUL
- **THEN** VM and Cranelift trim the same boundaries and preserve the exact UTF-8 payload
