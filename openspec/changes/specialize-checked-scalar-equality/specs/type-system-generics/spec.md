## ADDED Requirements

### Requirement: Checked scalar generic equality returns bool without erasure

A synchronous unannotated module function with two bare operands of one type parameter and a single direct equality or inequality return of bool SHALL specialize for two identical concrete operand types: bool, a signed or unsigned integer type, binary32 or binary64. The private instance SHALL reuse ordinary checked equality and the existing instance cache and budget without an erased fallback.

#### Scenario: Equality uses the concrete representation

- **WHEN** supported predicates compare binary32 or binary64 opposite signed zeros, NaN, or same-width integer and Boolean values
- **THEN** the source VM, rechecked archive and native executable agree with the equivalent non-generic checked operator.

#### Scenario: Incompatible operands are diagnosed

- **WHEN** a certified predicate is called with mixed numeric types, non-scalar operands, or the wrong checked call form
- **THEN** source checking rejects the operation with the existing specialization diagnostics.
