## ADDED Requirements

### Requirement: Rebind checked local named function state

A preserving VM load MUST rebind eligible direct hot function globals to the replacement graph.

#### Scenario: A selected local predicate survives a compatible replacement

- **WHEN** a matched hot global holds a noncapturing named function from its own entry module or directly imported application file
- **AND** both checked graphs prove that same local owner and function reference, with identical ordinary scalar signatures
- **THEN** the VM retains the selected function name and binds it to the replacement module's checked declaration before publication
- **AND** neither a same-named function in another module nor the candidate's default replaces the live selection

#### Scenario: The owner or function shape cannot be proven

- **WHEN** ownership, declaration, reference or the exact signature cannot be established for a retained function slot
- **THEN** the existing incompatible hot-state diagnostic refuses the candidate before initialization
- **AND** package-linked owners, indirect storage, generics, methods, async and extern functions gain no new migration support
