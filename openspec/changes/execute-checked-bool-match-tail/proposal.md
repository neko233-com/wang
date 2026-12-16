## Why

The shared checked scalar CFG currently requires a final wildcard in every match, even when the exact Boolean domain and an earlier unguarded complementary literal prove the last literal is unconditional.

## What Changes

- Admit the proven final literal in the exact non-owning Bool projection of the shared scalar match plan.
- Keep raw and general typed match plans unchanged, including checker exhaustiveness diagnostics.
- Preserve the existing source order, lazy guards, selected result and trap behavior; checked scalar read-window admission may reuse the same proof.

## Capabilities

### Modified Capabilities

- `foundation`: reuse the checked scalar CFG for the bounded exhaustive Bool shape.

## Impact

No new syntax, wildcard requirements for non-Bool subjects remain unchanged, and no broad native match lowering changes. This change does not generalize finite exhaustiveness proofs to enumerations, sums, guards, or dynamically typed values.
