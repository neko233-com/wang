## ADDED Requirements

### Requirement: Direct raw byte views in async code

The checker MUST reject a direct `memview` parameter or return type of an async function or method, and any directly typed raw view expression or contextual raw view target in its body, with `E_VIEW_ASYNC`. This rule applies even without an explicit await and before expression erasure. It MUST NOT be inferred from a function or method name.

#### Scenario: Reject a raw borrow before conversion
- **WHEN** an async body creates a raw byte view, even in a temporary or an initializer targeting `any`
- **THEN** checking fails at the raw expression without requiring execution.

#### Scenario: Reject an unused signature
- **WHEN** an uncalled async function or method declares a raw view parameter or result
- **THEN** checking fails at the declared type.

#### Scenario: Keep the borrow synchronous
- **WHEN** a synchronous helper computes a scalar from a view of a copied byte slice and its async caller awaits a scalar operation
- **THEN** checking accepts the program without granting a view across the boundary.
