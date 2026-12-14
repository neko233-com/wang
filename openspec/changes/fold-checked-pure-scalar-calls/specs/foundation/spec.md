## ADDED Requirements

### Requirement: Bounded checked scalar call folding

Native compilation MAY replace a proved direct scalar call with its constant
when every evaluated operand and returned expression is in the closed scalar
subset and the fixed attempt budgets are respected. It MUST reuse checked
integer semantics and MUST NOT execute user side effects or host operations.

#### Scenario: Folded value is consumed by native lowering
- **GIVEN** a verified pure synchronous single-return function and supported constant actuals
- **WHEN** the native compiler can complete the bounded evaluation
- **THEN** it emits the typed scalar value without a runtime call at that site
- **AND** the VM's unfurled evaluation yields the same result

#### Scenario: A trap or failed proof preserves runtime behavior
- **GIVEN** an unsupported operation, a depth or step limit, or a numeric trap during constant evaluation
- **WHEN** attempting to fold the call
- **THEN** the compiler preserves the original call and runtime behavior
- **AND** a trap refusal identifies the same checked cause and source expression as the VM

#### Scenario: No cross-phase execution of host effects
- **GIVEN** a call that requires an effectful actual, global state or unsupported dispatch
- **WHEN** the compiler attempts to fold it
- **THEN** the original runtime code remains and no host operation is invoked by the evaluator
