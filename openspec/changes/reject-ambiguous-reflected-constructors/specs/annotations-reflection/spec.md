## ADDED Requirements

### Requirement: Unique reflected constructor identity

`Reflect.New` MUST resolve a bare name to at most one distinct checked class declaration before proving field defaults. Multiple matching declarations MUST be rejected regardless of import order or layout. Value structs and generated generic instances MUST NOT count as class declarations.

#### Scenario: Ambiguous literal

- **WHEN** two modules declare a class with the same name and a literal requests that name
- **THEN** checking reports `E_REFLECT_AMBIGUOUS_TYPE` on the argument even if one class would require explicit initialization.

#### Scenario: Shared resolution

- **WHEN** the VM requests construction by a computed name matching distinct class keys
- **THEN** the shared resolver rejects the request before materialization without selecting either class.

#### Scenario: Unambiguous class

- **WHEN** a name identifies one class declaration, including when a value struct shares that name
- **THEN** only that declaration supplies the key and the existing generic and required-field rules still apply.
