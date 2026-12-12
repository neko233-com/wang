## ADDED Requirements
### Requirement: Long native string replacement
For a nonempty needle, string.Replace SHALL replace non-overlapping matches without mutating its input or limiting its result to 4096 bytes.
#### Scenario: Long source edit
- **WHEN** a program replaces source text spanning multiple pages with shorter, longer or equal text
- **THEN** native execution returns the same complete string as the interpreter, including unchanged spans and UTF-8 bytes
