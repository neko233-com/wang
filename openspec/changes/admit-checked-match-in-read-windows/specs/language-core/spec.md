## ADDED Requirements

### Requirement: Exact scalar match in checked byte-window readers

A checked read-window reader SHALL admit a Boolean or concrete integer match with exact scalar pattern and result types, Boolean guards and a final unguarded wildcard. Its proof SHALL check the complete subject, patterns and all guards and results, including branches that cannot execute. Existing restrictions on the owner, receiver and read-only operations SHALL remain unchanged.

#### Scenario: Decode a borrowed byte tag

- **WHEN** a checked reader evaluates a guarded match of the first byte of a nonzero-offset window
- **THEN** source, rechecked archive and native execution choose the same arm and same window-relative byte without copying the backing payload.

#### Scenario: Unselected arms still have no additional effects

- **WHEN** a guard or result reads global state, delegates the view or otherwise uses an operation outside the existing reader proof, even on a constant-false branch
- **THEN** checking rejects the reader without executing any arm.
