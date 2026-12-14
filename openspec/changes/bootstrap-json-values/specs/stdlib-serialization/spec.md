## ADDED Requirements

### Requirement: JSON Unicode, validation and removal parity
On targets that expose these JSON operations, interpreter and Cranelift MUST reject malformed escapes, isolated UTF-16 surrogates, incomplete numbers, trailing input and excessive nesting. It MUST decode Unicode escapes to UTF-8, escape control characters on serialization, preserve the difference between missing keys and explicit null, and implement Json.Remove on paths containing object keys or array positions.

#### Scenario: Escaped key and array removal
- **WHEN** a program reads a string containing a BMP escape and a surrogate pair, removes the preceding null element and looks it up again
- **THEN** the value matches the VM at its new position and no placeholder is substituted.
