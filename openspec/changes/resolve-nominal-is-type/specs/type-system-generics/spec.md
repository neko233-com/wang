## ADDED Requirements

### Requirement: Nominal identity in VM type probes

For ordinary checked class objects, `Reflect.IsType` MUST use a unique declaration key for the requested class or interface, not display-name equality. The existing wildcard and ordinary value and runtime resource tags are not nominal casts.

#### Scenario: Distinct declarations share a name

- **WHEN** the target names two checked classes, two interfaces, or a class and an interface in different modules
- **THEN** a literal target reports `E_REFLECT_AMBIGUOUS_TYPE` on the target argument and a computed target fails resolution rather than choosing by import order.

#### Scenario: Identically shaped classes declare different roles

- **WHEN** a uniquely named interface is tested against either object
- **THEN** the VM returns true only if the checked concrete class explicitly implements that interface key, even if the other class has the same display name and methods.

#### Scenario: Unique or missing class

- **WHEN** a class name resolves to one declaration or none
- **THEN** only the exact concrete declaration key matches; unknown names and missing ordinary object identities give no nominal match.
