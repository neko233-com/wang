## ADDED Requirements

### Requirement: Checked builtin admission is consistent across source and archive boundaries

A restricted checker MUST reject a resolved builtin outside the selected effective allow set with `E_MODULE_DENIED` before publication. Archive and VM admission MUST account for the same resolved builtin modules before executing initializers. Archive admission MUST retain declared extra requirements and check the effective baked or explicitly supplied host policy. An unrestricted policy MUST remain unrestricted.

#### Scenario: Bare builtin and user-function shadow

- **WHEN** a restricted program calls a bare builtin not allowed by its profile
- **THEN** checking rejects the builtin and identifies its callee span
- **AND** an ordinary user function with the same name is checked as a user function, not a builtin.

#### Scenario: Existing archive admission

- **WHEN** a checked archive references a bare or qualified builtin outside the selected policy
- **THEN** admission fails naming the module and profile before program execution, independent of extra declared requirements.

#### Scenario: Permitted references

- **WHEN** the active policy permits the builtin modules and other requirements, or is open by default
- **THEN** the same program remains admissible without changing its ABI or required-package list.
