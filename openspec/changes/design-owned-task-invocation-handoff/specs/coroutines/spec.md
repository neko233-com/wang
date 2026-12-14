## ADDED Requirements

### Requirement: Checked ordinary Task invocation transfer [planned]

The checked caller MUST own only its initialized staged arguments until a complete invocation is transferred. The native handoff MUST consume that invocation once, on acceptance or denial. Both paths MUST use the same typed capture disposition and release invocation storage before publishing any returned terminal result.

#### Scenario: Checked scalar success and admission denial

- **GIVEN** an ordinary source invocation with a named synchronous worker and supported scalar slots
- **WHEN** normal admission succeeds or a private fixture denies one service admission
- **THEN** successful work executes once, denied work has no body effect or worker ticket, and both release the consumed invocation exactly once
- **AND** an available denied Task receipt is the existing Failed result and can be observed by its checked aliases.

#### Scenario: Typed Arc closure and last initialized stage

- **GIVEN** an existing supported Arc operand and a checked argument exit, ordinary completion or controlled admission denial
- **WHEN** the initialized caller or the consuming invocation reaches cleanup
- **THEN** only that owner disposes the initialized Arc claim, and other valid Arc owners remain usable.

### Requirement: Invocation release activation gate [planned]

New production invocation frees MUST remain disabled until the same typed handoff verifies the accepted and denied paths for both scalar and Arc captures. Releasing an invocation MUST NOT change Task registry or observer lifetime.

#### Scenario: Existing scope and observation behavior survives

- **GIVEN** ordinary scoped and detached Task work with approved owned invocation storage
- **WHEN** the affected Windows VM and fresh default PE complete and drain
- **THEN** existing scope results and ordinary aliases still observe one stable terminal outcome, while invocation disposal is independently accounted.