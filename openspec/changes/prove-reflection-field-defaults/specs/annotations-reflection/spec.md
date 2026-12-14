## ADDED Requirements

### Requirement: Checked reflection constructor defaults

Reflect.New MUST prove each field of the selected class has a type-correct default before constructing. A statically known class with any required initializer MUST be rejected during checking; a dynamically named VM class MUST be rejected before materialization if its default plan cannot be proved.

#### Scenario: Class with a non-defaultable field

- **WHEN** a named class has a non-null object or handle field and Reflect.New names the class
- **THEN** a literal name yields E_REFLECT_INIT_REQUIRED at the argument, and a dynamic VM name cannot materialize an object that holds void or zero in that field.

#### Scenario: Class with fully valid defaults

- **WHEN** every field has a checked default
- **THEN** VM and Cranelift construct fresh typed values for all fields and preserve the declared type and metadata identity.
