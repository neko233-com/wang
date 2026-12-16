## Why

Logical negation and Boolean equality inside a control condition could hide
a real ordinary Join from the Windows VM's checked condition admission.
Equality can retain the actual earlier operand while its later operand runs.
An untyped Rust host binding can supply a value unlike its declared Bool.

## What Changes

- Use the shared checked condition operand certificate for Boolean negation,
  equality and inequality, as well as existing short-circuit operators.
- Include the actual pending equality operands in the existing bounded scan
  only at a reached Join. Preserve order, normal equality, and skipped terms.

## Capabilities

### Modified Capabilities

- `async-await`: Guard actual pending values under checked Boolean conditions.

## Impact

The Windows x64 MSVC structured VM only. No generalized callable, array,
native, parked, foreign-call or dynamic type-safety expansion.
