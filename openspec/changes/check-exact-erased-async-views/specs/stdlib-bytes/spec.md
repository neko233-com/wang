## ADDED Requirements

### Requirement: Proven erased views stay outside async execution

An async function MUST NOT admit a raw byte view proven to come from an exact same-module direct synchronous return, including a supported erased identity chain. Unrelated `any` and completed scalar or byte copies MUST NOT be treated as views.

#### Scenario: A direct return hides a view through an ordinary erased identity

- **WHEN** a checked single-return helper supplies a raw view as `any` through exact synchronous identity forwarding to a call inside an async function
- **THEN** checking reports `E_VIEW_ASYNC` on that async call before execution

#### Scenario: The same helper chain returns a copy or scalar

- **WHEN** the synchronous return produces fresh copied bytes or a completed scalar instead of a view
- **THEN** the async check does not reject the scalar or the copied bytes as a view
