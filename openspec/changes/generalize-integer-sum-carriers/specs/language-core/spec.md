## ADDED Requirements

### Requirement: Fixed integer inline sum family

Checked Option and Result MUST support bool and signed/unsigned 8-, 16-, 32-, or 64-bit scalar payloads, independently for either Result arm. Typed construction, direct calls, equality and exhaustive patterns MUST preserve the selected arm and all its bits. Carriers with no 64-bit arm MUST retain their previous layout.

#### Scenario: Either arm spans a full machine word
- **WHEN** either Result arm is a full-width integer or Option stores a signed full-width integer
- **THEN** the private unboxed representation preserves even the signed minimum and unsigned maximum, independently of the variant.

#### Scenario: Recoverable errors keep the checked domain
- **WHEN** one of the existing Result.Try forms propagates a full-width Err with exactly the same enclosing Err type
- **THEN** the input evaluates once and normal return cleanup precedes returning the exact error value without executing the success path.

#### Scenario: Boundaries are unchanged
- **WHEN** code requests an unsupported payload or tries to use a split sum in an unresolved generic body or expose a private sum carrier through aggregate, erased or host storage
- **THEN** checking rejects the operation before execution.
