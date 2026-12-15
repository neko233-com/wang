## Why

A caller should be able to state the ordered scalar types of a readonly generic class at construction, without selecting a second runtime representation or changing the source field expressions.

## What Changes

- Allow an optional explicit tuple after the qualified class name in an ordinary constructor.
- Assert the exact independently checked scalar type of each field, by declared parameter ordinal. Do not add field conversion or contextual typing.
- Reuse the existing inferred class identity, checked constructor plan and instance budget.

## Impact

- Applies to the existing one- and two-slot readonly class templates only.
- No generic variable annotations, explicit nested type arguments, new ABI, or unfixed public layout.
