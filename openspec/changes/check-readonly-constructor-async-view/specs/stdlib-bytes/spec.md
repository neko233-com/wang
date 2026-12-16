## ADDED Requirements

### Requirement: An exact readonly constructor does not hide a raw view from the async check

A raw view proven in the sole readonly `any` field of a directly returned checked class constructor MUST be rejected at its exact same-module synchronous producer call inside an async function. The same class holding a copied buffer MUST NOT be treated as a raw view.

#### Scenario: An opaque readonly field stores a view

- **WHEN** a direct single-return synchronous function constructs the class with a raw window in the covered field and its result is used inside an async function
- **THEN** the producer call receives a located `E_VIEW_ASYNC` before execution

#### Scenario: Construction holds copied bytes instead

- **WHEN** the same checked constructor instead holds an independent byte copy
- **THEN** the copied buffer may cross ordinary await without observing later writes to the original owner
