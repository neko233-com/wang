## ADDED Requirements

### Requirement: Nested checked joins isolate lexical continuation state

A checked resumable continuation MAY contain a depth-two suspending lexical path. Nested branches SHALL converge at the immediately following checked join in the same lexical region. A lexical binding MAY cross an edge only if it is a checked scalar and its declaring scope encloses that edge's destination. Retired lexical slots SHALL not be restored or retained in the enclosing convergence. The existing task scope and pending ticket SHALL be reused.

#### Scenario: Restoring shadowed scalar bindings

- **WHEN** a nested arm suspends using a scalar that shadows an outer scalar
- **THEN** the resumed arm SHALL observe its own active value and an enclosing convergence SHALL restore only still-active lexical values.

#### Scenario: Failure or cancellation before rearm

- **WHEN** evaluation of a nested condition aborts, or the parent cancels a dormant inner arm
- **THEN** the runtime SHALL release owned values through the existing cleanup and SHALL not execute the later convergence after cancellation or failure.

#### Scenario: Owned transfer or unproven nesting

- **WHEN** an arm ownership value would cross a suspension, a nested branch lacks same-region convergence, or a third lexical level would suspend
- **THEN** ordinary Wang checking SHALL reject the worker without synchronous fallback.
