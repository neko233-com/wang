## ADDED Requirements

### Requirement: A checked ordinary Join statement admits its VM frame before waiting

The Windows x64 MSVC VM MUST admit the actual current lexical value roots and evaluated Task before lookup or waiting when an exact ordinary Task await is the whole statement or its complete local initializer. The operand is evaluated once in existing order. Admission MUST reject a reachable raw view as `E_VIEW_ASYNC` and a bounded, unproved value graph as `E_VIEW_ASYNC_UNPROVEN`. It MUST NOT scan the heap, inspect other frames, dereference foreign pointers, or copy the admitted values.

#### Scenario: A synchronous operand changes a nested opaque field

- **WHEN** the checked Task operand evaluation assigns a raw byte view to the current frame's reachable class through an alias
- **THEN** the ordinary wait refuses before waiting, and neither the result binding nor the following statements execute

#### Scenario: The actual graph contains independent bytes instead

- **WHEN** the same alias update stores copied bytes and the frame has no opaque ownership debt
- **THEN** the ordinary wait and its continuation are admitted, without changing synchronous await or worker-copy behavior
