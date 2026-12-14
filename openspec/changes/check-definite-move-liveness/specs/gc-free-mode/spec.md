## ADDED Requirements

### Requirement: Definite liveness after local moves
With `--ownership`, reading a tracked local MUST report `E_MOVE_USE` at the use if any incoming path may have moved it without reassignment. Branch and loop joins MUST preserve lexical binding identity. Returns end fallthrough; breaks exit the nearest loop and continues reenter it. Zero iterations are considered possible.

#### Scenario: A reinitialization path is missing
- **WHEN** an owner is moved and only one branch reassigns it
- **THEN** a subsequent read or return is rejected, but a read after reassignment in both branches is accepted.

#### Scenario: A transfer can repeat
- **WHEN** a loop can reenter after transferring an outer owner without reassigning it
- **THEN** a read of that owner on another iteration is rejected; a break edge does not reach another iteration.

#### Scenario: Same name is declared in an inner scope
- **WHEN** an inner binding shadows an outer binding
- **THEN** moving or assigning the inner binding does not move or reinitialize the outer one.
