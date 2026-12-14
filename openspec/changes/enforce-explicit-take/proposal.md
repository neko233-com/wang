## Why

The ownership model describes transfers at function boundaries, but the old
parser interpreted the requested modifier as a parameter name. The CLI
ownership flag is not used by ordinary native compilation or VM execution.

## What Changes

For checked direct calls, consume an explicitly marked class operand,
unconditionally enforce its source-binding liveness, and bound what can be
proved without introducing a new general ownership or alias model.
