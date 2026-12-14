## ADDED Requirements

### Requirement: Proved temporary strong borrows during Result propagation

A directly invoked scalar observer in Result.Try MAY borrow a checked inline integer Rc/Arc temporary only when the shared proof establishes the callee cannot retain it. The caller MUST release its temporary after the call and before taking either checked Result edge. The normal lexical return cleanup MUST still apply.

#### Scenario: Borrowed temporary is not a lexical local
- **WHEN** an eligible direct Wang callee observes an inline integer reference constructor or local clone as part of Result.Try
- **THEN** the argument evaluates once at its own position, and normal or early return leaves no extra strong reference.

#### Scenario: No proof for retaining or indirect code
- **WHEN** an inline owning strong argument does not have that temporary borrow proof
- **THEN** checking rejects it with an actionable diagnostic rather than attempting to free an unknown owner.

#### Scenario: Ordinary borrowing is unchanged
- **WHEN** Result.Try's direct call borrows an existing named local
- **THEN** the original lexical owner and call rules apply.
