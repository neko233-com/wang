## ADDED Requirements

### Requirement: Shared inline scalar sum specialization
Option and Result MUST specialize using one checked layout for bool and fixed signed/unsigned integers of at most 32 bits. The tag is immediately above the largest payload lane; unoccupied bits are zero. A typed branch binds exactly the selected payload type. A native Wang call passes one I64 without heap boxing. Previous bool Option and signed-int32 Result encodings and unsupported escape boundaries remain unchanged.

#### Scenario: Zero and full width
- **WHEN** an Optional contains zero or a Result arm carries signed minimum or maximum uint32
- **THEN** the value remains distinguishable from absence or the opposite arm, and reads preserve each arm's width and signedness in VM and native execution.

#### Scenario: Context and coverage
- **WHEN** a constructor has checked Option/Result type context and a match handles its tags
- **THEN** checking uses the contextual payloads, rejects implicit signedness conversion and preserves exhaustive, immutable, non-shadowing arm bindings. No-context legacy constructors retain their defaults.

#### Scenario: Boundary rejection
- **WHEN** a layout requires 64-bit, non-scalar or nested payloads, or a value crosses an erased, container, global, task or foreign boundary
- **THEN** ordinary checking rejects it rather than choosing a boxed or alternate representation.
