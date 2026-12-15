## ADDED Requirements

### Requirement: Field metadata resolves one object declaration

`Reflect.Fields`, `Reflect.FieldType`, `Reflect.FieldAnnotations` and `Reflect.FieldGet` MUST reject a selector matching distinct eligible class keys before filtering fields, annotations or values. They MUST preserve exact graph-local lookup, unknown-target defaults, argument order and existing module checks.

#### Scenario: Literal class name collision

- **WHEN** the same short class name, bare or prefixed with `type:`, matches distinct declarations
- **THEN** checking reports `E_REFLECT_AMBIGUOUS_TYPE` on the target literal regardless of import order or whether only one declaration has the requested field.

#### Scenario: Dynamic selection and pruning

- **WHEN** the target is computed and conflicting class aliases exist
- **THEN** after evaluating arguments once in order, the VM and native code reject a conflicting alias rather than answering from one declaration or returning an empty value. Native projection retains both dependencies even when every answer row is empty; pruning either required module is an error.

#### Scenario: Unique class and unknown selectors

- **WHEN** a query identifies one eligible declaration or no declaration
- **THEN** it returns just that declaration's field metadata or the existing empty result respectively. Generic instances and value structs do not shadow visible templates.
