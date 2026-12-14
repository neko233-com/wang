## ADDED Requirements

### Requirement: Dynamic VM field writes use the receiver class key

For a dynamic `Reflect.FieldSet` in the VM, the receiver's checked class key MUST select the declaration. Short display names MUST NOT select mutability or field layout. An unknown class key, readonly field, or inconsistent storage for a selected declared field MUST fail before a store. A missing declaration field still returns false. This does not add dynamic field writes to the native backend or prove an erased value's type.

#### Scenario: Two modules define Cell with opposite field permissions

- **WHEN** the same runtime field name selects a writable field on one class and a readonly one on its namesake
- **THEN** the VM updates the writable receiver, rejects the readonly write and returns false for an absent member, independent of map order.

#### Scenario: A receiver cannot prove the selected slot

- **WHEN** an embedding value has an unknown class key or lacks the declared field at its expected position
- **THEN** the VM reports an error without modifying the object.
