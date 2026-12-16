## Why

A checked ordinary Task Join may appear in a control condition. When a selected
operand held a raw view via a local alias, the existing statement and direct
call certificates did not cover that genuine wait.

## What Changes

- Use one checked condition certificate for Windows VM parenthesized
  `if` and `while`, following only ordinary Join and Boolean short-circuit edges.
- Admit current lexical roots after the actual Task operand and before waiting.
- Preserve selected/skipped evaluation, pure same-stack await, parked delivery,
  other expression contexts and other executors.

## Capabilities

### Modified Capabilities

- `async-await`: Admit VM lexical roots on selected direct condition Joins.

## Impact

Shared checked statement lowering and the Windows structured VM. No new
native, task transport or generalized argument guarantees.
