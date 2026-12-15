## ADDED Requirements

### Requirement: Readiness of global function values

The cold initialization checker MUST require a global whose own checked type is a function to finish initialization before a reachable read of that slot. Reading a function value does not itself imply a call.

#### Scenario: A helper copies an unready function
- **WHEN** a global initializer reaches a resolved synchronous helper that reads a later function global, even through another synchronous helper
- **THEN** the checker reports `E_GLOBAL_INIT_ORDER` at the initiating call, with the actual reader and declaration locations

#### Scenario: An empty sequence still needs its query argument
- **WHEN** a reachable query takes a not-yet-ready global function value as its argument
- **THEN** the same readiness rule applies even if the receiver is known empty and the callback will not run

#### Scenario: Already initialized and non-reading paths
- **WHEN** the read follows initialization, or a skipped operand or a local binding avoids the global read
- **THEN** this rule does not reject the dependency or infer the target of a dynamic call
- **AND** a direct read whose type has not yet been inferred still follows the existing `E_GLOBAL_INFERENCE` rule
