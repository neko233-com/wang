## ADDED Requirements

### Requirement: Bounded private scalar register execution

Eligible synchronous signed int64 and bool helpers MUST execute from verified private registers lowered from the checked statement, arithmetic and call facts. Verification MUST prove types, initialization, forward branches, call signatures and return paths. Unsupported paths MUST choose the existing executor before performing effects.

#### Scenario: Native and VM evaluation parity

- **WHEN** source and a checked archive run a supported helper with branches and direct calls
- **THEN** the private VM dispatch performs the same short circuit, argument order, scalar results, and failure propagation as the checked source and native executable.

#### Scenario: Unsupported body or mode

- **WHEN** a function contains unsupported operations or executes in a mode without a register proof
- **THEN** it retains normal structured execution and does not report a register invocation.
