## ADDED Requirements

### Requirement: Checked Result propagation with live native owners

Default self-linked Windows x64 without plugins MUST use the existing Result error-return cleanup for a proved local Rc<int64> or Arc<int64> replacement followed by one immutable, non-loop Result.Try binding. The operand MUST be a checked direct call to a same-module private synchronous leaf whose parameters and Result arms carry only copied scalars. Both Result layouts MUST match. The source binding, checked operand and propagation plan MUST agree. On Err, the original error is returned without running the success continuation; each departing scope releases its current strong owners once. On Ok, the payload continues in the lexical scope, with ownership still live until its normal exit.

#### Scenario: A replaced owner is still live on Err
- **WHEN** a valid replacement precedes the checked call and the helper returns Err inside a nested scope
- **THEN** the old owner has already been released, the helper evaluates once, and the return edge releases the current local and nested owners without running the Ok continuation.

#### Scenario: Ok still owns the current values
- **WHEN** the helper returns Ok through that same binding
- **THEN** the copied value is bound and each live owner remains until normal exit, where reverse lexical cleanup releases the current slots.

#### Scenario: An operand lacks a local proof
- **WHEN** the binding is mutable or repeated, the callee can call out or read globals, an argument carries a strong handle, or the layouts differ
- **THEN** this proof grants no native owner replacement; it does not change the existing ordinary Result.Try rules.
