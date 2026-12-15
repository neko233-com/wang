## ADDED Requirements

### Requirement: Local strong Result proof admits one certified signed range pair

Default Win64 self-linking without plugins SHALL apply the existing local strong Result proof to one direct outer and one direct inner exclusive int64 range only when both checked LoopIds and endpoints match and a sole direct inner Result binding satisfies the original proof. Existing body-entry polls, typed cancellation, Result ABI and lexical cleanup SHALL remain unchanged. Unsupported nesting SHALL gain no eligibility.

#### Scenario: Inner continuation and exit stay in the checked range

- **WHEN** a proved pair takes an inner continue, break or normal iteration edge
- **THEN** the transfer uses the checked inner target and releases only the departed iteration's locals, leaving the row and current function owner live
- **AND** the row is released when its outer iteration ends

#### Scenario: Result error leaves the function without a latch

- **WHEN** the inner Result is Err
- **THEN** the checked Err is returned with current departing owners released in reverse order and neither latch reached

#### Scenario: Cancellation uses its own typed exit

- **WHEN** an existing true-edge cancellation poll stops the frame
- **THEN** the typed cancellation exit releases only the owners already live there; the row is not live at the outer poll and the next item is not live at the inner poll

#### Scenario: Unsupported range shapes gain no ownership proof

- **WHEN** the Result site is not the sole direct inner binding, the checked identities or endpoint types fail, or the function needs further nesting or a while
- **THEN** this rule gives no new owner-replacement eligibility and leaves ordinary loop and Result semantics unchanged
