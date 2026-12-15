## ADDED Requirements

### Requirement: Exact checked extension receiver for inferred generic classes

After ordinary extension resolution selects a candidate, the checker MUST reject the call with `E_GENERIC_CLASS_TARGET` if the implicit receiver and the first parameter have different checked types and either type contains an inferred readonly generic class instance. The check MUST NOT change candidate discovery or authorize an otherwise unsupported receiver.

#### Scenario: Implicit receiver cannot cross the existing dynamic boundary

- **WHEN** an inferred readonly generic class instance is used as the receiver of a selected extension whose first parameter is `any`
- **THEN** checking MUST reject the call with `E_GENERIC_CLASS_TARGET`, just as for passing that instance to the same parameter in an ordinary direct call

#### Scenario: Scoped class identities and ordinary scalar extensions are preserved

- **WHEN** two modules each define a readonly generic class with the same short name, both are instantiated with `int32`, and a scalar returned by a checked getter is passed to an ordinary scalar-compatible extension
- **THEN** the checked instances and their getters MUST retain distinct declaration origins, and the scalar extension MUST keep its ordinary resolution
