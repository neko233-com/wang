## ADDED Requirements

### Requirement: Checked Result propagation with live native owners

After proved local Rc<int64> or Arc<int64> replacement, default self-linked Windows x64 without plugins MUST use ordinary cleanup for one immutable Result.Try binding outside a loop. Its checked operand MUST directly call a private same-module synchronous leaf with copied scalar arguments and matching scalar Result layouts. Err MUST return the original error and release current departing owners once; Ok MUST bind the payload and retain owners until lexical exit.

#### Scenario: A replaced owner is still live on Err
- **WHEN** the source binding and operand agree with the checked propagation plan, a valid replacement precedes the leaf call, and the leaf returns Err inside a nested scope
- **THEN** the old owner has already been released, the helper evaluates once, and the return edge releases the current local and nested owners without running the Ok continuation.

#### Scenario: Ok still owns the current values
- **WHEN** the helper returns Ok through that same binding
- **THEN** the copied value is bound and each live owner remains until normal exit, where reverse lexical cleanup releases the current slots.

#### Scenario: An operand lacks a local proof
- **WHEN** the binding is mutable or repeated, the source binding or operand differs from the checked plan, the callee can call out or read globals, an argument carries a strong handle, or the layouts differ
- **THEN** this proof grants no native owner replacement; it does not change the existing ordinary Result.Try rules.
