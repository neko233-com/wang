## ADDED Requirements

### Requirement: Declaration metadata selects a unique class

`Reflect.Kind`, `Reflect.Annotations`, `Reflect.Has` and `Reflect.Get` MUST resolve a class selector before filtering annotations. Distinct matching class keys MUST NOT be selected by order, yield a fallback, or fall through to another namespace.

#### Scenario: Ambiguous class literal

- **WHEN** a short name with or without `type:` matches multiple eligible classes
- **THEN** checking reports `E_REFLECT_AMBIGUOUS_TYPE` on the first argument literal, independent of import order and annotation contents.

#### Scenario: Computed class selector

- **WHEN** a computed name is ambiguous in the class namespace
- **THEN** the VM and native path reject it after evaluating arguments once in order. Both conflicting class modules remain required before native emission even if the answer table is empty.

#### Scenario: Other selectors

- **WHEN** a selector identifies a unique class, an exact current checked key, an explicit function or global, or no declaration
- **THEN** the existing kind, annotation order, repeated-name lookup and missing defaults remain unchanged. A shadowed function or global is not a participant in class ambiguity.
