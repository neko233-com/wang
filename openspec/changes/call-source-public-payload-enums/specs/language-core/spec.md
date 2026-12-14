## ADDED Requirements

### Requirement: Source-only direct calls carrying named payload enums

An unannotated synchronous source-public free function SHALL admit one named unit/int32 enum family in its checked signature, with other slots Boolean or numeric. A cross-file call SHALL prove a direct local quoted import of the function and visibility of the exact enum on both sides. The checked call SHALL pass by value without providing host, FFI, native export, task, callable-value or erased access.

#### Scenario: Third-module motion transitions

- **WHEN** a caller and its imported transition function each directly import the same state declaration, and the caller passes and receives it through a resolved Wang source call
- **THEN** source, rechecked archive and default Windows PE evaluate explicit operands once in order and preserve the original value, the selected transition and its signed payload. A return-only factory uses the same rule.

#### Scenario: No implicit enum re-export

- **WHEN** the caller lacks a proven direct import of the owner, uses a package/unproven alias, or passes or expects a different same-shaped enum
- **THEN** checking refuses the call or mismatched operand, with no executable or archive produced by the rejected build.

#### Scenario: Source-public is not host-public

- **WHEN** an existing C embedding call attempts to invoke a published Wang source signature carrying a named enum
- **THEN** it returns the existing unsupported-value status before invoking the body or touching the output. Native linkage remains local to the compiled product; an uncalled declaration is not a retention root.
