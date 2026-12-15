## ADDED Requirements

### Requirement: Hot initializer arena ownership

During preserving VM initialization, slot access and mutation MUST require an arena created by that initializer.

#### Scenario: Inherited or otherwise unproven arena

- **WHEN** a preserving initializer calls `Arena.Alloc`, `Arena.End`, or `ArenaRef.Get` on a frame not proven to have been created by that initializer
- **THEN** canonical dispatch refuses with `E_HOT_RELOAD_UNCOMMITTED_ARENA` before reading a slot, inserting a payload, or ending the frame
- **AND** `Arena.Len` can still observe the inherited frame's length

#### Scenario: The candidate owns the fresh arena

- **WHEN** the candidate creates an arena with `Arena.Begin` during the current initializer transaction
- **THEN** that frame and its aliases may use the normal arena methods, subject to their existing lifetime checks
- **AND** the ownership record does not keep the frame or its slots alive, and is discarded on success or refusal

#### Scenario: Outside preserving initialization

- **WHEN** the program is cold-initializing or executing after publication
- **THEN** existing arena behavior is unchanged, including on frames preserved by the reload
