## Why

Ordinary Join already has a checked worker split. A fresh Windows CLI run can
use it without a private test switch when the root, observer and live target
all satisfy the same existing ownership and scheduler checks.

## What Changes

- Admit only the existing global-free, direct one-shot main proof on Windows
  x64 MSVC. Require two configured and successfully started workers and a
  live ordinary target in the same root and queue.
- Keep unproved or unavailable offers on the original inline path.
- In an explicitly observed successful fresh CLI run, report counts for
  actual linked waits and successful completed suffixes, not mere offers.

## Capabilities

### Modified Capabilities

- `foundation`: checked ordinary VM worker retirement and Join on the fresh
  Windows CLI boundary.

## Impact

Non-watching source and cold ABI2 CLI input only. No new syntax, ABI, native
AOT, task families, scheduler sizing, worker shutdown or external I/O claims.
