## ADDED Requirements

### Requirement: Checked direct scalar generic specialization

An explicitly marked synchronous module function in the supported single
type-parameter scalar subset MUST resolve each checked direct call to one
concrete function body using its qualified template identity and exact
inferred scalar type. The VM and Cranelift MUST execute that checked body,
not an erased wrapper; native instances MUST have private linkage. Source
and stable symbol IDs MUST NOT identify synthesized instances.

#### Scenario: Concrete inferred results flow into ordinary code
- **GIVEN** a marked identity-like function returning its concrete parameter
- **WHEN** called with inferred float64 and bool arguments without contextual result types
- **THEN** both backends return the exact scalar and native uses the concrete registers
- **AND** same-named templates in distinct modules receive independent instance identities

#### Scenario: Unsupported entries never fall back to erasure
- **GIVEN** a marked declaration with recursive or otherwise unproved statements, a nonconcrete actual, or an attempt to obtain a callback or task entry
- **WHEN** ordinary checking resolves the declaration or use
- **THEN** it reports a diagnostic rather than invoking an erased copy

#### Scenario: Distinct instances are deterministically bounded
- **GIVEN** 64 valid distinct scalar instance keys in a project
- **WHEN** another call reuses a key or requests a 65th distinct key
- **THEN** reuse adds nothing and the new key is rejected before creating another body
