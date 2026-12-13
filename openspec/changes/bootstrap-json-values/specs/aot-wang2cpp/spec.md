## ADDED Requirements

### Requirement: Empty string replacement parity
The native and C++ backends MUST follow the interpreter for string.Replace with an empty search string: insert the replacement at both ends and between Unicode scalars without a second pass over inserted text.

#### Scenario: Supplementary character and empty source
- **WHEN** replacing the empty string with ":" in "中🙂" or in an empty string
- **THEN** the results are ":中:🙂:" and ":", respectively.

### Requirement: C++ JSON strings and removal
The C++ backend MUST reject malformed escapes, isolated UTF-16 surrogates, incomplete numbers, trailing input and excessive nesting. It MUST decode Unicode escapes to UTF-8, escape control characters on serialization, preserve the difference between missing keys and explicit null, and implement Json.Remove on paths containing object keys or array positions.

#### Scenario: Escaped key and array removal
- **WHEN** a program reads a string containing a BMP escape and a surrogate pair, removes the preceding null element and looks it up again
- **THEN** the value matches the VM at its new position and no placeholder is substituted.
