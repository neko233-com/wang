## ADDED Requirements

### Requirement: Explicit checked mutable parameters

Ordinary checking MUST prove calls of functions with a `var` parameter
have exclusive, non-escaping access to the nominated concrete shallow class
local for that call. The caller MUST retain ownership. The modifier MUST
not alter the calling convention or non-explicit source behavior.

#### Scenario: The caller sees edits and remains the owner
- **GIVEN** a fresh unaliased class local with scalar fields
- **WHEN** a direct synchronous Wang function mutates a field through a var parameter
- **THEN** both backends expose the changed value to the original caller, and subsequent borrowing or taking the local is allowed

#### Scenario: Actual operands may not overlap a var reservation
- **GIVEN** an ordered argument list referring to a fresh class local
- **WHEN** a later operand reuses a local already borrowed by a preceding var operand
- **THEN** the ordinary checker reports E_VAR_EXCLUSIVE
- **AND** an earlier scalar copy remains valid

#### Scenario: Mutable borrows are checked direct-call capabilities
- **GIVEN** a var signature or attempted use outside the supported concrete synchronous free-function path
- **WHEN** checking an erased or unowned actual, escaped formal, or task, FFI or dynamically invoked var target
- **THEN** the checker rejects it without requiring opt-in ownership mode
- **AND** host and native object linkage cannot bypass this protection
