## Why

The checker accepts explicit Boolean-to-integer casts, but the VM currently substitutes zero for any Boolean while native widens it to zero or one. The same flag must have the same numeric result in both execution paths.

## What Changes

- Encode already-checked Boolean-to-integer conversion in the shared computation plan.
- Preserve signedness and width, evaluate the operand once, and map false/true to zero/one.

## Capabilities

### Modified Capabilities

- `language-core`: exact explicit Boolean-to-integer conversion on both execution paths.

## Impact

Shared checked IR and exact cast branches only, plus docs and focused tests. No implicit conversion, dynamic Any rule, floating behavior, new parser/operator or ABI.
