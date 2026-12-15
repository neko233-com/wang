## ADDED Requirements

### Requirement: Native projection of proven nominal probes

Native lowering of `Reflect.IsType` MUST use the exact concrete checked class and a unique literal class or interface declaration. It MUST NOT turn an unsupported projection into a negative result or infer object identity by reading an unproven erased word.

#### Scenario: A checked class has a matching or nonmatching nominal target

- **WHEN** an ordinary local constructor or checked reflective constructor result, including a direct alias of the same SSA definition, is probed against a unique ordinary class or interface
- **THEN** the result is true only for a nonzero instance whose class key equals that class or explicitly implements that interface key; the value operand is evaluated exactly once even on a known nonmatch.

#### Scenario: Insufficient evidence

- **WHEN** the native operand has no exact constructor provenance or the selector is computed, missing, intrinsic or outside the ordinary nominal subset
- **THEN** native lowering rejects the unsupported probe, without granting a downcast, invoking the VM, or treating a display name as identity.

#### Scenario: A required declaration is pruned

- **WHEN** the operation is otherwise supported but the value or target declaration belongs to a pruned module
- **THEN** native lowering reports `E_TRIM_REFLECTION` even for a known false result, and disabling the builtin module still denies the operation.
