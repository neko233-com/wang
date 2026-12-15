## Why

A typed float32 operand and an untyped decimal literal occupying the same generic slot previously disagreed on precision. The ordinary checker already permits float32 literal materialization. The specialization checker only collected integer anchors.

## What Changes

- Infer a provisional floating literal from its own concrete floating slot.
- Keep typed widths exact, literal-only slots at float64 and integer-only domains unchanged.

## Capabilities

### Modified Capabilities

- type-system-generics: contextual precision for generic floating operands.

## Impact

Only checked scalar specialization changes. Syntax, template keys, runtime layout, published ABI and editor grammars are unchanged.
