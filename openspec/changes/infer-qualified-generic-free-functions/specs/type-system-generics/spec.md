## ADDED Requirements

### Requirement: Inferred qualified slots for plain free functions

The plain free-function family returning a bare declared type parameter
MUST use distinct qualified slots and concrete instances, not erased
calls. A wrong-slot return MUST fail at its expression even when the
call's types happen to coincide. Inference from concrete direct operands
MUST produce matching results on VM and native.

#### Scenario: Ordinary scalar and string instances
- **WHEN** an unannotated identity is directly invoked with int32, bool, float64 or string
- **THEN** it returns the same concrete value without an erased ABI

#### Scenario: Wrong slot and unresolved object
- **WHEN** a function tries to return U as T or an unproved value is passed into a slot
- **THEN** checking rejects the source and does not fall back to erasure
