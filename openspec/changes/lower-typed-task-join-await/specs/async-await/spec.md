## ADDED Requirements

### Requirement: R7-typed-task-await — Synchronous Task join projection

VM and Cranelift MUST consume the same checked Task join operand when prefix await contains nominal Task.Join or its instance Await alias. The selected operand MUST be evaluated once, then delivered through the existing synchronous join/cancellation behavior. Collection and user-defined Join calls MUST retain ordinary await evaluation.

#### Scenario: Same spelling but different checked receiver
- **GIVEN** prefix awaits on Task.Join, Task.Await, a text-array Join and a class-defined Join
- **WHEN** the program is checked and executed
- **THEN** only the Task forms select the typed wait and all forms keep their existing values and call order
