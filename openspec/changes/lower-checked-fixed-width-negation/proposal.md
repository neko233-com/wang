## Why

The shared register graph supports fixed-width subtraction, but most typed integer unary negations remain on structured paths even when the checked operand and result have the same lane.

## What Changes

- Lower exact fixed-width signed and unsigned negation through existing typed subtraction.
- Preserve single operand evaluation and all existing literal, float, erased, contextual and fallback rules.

## Impact

- Affected specs: type-system-generics.
- Affected code: the checked scalar register lowerer only.
