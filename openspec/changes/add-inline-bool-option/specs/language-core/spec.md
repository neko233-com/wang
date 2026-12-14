## ADDED Requirements

### Requirement: Inline Option of a Boolean
`Option<bool>` MUST distinguish absence, present false and present true. A checked expression constructs it with `Option.None()` or `Option.Some(bool)`; ordinary synchronous Wang functions and explicitly initialized local storage MUST pass it by value without a heap allocation. Other payload types, global or field storage, containers, erased data, async or task transfer, and extern signatures MUST be rejected at check time.

#### Scenario: Single-evaluation Optional match
- **WHEN** a match consumes an Option using `Option.None()` and `Option.Some(value)`
- **THEN** it MUST evaluate its subject once and expose a read-only bool binding only after a present tag is matched, in the guard and result of that arm. Binding names MUST NOT shadow a visible local or parameter.

#### Scenario: Closed cases and guards
- **WHEN** an Optional match omits a case, or only matches a case with a guard
- **THEN** checking reports the missing case unless a later unguarded pattern or wildcard covers it.

#### Scenario: Unboxed checked calls
- **WHEN** an ordinary Wang helper receives or returns an Option
- **THEN** the VM and native execution distinguish initialized None from Some(false), without allocation of the Option value or a nullable pointer. C embedding calls with an Option parameter or result MUST refuse the signature before executing it.
