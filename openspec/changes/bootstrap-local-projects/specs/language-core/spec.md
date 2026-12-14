## ADDED Requirements

### Requirement: Native UTF-8 string ordering
Freestanding Windows native comparisons SHALL order strings lexicographically by unsigned UTF-8 bytes and then length, including embedded zero bytes, like the interpreter and hosted runtime.

#### Scenario: Comparing multilingual strings
- **WHEN** a native program compares "本" with "z", a prefix with a longer string, and two strings differing after an embedded zero
- **THEN** all three comparisons agree with the interpreter
