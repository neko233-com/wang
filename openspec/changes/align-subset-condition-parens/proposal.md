## Why

The optional Wang parser still accepts bare and partially parenthesized
conditions. That contradicts both the production language rule and the
documented subset syntax, and can mislead readers of the parser examples.

## What Changes

- Require a complete condition envelope in the shared subset statement
  parser. Keep range parsing and expression grouping unchanged.
- Correct the historical guide. For old snippets, move the entire condition
  inside the parentheses, including any operators after a call.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `selfhost-subset`: match the existing condition delimiter rule.

## Impact

Affects inputs to the optional Wang parser only. Rust remains the sole
production compiler. No compiler rebuild, backend work or new CLI mode.
