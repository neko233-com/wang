## ADDED Requirements

### Requirement: Direct private scalar register leaf calls

In ordinary synchronous mode an eligible same-module register call to an independently verified call-free scalar body SHALL copy exact canonical words between private frames without a boxed argument vector or return. It SHALL share the existing stack, call-depth, tracing, profiling and failure behavior. A target that does not pass this proof SHALL use its checked ordinary call path before being invoked, with no retry after effects or failure.

#### Scenario: Private word edge and ordinary siblings

- **WHEN** checked code evaluates scalar arguments with ordered effects and calls a verified same-module leaf through an eligible register caller
- **THEN** source, rechecked archive, and fresh native execution preserve results and effects, and actual VM observation distinguishes the direct word edge from the bridged calls.

#### Scenario: Failure and depth

- **WHEN** the leaf has a checked trap or the normal call-depth limit prevents entering it
- **THEN** the existing diagnostics and observations are preserved, arguments and leaf are not retried, and no private frame is left allocated to the active call stack.

#### Scenario: Missing independent leaf proof

- **WHEN** the target is imported, has private calls of its own, needs structured execution, or the mode excludes register execution
- **THEN** its existing route remains unchanged.
