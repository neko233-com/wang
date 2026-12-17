## Context

The prior explicit-constructor slice only asserted independently checked fields. This narrow extension uses one already resolved scalar slot to contextualize a bare integer token or its pure negation chain.

## Goals / Non-Goals

- Share ordinary literal range checking, including uint64 magnitude and signed minima.
- Never treat a typed or erased value, cast, arbitrary expression, or inferred constructor as receiving that extra context.

## Decisions

Supply the explicit integer slot as the existing checker expectation only for integer leaves and their pure sign chains. Do not change the constructor IR, identity key, budget, field evaluation order, emitted object roles, or archive format. Inferred and explicit exact instances still share a key.

## Risks / Trade-offs

Previously rejected literal-only spellings now work. Keep ordinary range and type diagnostics: fitting literals are admitted, while overflow and forbidden conversions still refuse before artifact creation.
