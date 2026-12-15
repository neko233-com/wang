## ADDED Requirements

### Requirement: One-level inferred readonly generic reference products

A readonly generic class constructor MUST permit a slot inferred from a checked readonly generic class instance whose own slots are all supported scalars. The enclosing identity MUST use its qualified declaration and ordered arguments, including each child nominal identity. Both backends MUST use the existing reference field and direct getter paths. Scalar keys and the instance budget MUST remain unchanged.

#### Scenario: Distinct module declarations with the same layout

- **WHEN** two modules declare the same short class name, instantiate those declarations with the same scalar arguments, and an enclosing two-slot class is instantiated with the references in both orders
- **THEN** the enclosing ordered tuples remain distinct, and each field or direct getter returns the exact original child type and value.

#### Scenario: Source spelling does not determine evaluation order or type identity

- **WHEN** construction lists field initializers in reverse order and another construction uses the same tuple with a different spelling order
- **THEN** each initializer evaluates once in field declaration order and both constructions with the same tuple use the same checked instance.

#### Scenario: Deeper or erased inputs do not gain admission

- **WHEN** an operand is an ordinary non-inferred class, an inferred class that already holds a generic reference, or would erase or change an enclosing instance type
- **THEN** ordinary checking refuses that use without a fallback to erased storage.
