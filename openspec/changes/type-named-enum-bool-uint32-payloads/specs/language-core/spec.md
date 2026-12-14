## ADDED Requirements

### Requirement: Exact Boolean and uint32 case payloads

A named value enum SHALL accept explicit unit cases and exact bool, int32, or uint32 payload cases in its existing private carrier. It SHALL check constructor arity and types, numeric literal range, and the nominal case before binding a typed payload. This SHALL not widen storage, erasure, package, task, host, FFI or archive contracts.

#### Scenario: Unobserved and false sensor samples differ

- **WHEN** a named enum carries a unit pending state and a sampled bool, including false
- **THEN** source, rechecked archive and default Windows PE distinguish their tags and bind a Boolean only after the matched case test; a guarded match keeps its normal lazy order and requires unguarded exhaustiveness.

#### Scenario: All contact-layer bits survive a call

- **WHEN** a source-public checked call transfers and returns a named state carrying a uint32 contact-layer mask
- **THEN** zero, bit 31 and the max uint32 value retain their original type and value, while an existing int32 case still preserves its signed minimum.

#### Scenario: Wrong widths and carriers are refused

- **WHEN** source supplies a Boolean case with an integer, a uint32 case with a typed value of another width or a negative or out-of-range literal, or declares an unsupported payload type
- **THEN** the checker rejects the source before either backend can evaluate a case.

## MODIFIED Requirements

### Requirement: Direct source-file imports of named payload enums

A source-visible named payload enum SHALL be usable through a checked relative source-file import in the project. Qualified type names, case constructors and case patterns SHALL identify the loaded declaration, not the alias or declaration shape. The VM and native backend SHALL consume the same checked case. Calls carrying named enum values SHALL obey the source-only checked call restriction below; no host or native export ABI is introduced.

#### Scenario: State shared by independent source modules

- **WHEN** gameplay modules import the same source enum under distinct aliases and construct or match its cases locally
- **THEN** the aliases have one declaration identity, selected payloads bind after the tag check, and source, rechecked archive and default Windows PE agree on output and guard order.

#### Scenario: Provenance and privacy remain closed

- **WHEN** a named case is requested through a private declaration, a package or otherwise unproven edge, an ambiguous archive import graph, or a different declaration with the same cases
- **THEN** no named case may be checked by that use. Ordinary integral enum semantics and unrelated legacy archive alias resolution remain unchanged.

#### Scenario: Native product exclusions

- **WHEN** a retained constructor or payload pattern belongs to a source module excluded from the native product
- **THEN** lowering reports the excluded owner instead of embedding the case descriptor; merely referencing the imported type does not itself retain unrelated functions.

### Requirement: Source-only direct calls carrying named payload enums

An unannotated synchronous source-public free function SHALL admit one supported named payload enum family in its checked signature, with other slots Boolean or numeric. A cross-file call SHALL prove a direct local quoted import of the function and visibility of the exact enum on both sides. The checked call SHALL pass by value without providing host, FFI, native export, task, callable-value or erased access.

#### Scenario: Third-module motion transitions

- **WHEN** a caller and its imported transition function each directly import the same state declaration, and the caller passes and receives it through a resolved Wang source call
- **THEN** source, rechecked archive and default Windows PE evaluate explicit operands once in order and preserve the original value, the selected transition and its signed payload. A return-only factory uses the same rule.

#### Scenario: No implicit enum re-export

- **WHEN** the caller lacks a proven direct import of the owner, uses a package/unproven alias, or passes or expects a different same-shaped enum
- **THEN** checking refuses the call or mismatched operand, with no executable or archive produced by the rejected build.

#### Scenario: Source-public is not host-public

- **WHEN** an existing C embedding call attempts to invoke a published Wang source signature carrying a named enum
- **THEN** it returns the existing unsupported-value status before invoking the body or touching the output. Native linkage remains local to the compiled product; an uncalled declaration is not a retention root.
