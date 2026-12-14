## ADDED Requirements

### Requirement: Empty string replacement parity
Cranelift native MUST follow the interpreter for string.Replace with an empty search string: insert the replacement at both ends and between Unicode scalars without a second pass over inserted text.

#### Scenario: Supplementary character and empty source
- **WHEN** replacing the empty string with ":" in "中🙂" or in an empty string
- **THEN** the results are ":中:🙂:" and ":", respectively.
