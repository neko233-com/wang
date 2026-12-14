## ADDED Requirements

### Requirement: EH2 simultaneous strings at the embedding boundary

Wang Embed MUST preserve all sized UTF-8 strings in a single result group or callback for their respective documented lifetimes. Host and Wang values MUST preserve interior NUL bytes and empty strings. The ABI version and the ownership rules for engine-local handles SHALL remain unchanged.

#### Scenario: One iterator call yields two strings
- **WHEN** a successful iteration returns a sequence ordinal, map key or object field together with a string item
- **THEN** the host MUST be able to read both complete outputs in either order until the next call on that engine, including across operations on a different engine

#### Scenario: End of iteration
- **WHEN** the cursor reaches the end of the container
- **THEN** the call SHALL return the existing invalid status without advancing the cursor or overwriting the caller's key or value slots

#### Scenario: A callback receives multiple strings and returns one
- **WHEN** a registered native callback receives several sized strings, with or without intervening scalar arguments
- **THEN** all arguments SHALL remain readable throughout that callback and an echoed string MUST be copied before returning to Wang
- **AND** a rejected callback SHALL preserve the existing runtime error behavior without publishing a result
