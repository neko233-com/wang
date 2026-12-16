## Why

A checked same-stack await may enter a function that performs a real ordinary
Join. Its callee has no lexical binding for the previous arguments and the
lexical values retained by the suspended caller evaluation.

## What Changes

- Extend the Windows x64 MSVC VM's bounded Join admission to the actual borrowed
  roots of one exact direct caller crossing a certified Task-to-Bool bridge.
- The bridge is ordinary Wang code with an immutable local bound to a checked
  Join of its Task parameter, then a return of that exact Bool local.
- Keep ordinary pure same-stack await, other executors, task transport, and
  nested or general re-entry unchanged.

## Capabilities

### Modified Capabilities

- `async-await`: Admit exact caller lexical roots and pending operands at the callee's ordinary Join.

## Impact

Checked ordinary call plans and the structured VM only. No native parity or
general caller-stack scan is implied.
