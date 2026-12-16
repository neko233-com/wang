## ADDED Requirements

### Requirement: Checked Win64 ordinary worker retires its owned invocation context

An exact checked tokenless ordinary launch in the default self-linked Win64 path SHALL transfer its heap invocation context only on actual worker admission. On success the worker SHALL release it once after the thunk completes and before publishing terminal state. On rejection the caller SHALL retain and clean up the context. Raw spawn and the worker's physical retirement policy SHALL remain unchanged.

#### Scenario: Accepted worker publishes only after context cleanup

- **WHEN** the accepted checked worker finishes its thunk
- **THEN** its acquired context is released once before terminal publication, while the worker handle remains under its original wait-and-close ownership

#### Scenario: Rejected launch retains caller custody

- **WHEN** admission returns zero
- **THEN** the worker performs no cleanup or body execution and the caller remains responsible for its context

#### Scenario: Existing raw-context launch keeps its contract

- **WHEN** a raw bare spawn supplies a non-allocator context
- **THEN** it does not opt into the new owned-context cleanup
