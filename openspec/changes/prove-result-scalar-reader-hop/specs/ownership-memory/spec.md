## ADDED Requirements

### Requirement: A proved Result temporary borrow may use one scalar reader
A checked ordinary Result.Try operand MAY borrow a proved temporary Rc or Arc through one resolved private same-module scalar reader. The reader MUST accept only exact forwarded strong formals and copied scalars, return only a checked scalar, and have no further call hop or retention. The outer temporary MUST be released once after the observer and before either propagation edge. Other ownership and dispatch boundaries remain unchanged.

#### Scenario: Stat validation delegates to a scalar reader
- **WHEN** an observer of an inline cloned owner calls its proved reader to evaluate a copied stat
- **THEN** the temporary remains valid until the observer returns and is released before either the original Err or copied Ok proceeds

#### Scenario: The reader boundary is not proved
- **WHEN** the call crosses a module, does not name a private ordinary leaf, uses two reader sites, or permits retention or another reader hop
- **THEN** the source does not gain the temporary-borrow permission
