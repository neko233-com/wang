## MODIFIED Requirements

### Requirement: Checked Result propagation with live native owners

After proved local Rc<int64> or Arc<int64> replacement, default self-linked Windows x64 without plugins MUST clean one immutable Result.Try binding outside loops or in a nonnested signed int64 exclusive range. Its operand MUST directly call a private same-module synchronous leaf with copied scalar arguments and matching scalar Result layouts. Err MUST return the original error and release current departing owners once; Ok MUST bind its payload and keep live owners until lexical exit.

#### Scenario: A replaced owner is still live on Err
- **WHEN** the source binding and operand agree with the checked propagation plan, a valid replacement precedes the leaf call, and the leaf returns Err inside a nested scope
- **THEN** the old owner has already been released, the helper evaluates once, and the return edge releases the current local and nested owners without running the Ok continuation.

#### Scenario: Ok still owns the current values
- **WHEN** the helper returns Ok through that same binding
- **THEN** the copied value is bound and each live owner remains until normal exit, where reverse lexical cleanup releases the current slots.

#### Scenario: An operand lacks a local proof
- **WHEN** the binding is mutable or there is more than one static propagation site, the source binding or operand differs from the checked plan, the callee can call out or read globals, an argument carries a strong handle, or the layouts differ
- **THEN** this proof grants no native owner replacement; it does not change the existing ordinary Result.Try rules.

#### Scenario: Return Err without advancing the range
- **WHEN** the checked binding is reached on any iteration of a nonnested signed int64 exclusive range
- **THEN** an Err cleans the current iteration and departing outer owners and returns without the latch; an Ok binds its copied payload and cleans only iteration owners at normal iteration exit
- **AND** the empty range does not evaluate the operand, and nested or other range shapes do not gain a replacement proof
