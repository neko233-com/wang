## ADDED Requirements

### Requirement: Exact readonly local annotations for checked generic class references

An immutable local in an ordinary synchronous free function MAY name an already checked readonly generic class instance. The annotation MUST match the qualified declaration and exact ordered concrete arguments, with at most one level of supported scalar-only child references. The initializer MUST be checked once without context, and the annotation MUST NOT create or change an instance.

#### Scenario: A nested product and its extracted child stay exact

- **WHEN** two modules declare the same short class name and an existing product holds their checked references
- **THEN** a matching readonly local annotation preserves the product identity, and a matching child annotation preserves the original child identity across ordinary field or getter access.

#### Scenario: The annotation is not a conversion or permission to escape

- **WHEN** the annotation changes the owner or the ordered tuple, requires a different literal type, appears on a mutable local or a function signature, or the annotated value is erased
- **THEN** ordinary checking rejects that use; it does not materialize another instance or expand reference transport.
