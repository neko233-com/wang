## ADDED Requirements

### Requirement: A known reflected class field keeps its declared type and mutability

A `Reflect.FieldSet` call with a checked ordinary concrete class receiver and a literal field name MUST resolve against that exact nominal class. For a known field it MUST reject read-only targets and require the value to satisfy the same checked type as assignment to that field.

#### Scenario: Known mutable field with a typed value

- **WHEN** a program supplies an assignable value to a known mutable field by literal name
- **THEN** the VM and native backend evaluate the receiver and value once in source order and write the value into that declared field

#### Scenario: Mistyped value or read-only field

- **WHEN** a program supplies a value of the wrong type or targets a readonly field by literal name
- **THEN** its ordinary checker rejects the operation before a store or operand effect can run

#### Scenario: Unknown literal name on a concrete class

- **WHEN** the literal field name is absent from the receiver's concrete class
- **THEN** the call evaluates its operands once, returns false and stores nothing
