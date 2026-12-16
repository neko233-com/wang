## ADDED Requirements

### Requirement: Single-buffer constructor tokens have module type identity

The editor MUST associate an unqualified constructor token with its matching class or struct in the current module, not with a same-name lexical value. Local rename MUST exclude that token but retain ordinary lexical uses in initializer expressions. The single-buffer index MUST NOT infer a local declaration for a qualified external constructor.

#### Scenario: A local shadows a type name

- **GIVEN** a current-module type and a local variable of the same spelling
- **WHEN** a constructor uses the type name and reads the local in its initializer
- **THEN** only the identifier inside the initializer belongs to the local rename group, while navigation on the constructor token finds the module type

#### Scenario: External constructor stays unresolved

- **WHEN** a qualified external constructor shares a name with a current-module type
- **THEN** its type token does not join any local symbol group
